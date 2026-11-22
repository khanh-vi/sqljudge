<#
.SYNOPSIS
    Load test script for SQL Judge sandbox capacity, queue behaviour, and warm-up (SPEC §8.3).
.DESCRIPTION
    Exercises scenarios L1 (burst within capacity), L2 (queue overflow), L3 (judge under
    dry-run pressure), L5 (concurrent MSSQL DML), and L7 (cold-start readiness probe).
.EXAMPLE
    pwsh scripts/load_test_sandbox.ps1 -BaseUrl https://sqljudge.onrender.com -Scenario L1
#>
param(
    [string]$BaseUrl = "https://sqljudge.onrender.com",
    [ValidateSet("L1", "L2", "L3", "L5", "L7", "All")]
    [string]$Scenario = "L1",
    [string]$UsernamePrefix = "loadtest_user",
    [string]$Password = "LoadTestPass1234!",
    [int]$Users = 5,
    [int]$BurstSize = 50
)

$ErrorActionPreference = "Stop"
$Api = "$($BaseUrl.TrimEnd('/'))/api/v1"

function Get-AuthToken {
    param([string]$Username)
    $regBody = @{
        username  = $Username
        email     = "$Username@example.com"
        password  = $Password
        full_name = "Load Test $Username"
    } | ConvertTo-Json
    $null = Invoke-WebRequest "$Api/auth/register" -Method Post -ContentType "application/json" -Body $regBody -SkipHttpErrorCheck -TimeoutSec 60

    $loginBody = @{ username = $Username; password = $Password } | ConvertTo-Json
    $res = Invoke-RestMethod "$Api/auth/login" -Method Post -ContentType "application/json" -Body $loginBody -TimeoutSec 60
    return $res.token
}

function Measure-ConcurrentDryRuns {
    param(
        [string[]]$Tokens,
        [string]$Slug,
        [string]$Sql,
        [int]$Count
    )
    $jobs = @()
    for ($i = 0; $i -lt $Count; $i++) {
        $tok = $Tokens[$i % $Tokens.Count]
        $jobs += Start-Job -ScriptBlock {
            param($Url, $Token, $Query)
            $sw = [Diagnostics.Stopwatch]::StartNew()
            $body = @{ dialect = "mssql"; source_code = $Query } | ConvertTo-Json
            try {
                $r = Invoke-WebRequest $Url -Method Post -Headers @{ Authorization = "Bearer $Token" } -ContentType "application/json" -Body $body -TimeoutSec 90 -SkipHttpErrorCheck
                $sw.Stop()
                $retryAfter = $r.Headers["Retry-After"]
                $code = $null
                try { $code = ($r.Content | ConvertFrom-Json).error_code } catch {}
                [PSCustomObject]@{
                    Status     = [int]$r.StatusCode
                    Ms         = [int]$sw.ElapsedMilliseconds
                    ErrorCode  = $code
                    RetryAfter = $retryAfter
                }
            } catch {
                $sw.Stop()
                [PSCustomObject]@{
                    Status     = 0
                    Ms         = [int]$sw.ElapsedMilliseconds
                    ErrorCode  = $_.Exception.Message
                    RetryAfter = $null
                }
            }
        } -ArgumentList "$Api/problems/$Slug/run", $tok, $Sql
    }

    $results = $jobs | Wait-Job | Receive-Job
    $jobs | Remove-Job -Force

    $latencies = ($results | Sort-Object Ms).Ms
    $p50 = if ($latencies.Count -gt 0) { $latencies[[int][Math]::Floor($latencies.Count * 0.50)] } else { 0 }
    $p95 = if ($latencies.Count -gt 0) { $latencies[[int][Math]::Min($latencies.Count - 1, [int][Math]::Floor($latencies.Count * 0.95))] } else { 0 }

    Write-Host "Count: $($results.Count) | p50: ${p50}ms | p95: ${p95}ms"
    $results | Group-Object Status, ErrorCode | ForEach-Object {
        Write-Host ("  {0}: {1}" -f $_.Name, $_.Count)
    }
    return $results
}

Write-Host "Checking readiness at $BaseUrl/ready ..."
try {
    $ready = Invoke-WebRequest "$($BaseUrl.TrimEnd('/'))/ready" -TimeoutSec 60 -SkipHttpErrorCheck
    Write-Host "GET /ready -> $($ready.StatusCode): $($ready.Content)"
} catch {
    Write-Host "GET /ready failed: $($_.Exception.Message)"
}

if ($Scenario -eq "L7") {
    $deadline = (Get-Date).AddMinutes(2)
    while ((Get-Date) -lt $deadline) {
        $r = Invoke-WebRequest "$($BaseUrl.TrimEnd('/'))/ready" -TimeoutSec 30 -SkipHttpErrorCheck
        Write-Host "  /ready -> $($r.StatusCode) $($r.Content)"
        if ($r.StatusCode -eq 200) {
            $j = $r.Content | ConvertFrom-Json
            if ($j.status -eq "ready") { break }
        }
        Start-Sleep 2
    }
}

$tokens = @()
for ($u = 1; $u -le $Users; $u++) {
    $tokens += Get-AuthToken -Username "${UsernamePrefix}_$u"
}
Write-Host "Prepared $($tokens.Count) test user tokens."

$selectSql = "SELECT MAGV, HOTEN FROM GIAOVIEN WHERE MAGV NOT IN (SELECT MAGV FROM GIANGDAY WHERE MAGV IS NOT NULL);"
$dmlSql = "UPDATE GIAOVIEN SET HESO = HESO + 0.2 WHERE MAGV IN (SELECT TRGKHOA FROM KHOA WHERE TRGKHOA IS NOT NULL);"

if ($Scenario -in @("L1", "L7", "All")) {
    Write-Host "`n=== L1: Burst within capacity ($Users concurrent dry-runs) ==="
    $null = Measure-ConcurrentDryRuns -Tokens $tokens -Slug "qlgv-02-giao-vien-khong-phan-cong" -Sql $selectSql -Count $Users
}

if ($Scenario -in @("L2", "All")) {
    Write-Host "`n=== L2: Overflow ($BurstSize concurrent dry-runs) ==="
    $null = Measure-ConcurrentDryRuns -Tokens $tokens -Slug "qlgv-02-giao-vien-khong-phan-cong" -Sql $selectSql -Count $BurstSize
}

if ($Scenario -in @("L5", "All")) {
    Write-Host "`n=== L5: Concurrent MSSQL DML ($Users concurrent UPDATE dry-runs) ==="
    $null = Measure-ConcurrentDryRuns -Tokens $tokens -Slug "qlgv-04-tang-he-so-truong-khoa" -Sql $dmlSql -Count $Users
}

if ($Scenario -in @("L3", "All")) {
    Write-Host "`n=== L3: Judge submissions under dry-run pressure ==="
    $problems = Invoke-RestMethod "$Api/problems" -TimeoutSec 60
    $target = $problems | Where-Object { $_.slug -eq "qlgv-02-giao-vien-khong-phan-cong" } | Select-Object -First 1
    if ($null -eq $target) { throw "Target problem qlgv-02-giao-vien-khong-phan-cong not found" }

    $subIds = @()
    for ($s = 0; $s -lt [Math]::Min(4, $tokens.Count); $s++) {
        $subBody = @{ problem_id = $target.id; dialect = "mssql"; source_code = $selectSql } | ConvertTo-Json
        $subRes = Invoke-RestMethod "$Api/submissions" -Method Post -Headers @{ Authorization = "Bearer $($tokens[$s])" } -ContentType "application/json" -Body $subBody -TimeoutSec 60
        $subIds += [PSCustomObject]@{ Id = $subRes.submission_id; Token = $tokens[$s] }
    }
    Write-Host "Queued $($subIds.Count) submissions; firing 10 dry-runs concurrently..."
    $null = Measure-ConcurrentDryRuns -Tokens $tokens -Slug "qlgv-02-giao-vien-khong-phan-cong" -Sql $selectSql -Count 10

    foreach ($item in $subIds) {
        $verdict = "Pending"
        for ($p = 0; $p -lt 30; $p++) {
            $g = Invoke-RestMethod "$Api/submissions/$($item.Id)" -Headers @{ Authorization = "Bearer $($item.Token)" } -TimeoutSec 30
            $verdict = $g.verdict
            if ($verdict -notin @("Pending", "Judging")) { break }
            Start-Sleep 2
        }
        Write-Host "  Submission #$($item.Id) -> $verdict"
    }
}

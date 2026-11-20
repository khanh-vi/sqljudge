# ==============================================================================
# scripts/smoke_test_e2e.ps1 — Full Stack Docker Compose & API Smoke Test
# ==============================================================================
# Verifies end-to-end functionality of SQL Judge & Fulgor Grading Engine:
#   1. Health probe (GET /health)
#   2. Admin authentication (POST /api/v1/auth/login)
#   3. Multi-engine sandbox status probe (POST /api/v1/admin/sandboxes)
#   4. Query dry-run across supported dialects (POST /api/v1/problems/:slug/run)
#   5. 64 KiB memory cap enforcement
#   6. Formal submission queue dispatch and SSE verdict stream completion
#   7. Rate limit & concurrency protection
# ==============================================================================

[CmdletBinding()]
param(
    [Parameter(Mandatory = $false)]
    [string]$BaseUrl = "http://localhost:8080",

    [Parameter(Mandatory = $false)]
    [string]$AdminUser = "admin",

    [Parameter(Mandatory = $false)]
    [string]$AdminPassword = $(if ($env:INITIAL_ADMIN_PASSWORD) { $env:INITIAL_ADMIN_PASSWORD } else { "DoiMatKhauAdmin-2026" }),

    [Parameter(Mandatory = $false)]
    [switch]$SkipDockerCheck
)

$ErrorActionPreference = "Stop"

function Write-Header([string]$title) {
    Write-Host ""
    Write-Host "======================================================================" -ForegroundColor Cyan
    Write-Host "  $title" -ForegroundColor Cyan
    Write-Host "======================================================================" -ForegroundColor Cyan
}

function Write-Pass([string]$msg) {
    Write-Host "  [PASS] $msg" -ForegroundColor Green
}

function Write-Info([string]$msg) {
    Write-Host "  [INFO] $msg" -ForegroundColor Gray
}

function Write-Fail([string]$msg) {
    Write-Host "  [FAIL] $msg" -ForegroundColor Red
}

$TotalTests = 0
$PassedTests = 0

function Assert-Test([bool]$condition, [string]$desc) {
    $script:TotalTests++
    if ($condition) {
        $script:PassedTests++
        Write-Pass $desc
    } else {
        Write-Fail $desc
        throw "Smoke test assertion failed: $desc"
    }
}

Write-Header "FULGOR ENGINE & SQL JUDGE E2E SMOKE TEST"
Write-Info "Target Server: $BaseUrl"
Write-Info "Admin User:    $AdminUser"

# ------------------------------------------------------------------------------
# 0. Docker Container Health Check (if Docker is present and not skipped)
# ------------------------------------------------------------------------------
if (-not $SkipDockerCheck) {
    Write-Header "Step 0: Docker Container Health Inspection"
    $dockerCmd = Get-Command "docker" -ErrorAction SilentlyContinue
    if ($dockerCmd) {
        try {
            $psOut = docker compose -f deploy/docker-compose.yml ps --format json 2>$null | ConvertFrom-Json
            if ($psOut) {
                foreach ($svc in $psOut) {
                    Write-Info "Service: $($svc.Service) | State: $($svc.State) | Health: $($svc.Health)"
                }
            } else {
                Write-Info "Docker compose containers not running or local server mode."
            }
        } catch {
            Write-Info "Docker compose inspect skipped: $($_.Exception.Message)"
        }
    } else {
        Write-Info "Docker CLI not detected in PATH; skipping container check."
    }
}

# ------------------------------------------------------------------------------
# 1. Health Probe & HTTP Security Headers
# ------------------------------------------------------------------------------
Write-Header "Step 1: Server Health Probe & Security Headers (GET /health)"
try {
    $healthRes = Invoke-WebRequest -Uri "$BaseUrl/health" -Method Get -TimeoutSec 10
    Assert-Test ($healthRes.StatusCode -eq 200) "HTTP 200 OK returned from /health"
    Assert-Test ($healthRes.Content.Trim() -eq "OK") "Body is exactly 'OK'"
    $nosniff = $healthRes.Headers["X-Content-Type-Options"]
    $xfo = $healthRes.Headers["X-Frame-Options"]
    $hsts = $healthRes.Headers["Strict-Transport-Security"]
    Assert-Test ("$nosniff" -eq "nosniff") "X-Content-Type-Options: nosniff header present"
    Assert-Test ("$xfo" -eq "DENY") "X-Frame-Options: DENY header present"
    Assert-Test ("$hsts" -match "max-age=31536000") "Strict-Transport-Security header present"
} catch {
    Assert-Test $false "Failed to reach /health at $BaseUrl : $($_.Exception.Message)"
}

# ------------------------------------------------------------------------------
# 2. Authentication & JWT Extraction
# ------------------------------------------------------------------------------
Write-Header "Step 2: Admin Authentication (POST /api/v1/auth/login)"
$AdminToken = $null
$loginRes = $null

try {
    $loginBody = @{
        username = $AdminUser
        password = $AdminPassword
    } | ConvertTo-Json

    $loginRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/auth/login" `
        -Method Post `
        -Body $loginBody `
        -ContentType "application/json" `
        -TimeoutSec 10
} catch {
    Write-Info "Primary login failed ($($_.Exception.Message)); retrying with dev password..."
    try {
        $loginBody = @{
            username = $AdminUser
            password = "Password123!"
        } | ConvertTo-Json

        $loginRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/auth/login" `
            -Method Post `
            -Body $loginBody `
            -ContentType "application/json" `
            -TimeoutSec 10
    } catch {
        Assert-Test $false "Admin authentication failed with both primary and fallback passwords: $($_.Exception.Message)"
    }
}

if ($loginRes) {
    $AdminToken = if ($loginRes.token) { $loginRes.token } else { $loginRes.access_token }
    Assert-Test (![string]::IsNullOrEmpty($AdminToken)) "JWT access token successfully issued"
    Assert-Test ($loginRes.user.role -eq "admin") "Authenticated user has 'admin' role"
}

$AuthHeaders = @{
    "Authorization" = "Bearer $AdminToken"
    "Content-Type"  = "application/json"
}

# ------------------------------------------------------------------------------
# 2b. Student Registration & /api/v1/auth/me Verification
# ------------------------------------------------------------------------------
Write-Header "Step 2b: Student Registration & Profile Check (/auth/register, /auth/me)"
$StudentToken = $null
$SmokeSuffix = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
$SmokeUsername = "smoke_student_$SmokeSuffix"
try {
    $regBody = @{
        username = $SmokeUsername
        email = "$SmokeUsername@student.uit.edu.vn"
        password = "SmokeStudentPassword-2026"
        full_name = "Smoke Test Student"
        student_code = "2252$($SmokeSuffix % 10000)"
    } | ConvertTo-Json

    $regRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/auth/register" `
        -Method Post `
        -Body $regBody `
        -ContentType "application/json" `
        -TimeoutSec 10

    $StudentToken = $regRes.token
    Assert-Test (![string]::IsNullOrEmpty($StudentToken)) "Student registration returned JWT token"
    Assert-Test ($regRes.user.role -eq "member") "Registered student role defaults to 'member'"

    $meRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/auth/me" `
        -Method Get `
        -Headers @{ "Authorization" = "Bearer $StudentToken" } `
        -TimeoutSec 10
    Assert-Test ($meRes.username -eq $SmokeUsername) "GET /api/v1/auth/me matches newly registered user"
} catch {
    Assert-Test $false "Student registration or /auth/me failed: $($_.Exception.Message)"
}
$StudentHeaders = @{
    "Authorization" = "Bearer $StudentToken"
    "Content-Type"  = "application/json"
}

# ------------------------------------------------------------------------------
# 3. Sandbox Health Probe
# ------------------------------------------------------------------------------
Write-Header "Step 3: Multi-Engine Sandbox Status (POST /api/v1/admin/sandboxes)"
try {
    $sandboxRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/admin/sandboxes" `
        -Method Post `
        -Headers $AuthHeaders `
        -TimeoutSec 15

    Write-Info "Overall Status:   $($sandboxRes.status)"
    Write-Info "Active Nodes:     $($sandboxRes.active_nodes)"
    Write-Info "SQLite Status:    $($sandboxRes.sqlite_status)"
    Write-Info "MSSQL Status:     $($sandboxRes.mssql_status)"
    Write-Info "PostgreSQL Status:$($sandboxRes.postgres_status)"
    Write-Info "MySQL Status:     $($sandboxRes.mysql_status)"

    Assert-Test ($sandboxRes.sqlite_status -eq "connected") "SQLite memory sandbox is connected"
    Assert-Test ($sandboxRes.active_nodes -ge 1) "At least 1 active sandbox node available"
} catch {
    Assert-Test $false "Sandbox health probe failed: $($_.Exception.Message)"
}

# ------------------------------------------------------------------------------
# 4. Query Dry-Run Matrix Across Dialects
# ------------------------------------------------------------------------------
Write-Header "Step 4: Query Dry-Run Matrix (POST /api/v1/problems/:slug/run)"

# 4a. SQLite Dry-Run
try {
    $sqliteQueryBody = @{
        dialect = "sqlite"
        source_code = "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"
    } | ConvertTo-Json

    $runRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/problems/engineering-staff-roster/run" `
        -Method Post `
        -Body $sqliteQueryBody `
        -ContentType "application/json" `
        -TimeoutSec 10

    Assert-Test ($runRes.verdict -eq "Accepted") "SQLite dry-run returned Accepted verdict"
    Assert-Test ($runRes.actual_row_count -eq 1) "SQLite dry-run matched 1 row"
} catch {
    Assert-Test $false "SQLite dry-run failed: $($_.Exception.Message)"
}

# 4b. Postgres Dry-Run (if configured)
if ($sandboxRes.postgres_status -eq "connected") {
    try {
        $pgQueryBody = @{
            dialect = "postgres"
            source_code = "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"
        } | ConvertTo-Json

        $pgRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/problems/engineering-staff-roster/run" `
            -Method Post `
            -Body $pgQueryBody `
            -ContentType "application/json" `
            -TimeoutSec 10

        Assert-Test ($pgRes.verdict -eq "Accepted") "PostgreSQL dry-run returned Accepted verdict"
    } catch {
        Assert-Test $false "PostgreSQL dry-run failed: $($_.Exception.Message)"
    }
} else {
    Write-Info "Postgres sandbox not connected ($($sandboxRes.postgres_status)); skipping wire dry-run."
}

# 4c. MySQL Dry-Run (if configured)
if ($sandboxRes.mysql_status -eq "connected") {
    try {
        $mysqlQueryBody = @{
            dialect = "mysql"
            source_code = "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"
        } | ConvertTo-Json

        $mysqlRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/problems/engineering-staff-roster/run" `
            -Method Post `
            -Body $mysqlQueryBody `
            -ContentType "application/json" `
            -TimeoutSec 10

        Assert-Test ($mysqlRes.verdict -eq "Accepted") "MySQL dry-run returned Accepted verdict"
    } catch {
        Assert-Test $false "MySQL dry-run failed: $($_.Exception.Message)"
    }
} else {
    Write-Info "MySQL sandbox not connected ($($sandboxRes.mysql_status)); skipping wire dry-run."
}

# 4d. MSSQL Admin Dry-Run (if configured)
if ($sandboxRes.mssql_status -eq "connected") {
    try {
        $mssqlQueryBody = @{
            dialect = "mssql"
            source_code = "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"
        } | ConvertTo-Json

        $mssqlRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/admin/sandboxes/engineering-staff-roster/run" `
            -Method Post `
            -Headers $AuthHeaders `
            -Body $mssqlQueryBody `
            -TimeoutSec 15

        Assert-Test ($mssqlRes.verdict -eq "Accepted") "MSSQL admin dry-run returned Accepted verdict"
    } catch {
        Assert-Test $false "MSSQL dry-run failed: $($_.Exception.Message)"
    }
} else {
    Write-Info "MSSQL sandbox not connected ($($sandboxRes.mssql_status)); skipping wire dry-run."
}

# ------------------------------------------------------------------------------
# 5. Source Code Memory Cap (64 KiB Enforcement)
# ------------------------------------------------------------------------------
Write-Header "Step 5: Hard Memory Cap Enforcement (64 KiB Limit)"
try {
    $oversizedPadding = " " * (65536 + 10)
    $oversizedCode = "SELECT id FROM Employees WHERE id = 1; -- $oversizedPadding"
    $oversizedBody = @{
        dialect = "sqlite"
        source_code = $oversizedCode
    } | ConvertTo-Json

    $capCaught = $false
    try {
        Invoke-RestMethod -Uri "$BaseUrl/api/v1/problems/engineering-staff-roster/run" `
            -Method Post `
            -Body $oversizedBody `
            -ContentType "application/json" `
            -TimeoutSec 10
    } catch {
        if ([int]$_.Exception.Response.StatusCode -eq 413) {
            $capCaught = $true
        }
    }
    Assert-Test $capCaught "Oversized submission (>64 KiB) rejected with HTTP 413 Payload Too Large"
} catch {
    Assert-Test $false "Memory cap test error: $($_.Exception.Message)"
}

# ------------------------------------------------------------------------------
# 6. Formal Submission & Live SSE Stream Evaluation
# ------------------------------------------------------------------------------
Write-Header "Step 6: Formal Submission Queue & Live SSE Stream"
try {
    $submitBody = @{
        problem_id = 1
        dialect = "sqlite"
        source_code = "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"
    } | ConvertTo-Json

    $submitRes = Invoke-RestMethod -Uri "$BaseUrl/api/v1/submissions" `
        -Method Post `
        -Headers $AuthHeaders `
        -Body $submitBody `
        -TimeoutSec 10

    $submissionId = $submitRes.submission_id
    Assert-Test ($submissionId -gt 0) "Submission accepted into grading queue with ID $submissionId"

    Write-Info "Connecting to SSE stream: /api/v1/submissions/$submissionId/stream"
    $streamUri = "$BaseUrl/api/v1/submissions/$submissionId/stream"

    $webRequest = [System.Net.HttpWebRequest]::Create($streamUri)
    $webRequest.Headers.Add("Authorization", "Bearer $AdminToken")
    $webRequest.Timeout = 15000

    $webResponse = $webRequest.GetResponse()
    $streamReader = New-Object System.IO.StreamReader($webResponse.GetResponseStream())

    $terminalVerdict = $null
    $maxEvents = 20
    $eventCount = 0

    while (-not $streamReader.EndOfStream -and $eventCount -lt $maxEvents) {
        $line = $streamReader.ReadLine()
        if ($line.StartsWith("data:")) {
            $eventCount++
            $jsonData = $line.Substring(5).Trim()
            Write-Info "SSE Event #$($eventCount): $jsonData"
            $eventObj = $jsonData | ConvertFrom-Json
            if ($eventObj.verdict -and $eventObj.verdict -ne "Pending" -and $eventObj.verdict -ne "Judging") {
                $terminalVerdict = $eventObj.verdict
                break
            }
        }
    }
    $streamReader.Close()
    $webResponse.Close()

    Assert-Test ($terminalVerdict -eq "Accepted") "SSE stream emitted terminal verdict 'Accepted'"
} catch {
    Assert-Test $false "Formal submission or SSE stream failed: $($_.Exception.Message)"
}

# ------------------------------------------------------------------------------
# 6b. Privacy Redaction Verification
# ------------------------------------------------------------------------------
Write-Header "Step 6b: Submission Privacy Redaction (Member cannot view Admin SQL)"
try {
    $redactedView = Invoke-RestMethod -Uri "$BaseUrl/api/v1/submissions/$submissionId" `
        -Method Get `
        -Headers $StudentHeaders `
        -TimeoutSec 10
    Assert-Test ([string]::IsNullOrEmpty($redactedView.source_code)) "Other member receives redacted empty source_code"
    Assert-Test ($null -eq $redactedView.submitter_ip) "Other member receives null submitter_ip"
} catch {
    Assert-Test $false "Privacy redaction probe failed: $($_.Exception.Message)"
}

# ------------------------------------------------------------------------------
# 6c. Rate-Limit Protection Verification (HTTP 429)
# ------------------------------------------------------------------------------
Write-Header "Step 6c: Multi-Tier Rate-Limit Enforcement (HTTP 429)"
try {
    $throttled = $false
    $burstBody = @{
        problem_id = 1
        dialect = "sqlite"
        source_code = "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"
    } | ConvertTo-Json

    for ($i = 0; $i -lt 5; $i++) {
        try {
            Invoke-RestMethod -Uri "$BaseUrl/api/v1/submissions" `
                -Method Post `
                -Headers $StudentHeaders `
                -Body $burstBody `
                -TimeoutSec 10 | Out-Null
        } catch {
            if ([int]$_.Exception.Response.StatusCode -eq 429) {
                $throttled = $true
                break
            }
        }
    }
    Assert-Test $throttled "Rapid submission burst triggers HTTP 429 Too Many Requests"
} catch {
    Assert-Test $false "Rate-limit probe failed: $($_.Exception.Message)"
}

if (-not $SkipDockerCheck) {
    $dockerCmd = Get-Command "docker" -ErrorAction SilentlyContinue
    if ($dockerCmd) {
        try {
            $pgOrphans = docker compose -f deploy/docker-compose.yml exec -T postgres-sandbox psql -U fulgor_admin -d sqljudge_sandbox -tAc "SELECT COUNT(*) FROM pg_namespace WHERE nspname LIKE 'sj\_%';" 2>$null
            if ($LASTEXITCODE -eq 0 -and $pgOrphans -match '^\d+$') {
                Assert-Test ([int]$pgOrphans -eq 0) "Zero orphaned sj_% schemas remain in Postgres sandbox"
            }
        } catch {
            Write-Info "Optional Docker schema check skipped."
        }
    }
}

# ------------------------------------------------------------------------------
# 7. Summary & Final Verdict
# ------------------------------------------------------------------------------
Write-Header "SMOKE TEST EXECUTION SUMMARY"
Write-Host "  Total Invariants Tested: $TotalTests" -ForegroundColor Cyan
Write-Host "  Passed:                  $PassedTests" -ForegroundColor Green
Write-Host "  Failed:                  $($TotalTests - $PassedTests)" -ForegroundColor $(if ($TotalTests -eq $PassedTests) { "Green" } else { "Red" })

if ($TotalTests -eq $PassedTests) {
    Write-Host ""
    Write-Host "🎉 ALL E2E SMOKE VERIFICATION GATES PASSED (100% SUCCESS)" -ForegroundColor Green
    Write-Host ""
    exit 0
} else {
    Write-Host ""
    Write-Host "❌ SMOKE TEST FAILED: One or more assertions did not pass." -ForegroundColor Red
    Write-Host ""
    exit 1
}

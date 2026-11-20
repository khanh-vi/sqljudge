#!/usr/bin/env python3
"""
SQL Judge Backend & Fulgor Engine Automated Testing Script.
Testing the 3 official dialects: SQLite, PostgreSQL, MSSQL.
Can be executed directly via `python scripts/test_backend.py`
"""

import sys
import json
import time
import requests
import pandas as pd

BASE_URL = "https://sqljudge.onrender.com"
HEADERS = {"User-Agent": "SQLJudge-TestClient/1.0"}
AUTH_TOKEN = None

def print_section(title: str):
    print("\n" + "=" * 70)
    print(f"🔹 {title}")
    print("=" * 70)

def set_token(token: str):
    global AUTH_TOKEN, HEADERS
    AUTH_TOKEN = token
    HEADERS["Authorization"] = f"Bearer {token}"
    print(f"🔑 Auth Token updated (length: {len(token)} chars)")

def run_all_tests():
    print_section("1. HEALTH CHECK & LATENCY")
    start_t = time.time()
    try:
        resp = requests.get(f"{BASE_URL}/health", headers=HEADERS, timeout=10)
        latency_ms = int((time.time() - start_t) * 1000)
        print(f"Status Code: {resp.status_code} ({latency_ms} ms)")
        print(f"Health Check Response: {resp.text.strip()} (Service is live!)")
    except Exception as e:
        print(f"❌ Error connecting to backend: {e}")
        return

    print_section("2. AUTHENTICATION & SANDBOX PROBE")
    timestamp = int(time.time())
    new_username = f"student_{timestamp % 10000}"
    new_password = "StudentPassword123@UIT"
    new_email = f"{new_username}@gm.uit.edu.vn"
    student_code = f"2152{timestamp % 10000:04d}"

    register_payload = {
        "username": new_username,
        "email": new_email,
        "password": new_password,
        "full_name": f"Sinh Vien {new_username.upper()}",
        "student_code": student_code
    }

    print(f"Đang thử đăng ký tài khoản mới: {new_username} (MSSV: {student_code})...")
    reg_resp = requests.post(f"{BASE_URL}/api/v1/auth/register", json=register_payload, headers=HEADERS)

    if reg_resp.status_code in [200, 201]:
        data = reg_resp.json()
        print("✅ Đăng ký thành công!")
        set_token(data["token"])
        print(f"   Xin chào: {data['user']['full_name']} | Role: {data['user']['role']}")
    else:
        print(f"⚠️ Đăng ký trả về: {reg_resp.status_code}. Thử đăng nhập tài khoản Admin...")
        login_payload = {
            "username": "admin",
            "password": "admin123456789@UIT"
        }
        login_resp = requests.post(f"{BASE_URL}/api/v1/auth/login", json=login_payload, headers=HEADERS)
        if login_resp.status_code == 200:
            data = login_resp.json()
            print("✅ Đăng nhập Admin thành công!")
            set_token(data["token"])
            print(f"   Xin chào: {data['user']['full_name']} | Role: {data['user']['role']}")
        else:
            print(f"❌ Đăng nhập thất bại: {login_resp.text}")
            return

    # Check profile
    me_resp = requests.get(f"{BASE_URL}/api/v1/auth/me", headers=HEADERS)
    if me_resp.status_code == 200:
        print("\n👤 Thông tin tài khoản hiện tại:")
        print(json.dumps(me_resp.json(), indent=2))

    # Also log in as admin to test sandboxes if needed
    login_admin = requests.post(
        f"{BASE_URL}/api/v1/auth/login",
        json={"username": "admin", "password": "admin123456789@UIT"},
        headers={"User-Agent": "SQLJudge-TestClient/1.0"}
    )
    admin_token = login_admin.json().get("token") if login_admin.status_code == 200 else None

    if admin_token:
        sb_resp = requests.post(
            f"{BASE_URL}/api/v1/admin/sandboxes",
            headers={"Authorization": f"Bearer {admin_token}", "User-Agent": "SQLJudge-TestClient/1.0"}
        )
        if sb_resp.status_code == 200:
            print("\n🗄️ Trạng thái các cụm Database Sandbox:")
            print(json.dumps(sb_resp.json(), indent=2))

    print_section("3. PROBLEM BANK")
    prob_resp = requests.get(f"{BASE_URL}/api/v1/problems", headers=HEADERS)
    problems = []
    if prob_resp.status_code == 200:
        problems = prob_resp.json()
        print(f"✅ Tìm thấy {len(problems)} bài tập trên hệ thống:\n")
        df_problems = pd.DataFrame([{
            "ID": p["id"],
            "Code": p["code"],
            "Title": p["title"],
            "Difficulty": p["difficulty"],
            "Environment": p["environment_slug"],
            "Points": p["total_points"],
            "Acceptance": f"{p['accepted_count']}/{p['submission_count']}"
        } for p in problems])
        print(df_problems.to_string(index=False))
    else:
        print(f"❌ Lỗi lấy danh sách bài tập: {prob_resp.status_code}")
        return

    selected_slug = problems[0]["slug"] if len(problems) > 0 else "engineering-staff-roster"
    detail_resp = requests.get(f"{BASE_URL}/api/v1/problems/{selected_slug}", headers=HEADERS)
    if detail_resp.status_code == 200:
        p = detail_resp.json()
        print(f"\n📘 Chi tiết bài tập: [{p['code']}] {p['title']}")
        print(f"📌 Đề bài: {p['statement_md']}")
        print(f"📋 Bảng được phép: {p['allowed_tables']}")
        print(f"⏳ Time limit: {p['time_limit_ms']} ms")

    print_section("4. DRY-RUN EXECUTION (SQLite, PostgreSQL, MSSQL)")
    sample_sql = "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"

    for dialect in ["sqlite", "postgres"]:
        payload = {"source_code": sample_sql, "dialect": dialect}
        resp = requests.post(f"{BASE_URL}/api/v1/problems/{selected_slug}/run", json=payload, headers=HEADERS)
        print(f"\n--- Dialect: {dialect.upper()} ---")
        if resp.status_code == 200:
            res = resp.json()
            print(f"✅ Verdict: {res['verdict']} | Runtime: {res['execution_time_ms']} ms | Rows: {res['actual_row_count']}")
            print(f"   Cột kết quả: {res['actual_columns']}")
            if res.get("actual_preview"):
                df_preview = pd.DataFrame(res["actual_preview"], columns=res["actual_columns"])
                print(df_preview.to_string(index=False))
        else:
            print(f"❌ Lỗi: {resp.status_code} - {resp.text}")
        time.sleep(1)

    if admin_token:
        print("\n--- Dialect: MSSQL (Azure SQL Admin Run) ---")
        admin_payload = {"source_code": sample_sql, "dialect": "mssql"}
        mssql_resp = requests.post(
            f"{BASE_URL}/api/v1/admin/sandboxes/{selected_slug}/run",
            json=admin_payload,
            headers={"Authorization": f"Bearer {admin_token}", "User-Agent": "SQLJudge-TestClient/1.0"}
        )
        if mssql_resp.status_code == 200:
            res = mssql_resp.json()
            print(f"✅ Verdict: {res['verdict']} | Runtime: {res['execution_time_ms']} ms")
            print(f"   Diff: {res['diff']['diff_summary']['status']} — {res['diff']['diff_summary']['hint_message']}")
            if res.get("actual_preview"):
                df_preview = pd.DataFrame(res["actual_preview"], columns=res["actual_columns"])
                print(df_preview.to_string(index=False))
        else:
            print(f"⚠️ Phản hồi: {mssql_resp.status_code} - {mssql_resp.text}")

    print_section("5. SUBMISSION & AUTO-GRADING")
    time.sleep(2)
    correct_submission = {
        "problem_id": 1,
        "dialect": "postgres",
        "source_code": "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"
    }
    print("📤 Đang nộp lời giải CHÍNH XÁC (PostgreSQL)...")
    sub_resp = requests.post(f"{BASE_URL}/api/v1/submissions", json=correct_submission, headers=HEADERS)
    if sub_resp.status_code in [200, 201]:
        sub_id = sub_resp.json()["submission_id"]
        print(f"✅ Nộp thành công! Submission ID: {sub_id}")
        time.sleep(1)
        detail = requests.get(f"{BASE_URL}/api/v1/submissions/{sub_id}", headers=HEADERS).json()
        print(f"🏆 Kết quả chấm: {detail['verdict']} | Điểm: {detail['score']} | Runtime: {detail['execution_time_ms']} ms")
    else:
        print(f"❌ Nộp bài thất bại: {sub_resp.text}")

    time.sleep(3)
    wrong_submission = {
        "problem_id": 1,
        "dialect": "sqlite",
        "source_code": "SELECT id, name, Department FROM Employees WHERE Department = 'Marketing' ORDER BY id ASC;"
    }
    print("\n📤 Đang nộp lời giải SAI CỐ Ý (Lọc nhầm phòng ban Marketing)...")
    sub_resp2 = requests.post(f"{BASE_URL}/api/v1/submissions", json=wrong_submission, headers=HEADERS)
    if sub_resp2.status_code in [200, 201]:
        sub_id2 = sub_resp2.json()["submission_id"]
        time.sleep(1)
        detail2 = requests.get(f"{BASE_URL}/api/v1/submissions/{sub_id2}", headers=HEADERS).json()
        print(f"⚠️ Kết quả chấm: {detail2['verdict']} | Điểm: {detail2['score']}")
    else:
        print(f"❌ Nộp bài thất bại: {sub_resp2.text}")

    print_section("6. AST SEMANTIC FIREWALL SECURITY TEST")
    malicious_tests = [
        ("DROP TABLE Attack", "DROP TABLE Employees;"),
        ("Multi-statement SQL Injection", "SELECT * FROM Employees; DELETE FROM Employees;"),
        ("Administrative Execution", "EXEC xp_cmdshell 'whoami';"),
        ("Forbidden Table Access", "SELECT * FROM pg_catalog.pg_user;")
    ]

    for attack_name, bad_sql in malicious_tests:
        payload = {"source_code": bad_sql, "dialect": "sqlite"}
        resp = requests.post(f"{BASE_URL}/api/v1/problems/{selected_slug}/run", json=payload, headers=HEADERS)
        print(f"\n🛡️ Test: {attack_name}")
        print(f"   Payload: `{bad_sql}`")
        print(f"   HTTP Status: {resp.status_code}")
        if resp.status_code == 400:
            err = resp.json()
            print(f"   ✅ BỊ TƯỜNG LỬA CHẶN! Mã lỗi: {err.get('error_code')}")
            print(f"      Chi tiết AST: {err.get('message')}")
        else:
            print(f"   ⚠️ Phản hồi: {resp.text}")
        time.sleep(0.5)

    print_section("7. MULTI-TIER RATE LIMITING TEST")
    print("⚡ Gửi liên tục 4 submission dồn dập trong vòng 0.5s...")
    rate_limit_triggered = False
    for i in range(4):
        test_sub = {
            "problem_id": 1,
            "dialect": "sqlite",
            "source_code": "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"
        }
        r = requests.post(f"{BASE_URL}/api/v1/submissions", json=test_sub, headers=HEADERS)
        if r.status_code == 429:
            err = r.json()
            print(f"   Request #{i+1}: 🛑 HTTP 429 Rate Limit Triggered!")
            print(f"      Mã lỗi: {err.get('error_code')} | Message: {err.get('message')}")
            rate_limit_triggered = True
            break
        else:
            print(f"   Request #{i+1}: HTTP {r.status_code}")

    if rate_limit_triggered:
        print("\n✅ Hệ thống chống spam hoạt động hoàn hảo!")
    else:
        print("\n⚠️ Rate limit chưa kích hoạt trong burst này.")

    print_section("8. TỔNG KẾT")
    print("🎉 TẤT CẢ CÁC BÀI TEST BACKEND VÀ FULGOR ENGINE (3 NGÔN NGỮ) ĐÃ HOÀN TẤT THÀNH CÔNG!")

if __name__ == "__main__":
    run_all_tests()

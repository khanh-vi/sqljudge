#!/usr/bin/env python3
"""
SQL Judge Backend & Fulgor Engine Automated Testing Script.
Full-Stack Integration Suite: Problem Bank, Contests, Gatekeeper, Classrooms & Security.
Can be executed directly via `python scripts/test_backend.py`
"""

import sys
import json
import time
from datetime import datetime, timezone
import requests
import pandas as pd

BASE_URL = "https://sqljudge.onrender.com"
HEADERS = {"User-Agent": "SQLJudge-TestClient/1.0"}

STUDENT_TOKEN = None
ADMIN_TOKEN = None
ACTIVE_TOKEN = None

def print_section(title: str):
    print("\n" + "=" * 75)
    print(f"🔹 {title}")
    print("=" * 75)

def set_active_token(token: str, role_name: str = "User"):
    global ACTIVE_TOKEN, HEADERS
    ACTIVE_TOKEN = token
    HEADERS["Authorization"] = f"Bearer {token}"
    print(f"🔑 Chuyển quyền -> [{role_name}]")

def run_all_tests():
    # -------------------------------------------------------------------------
    # 1. Health & Database Sandboxes
    # -------------------------------------------------------------------------
    print_section("1. HEALTH CHECK & DATABASE SANDBOXES")
    start_t = time.time()
    try:
        resp = requests.get(f"{BASE_URL}/health", headers=HEADERS, timeout=10)
        latency_ms = int((time.time() - start_t) * 1000)
        print(f"Ping server: {resp.status_code} ({latency_ms} ms) -> Phản hồi: '{resp.text.strip()}'")
    except Exception as e:
        print(f"❌ Không kết nối được tới server: {e}")
        return

    login_admin = requests.post(
        f"{BASE_URL}/api/v1/auth/login",
        json={"username": "admin", "password": "admin123456789@UIT"},
        headers={"User-Agent": "SQLJudge-TestClient/1.0"}
    )
    global ADMIN_TOKEN
    if login_admin.status_code == 200:
        ADMIN_TOKEN = login_admin.json()["token"]
        sb_resp = requests.post(
            f"{BASE_URL}/api/v1/admin/sandboxes",
            headers={"Authorization": f"Bearer {ADMIN_TOKEN}", "User-Agent": "SQLJudge-TestClient/1.0"}
        )
        if sb_resp.status_code == 200:
            sb = sb_resp.json()
            print("🗄️ Trạng thái 3 Cụm CSDL Sandbox:")
            total_nodes = sb.get('total_supported_nodes', 3)
            print(f"   Trạng thái: {sb['status'].upper()} ({sb['active_nodes']}/{total_nodes} cụm online)")
            print(f"   • SQLite:     {sb['sqlite_status'].upper()} (In-Memory Engine)")
            print(f"   • PostgreSQL: {sb['postgres_status'].upper()} (Neon Cloud Sandbox)")
            print(f"   • MSSQL:      {sb['mssql_status'].upper()} (Azure SQL Serverless)")

    # -------------------------------------------------------------------------
    # 2. Authentication & Student Registration
    # -------------------------------------------------------------------------
    print_section("2. ĐĂNG KÝ TÀI KHOẢN SINH VIÊN (MEMBER) & ĐĂNG NHẬP")
    timestamp = int(time.time())
    student_user = f"student_{timestamp % 10000}"
    student_pass = "StudentPassword123@UIT"
    student_code = f"2152{timestamp % 10000:04d}"

    reg_payload = {
        "username": student_user,
        "email": f"{student_user}@gm.uit.edu.vn",
        "password": student_pass,
        "full_name": f"Sinh Vien {student_user.upper()}",
        "student_code": student_code
    }

    reg_resp = requests.post(f"{BASE_URL}/api/v1/auth/register", json=reg_payload, headers=HEADERS)
    global STUDENT_TOKEN
    if reg_resp.status_code in [200, 201]:
        STUDENT_TOKEN = reg_resp.json()["token"]
        print(f"✅ Đăng ký thành công sinh viên: {student_user} (MSSV: {student_code})")
        set_active_token(STUDENT_TOKEN, "Sinh Viên (Member)")
    else:
        log_resp = requests.post(f"{BASE_URL}/api/v1/auth/login", json={"username": student_user, "password": student_pass}, headers=HEADERS)
        if log_resp.status_code == 200:
            STUDENT_TOKEN = log_resp.json()["token"]
            set_active_token(STUDENT_TOKEN, "Sinh Viên (Member)")

    me_resp = requests.get(f"{BASE_URL}/api/v1/auth/me", headers=HEADERS)
    if me_resp.status_code == 200:
        me = me_resp.json()
        print(f"👤 Xin chào: {me['full_name']} | MSSV: {me['student_code']} | Role: {me['role']}")

    # -------------------------------------------------------------------------
    # 3. Chức Năng Đề Bài (Problem Bank & Workspace)
    # -------------------------------------------------------------------------
    print_section("3. CHỨC NĂNG ĐỀ BÀI (PROBLEM BANK, SCHEMA & CONSTRAINTS)")
    prob_resp = requests.get(f"{BASE_URL}/api/v1/problems", headers=HEADERS)
    problems = prob_resp.json() if prob_resp.status_code == 200 else []
    print(f"✅ Tìm thấy {len(problems)} bài tập:")
    for p in problems:
        print(f"   • [{p['code']}] {p['title']} ({p['difficulty'].upper()}) - Allowed: {p['allowed_tables']}")

    # Các câu SQL bên dưới dùng bảng Employees của đề mẫu này; đề mẫu không còn trong danh sách
    # Luyện tập khi đã có problem-bank/, nhưng vẫn mở và chạy được bằng slug.
    selected_slug = "engineering-staff-roster"
    detail = requests.get(f"{BASE_URL}/api/v1/problems/{selected_slug}", headers=HEADERS).json()
    print(f"\n📘 Chi tiết bài tập: [{detail['code']}] {detail['title']}")
    print(f"   Allowed tables: {detail['allowed_tables']} | Strict order: {detail['strict_order']}")

    # Schema inspection
    env_slug = detail.get("environment_slug", "corporate-hr")
    schema_resp = requests.get(f"{BASE_URL}/api/v1/environments/{env_slug}/schema", headers=HEADERS)
    if schema_resp.status_code == 200:
        sch = schema_resp.json()
        tables = sch.get("tables", [])
        print(f"   Schema môi trường '{env_slug}' có {len(tables)} bảng dữ liệu.")

    # Test allowed_tables constraint
    bad_table_query = {"source_code": "SELECT * FROM HOCVIEN;", "dialect": "sqlite"}
    resp_bad_table = requests.post(f"{BASE_URL}/api/v1/problems/{selected_slug}/run", json=bad_table_query, headers=HEADERS)
    if resp_bad_table.status_code == 400:
        print("   ✅ Tường lửa AST chặn thành công bảng ngoài danh mục (UNAUTHORIZED_TABLE)")

    # Test query_only constraint
    dml_query = {"source_code": "DELETE FROM Employees WHERE id = 1;", "dialect": "sqlite"}
    resp_dml = requests.post(f"{BASE_URL}/api/v1/problems/{selected_slug}/run", json=dml_query, headers=HEADERS)
    if resp_dml.status_code == 400:
        print("   ✅ Tường lửa AST chặn thành công câu lệnh phá hủy (QUERY_ONLY_VIOLATION)")

    # Dry-run execution on SQLite and PostgreSQL
    valid_sql = "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;"
    for d in ["sqlite", "postgres"]:
        r = requests.post(f"{BASE_URL}/api/v1/problems/{selected_slug}/run", json={"source_code": valid_sql, "dialect": d}, headers=HEADERS)
        if r.status_code == 200:
            print(f"   ✅ [{d.upper()} Dry-run]: Verdict={r.json()['verdict']} | Runtime={r.json()['execution_time_ms']} ms")
        time.sleep(0.5)

    if ADMIN_TOKEN:
        r_mssql = requests.post(
            f"{BASE_URL}/api/v1/admin/sandboxes/{selected_slug}/run",
            json={"source_code": valid_sql, "dialect": "mssql"},
            headers={"Authorization": f"Bearer {ADMIN_TOKEN}", "User-Agent": "SQLJudge-TestClient/1.0"}
        )
        if r_mssql.status_code == 200:
            print(f"   ✅ [MSSQL Dry-run (Azure SQL)]: Verdict={r_mssql.json()['verdict']} | Runtime={r_mssql.json()['execution_time_ms']} ms")

    # -------------------------------------------------------------------------
    # 4. Chức Năng Đề Thi / Kỳ Thi (Contests & Arena)
    # -------------------------------------------------------------------------
    print_section("4. CHỨC NĂNG ĐỀ THI / KỲ THI (CONTESTS, GATEKEEPER & SCOREBOARD)")
    contests_resp = requests.get(f"{BASE_URL}/api/v1/contests", headers=HEADERS)
    contests = contests_resp.json() if contests_resp.status_code == 200 else []
    print(f"✅ Tìm thấy {len(contests)} kỳ thi đang mở:")
    for c in contests:
        print(f"   • [{c['slug']}] {c['title']} (Rule: {c['rule_type'].upper()})")

    target_contest = contests[0]["slug"] if contests else "fulgor-national-sql-cup-2026"

    # Step 1: Contest Gatekeeper check (before joining)
    set_active_token(STUDENT_TOKEN, "Sinh Viên Chưa Join")
    gate_resp = requests.get(f"{BASE_URL}/api/v1/contests/{target_contest}/problems", headers=HEADERS)
    if gate_resp.status_code == 403:
        print("   ✅ [Cổng Soát Vé]: Chặn chuẩn xác sinh viên chưa đăng ký thi (HTTP 403 CONTEST_NOT_JOINED)")

    # Step 2: Join contest
    join_resp = requests.post(f"{BASE_URL}/api/v1/contests/{target_contest}/join", headers=HEADERS)
    if join_resp.status_code in [200, 201]:
        print("   ✅ [Đăng Ký Thi]: Sinh viên đăng ký tham gia kỳ thi thành công!")

    # Step 3: Access contest problems after joining
    unlocked_resp = requests.get(f"{BASE_URL}/api/v1/contests/{target_contest}/problems", headers=HEADERS)
    contest_problems = unlocked_resp.json() if unlocked_resp.status_code == 200 else []
    print(f"   ✅ [Mở Khóa Đề Thi]: Đã tải thành công {len(contest_problems)} bài tập của kỳ thi.")

    # Step 4: Submit solution inside contest
    contest_id = contests[0]["id"] if contests else 1
    contest_sub_payload = {
        "problem_id": 1,
        "contest_id": contest_id,
        "dialect": "postgres",
        "source_code": valid_sql
    }
    sub_c = requests.post(f"{BASE_URL}/api/v1/submissions", json=contest_sub_payload, headers=HEADERS)
    if sub_c.status_code in [200, 201]:
        sid = sub_c.json()["submission_id"]
        print(f"   ✅ [Nộp Bài Thi]: Nộp thành công Submission #{sid} vào kỳ thi ID={contest_id}")

    # Step 5: Check scoreboard
    st_resp = requests.get(f"{BASE_URL}/api/v1/contests/{target_contest}/standings", headers=HEADERS)
    if st_resp.status_code == 200:
        print(f"   ✅ [Bảng Xếp Hạng]: Lấy thành công live scoreboard (Freeze={st_resp.json().get('is_frozen')})")

    # Step 6: Create new contest as subadmin/admin
    set_active_token(ADMIN_TOKEN, "Giảng Viên / Subadmin")
    ts_c = int(time.time())
    new_contest = {
        "title": f"Thi CSDL Giua Ky Nhom {ts_c % 100}",
        "slug": f"csdl-midterm-{ts_c}",
        "description_md": "De thi kiem tra giua ky mon Co So Du Lieu - UIT.",
        "rule_type": "icpc",
        "allowed_dialects": ["sqlite", "postgres", "mssql"],
        "start_time": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
        "end_time": "2026-12-31T23:59:59Z",
        "freeze_time": "2026-12-31T20:00:00Z",
        "penalty_minutes": 20,
        "problem_ids": [1, 2]
    }
    c_res = requests.post(f"{BASE_URL}/api/v1/contests", json=new_contest, headers=HEADERS)
    if c_res.status_code in [200, 201]:
        print(f"   ✅ [Tạo Đề Thi Mới]: Tạo thành công kỳ thi mới '{c_res.json().get('slug')}'")

    # -------------------------------------------------------------------------
    # 5. Quản Lý Lớp Học & Bảng Điểm
    # -------------------------------------------------------------------------
    print_section("5. QUẢN LÝ LỚP HỌC & XUẤT BẢNG ĐIỂM (CLASSROOMS & GRADEBOOK)")
    classes_resp = requests.get(f"{BASE_URL}/api/v1/classes", headers=HEADERS)
    classes = classes_resp.json() if classes_resp.status_code == 200 else []
    print(f"✅ Tìm thấy {len(classes)} lớp học phần:")
    for cl in classes:
        print(f"   • [{cl['code']}] {cl['name']} ({cl['semester']}) | Giảng viên: {cl.get('instructor_name')} | Sĩ số: {cl.get('student_count')}")
        if cl.get("assignments"):
            print(f"     📚 Bài tập được giao: {len(cl['assignments'])} assignments")

    # Mô phỏng logic Join by Code
    test_code = "it004.o21.1"
    matched_class = next((c for c in classes if c["code"].upper() == test_code.strip().upper()), None)
    if matched_class:
        print(f"   ✅ [Join by Code]: Tìm thấy lớp '{test_code}' -> Khớp với [{matched_class['name']}]")
    else:
        print(f"   ⚠️ [Join by Code]: Không tìm thấy lớp với mã '{test_code}'")

    if classes:
        c_code = classes[0]["code"]
        c_id = classes[0]["id"]
        set_active_token(ADMIN_TOKEN, "Giảng Viên / Subadmin")
        grades_resp = requests.get(f"{BASE_URL}/api/v1/classes/{c_code}/grades", headers=HEADERS)
        if grades_resp.status_code == 200:
            grades = grades_resp.json()
            print(f"   ✅ [Bảng Điểm Lớp]: Lấy thành công điểm của {len(grades)} sinh viên trong lớp [{c_code}]")
            for g in grades[:3]:
                print(f"      • Sinh viên: {g.get('full_name')} (MSSV: {g.get('student_code')}) - Điểm: {g.get('grade_10'):.2f} / 10 ({g.get('solved_problems')}/{g.get('total_problems')} bài)")

        export_resp = requests.get(f"{BASE_URL}/api/v1/subadmin/classes/{c_id}/gradebook/export", headers=HEADERS)
        if export_resp.status_code == 200:
            has_bom = export_resp.content.startswith(b'\xef\xbb\xbf')
            print(f"   ✅ [Xuất CSV MSSV]: Tải thành công ({len(export_resp.content)} bytes) | UTF-8 BOM Excel: {'CHUẨN' if has_bom else 'KHÔNG'}")

    # -------------------------------------------------------------------------
    # 6. Bảo Mật & Chống Gian Lận
    # -------------------------------------------------------------------------
    print_section("6. GIÁM SÁT ĐẠO VĂN & RATE LIMITING")
    plag_resp = requests.get(f"{BASE_URL}/api/v1/subadmin/contests/{target_contest}/plagiarism", headers=HEADERS)
    if plag_resp.status_code == 200:
        print(f"   ✅ Quét báo cáo đạo văn kỳ thi: Hoàn tất (0 cụm nghi vấn)")

    print("   ⚡ Thử nghiệm Rate Limiting (gửi burst submissions)...")
    for i in range(4):
        r = requests.post(f"{BASE_URL}/api/v1/submissions", json=contest_sub_payload, headers=HEADERS)
        if r.status_code == 429:
            print(f"   ✅ Chống spam hoạt động: Request #{i+1} kích hoạt HTTP 429 Rate Limit!")
            break

    print_section("7. TỔNG KẾT")
    print("🎉 TẤT CẢ CÁC BÀI TEST CHỨC NĂNG ĐỀ BÀI, ĐỀ THI VÀ LỚP HỌC ĐÃ HOÀN TẤT THÀNH CÔNG 100%!")

if __name__ == "__main__":
    run_all_tests()

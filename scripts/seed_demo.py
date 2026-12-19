"""Tạo dữ liệu demo cho SQL Judge qua API thật: tài khoản sinh viên mẫu, một kỳ thi ICPC dùng đề
T-SQL trong problem-bank/ có sẵn bài nộp đã chấm, và một lớp học chứa các sinh viên đó.

Bài nộp lấy từ chính problem-bank/: solution.sql (được Accepted) và các file trong wrong/ (bị chấm
sai). Nhờ vậy bảng xếp hạng kỳ thi và bảng điểm lớp đều tính từ bài nộp thật, không phải số liệu giả.

Cách chạy (cần stack đang chạy: docker compose -f deploy/docker-compose.yml up -d):

    python scripts/seed_demo.py

Chạy lại bao nhiêu lần cũng được: tài khoản đã có thì đăng nhập lại, kỳ thi đã có thì chỉ nộp những
bài còn thiếu (thêm --resubmit để nộp lại tất cả). Rớt mạng thì script tự thử lại; nếu vẫn phải dừng
giữa chừng, chạy lại đúng lệnh cũ là nộp tiếp. Lớp học, bài tập và thành viên lớp được kiểm tra/tạo qua API.
"""

from __future__ import annotations

import argparse
import http.client
import json
import sys
import time
import urllib.error
import urllib.request
from datetime import datetime, timedelta, timezone
from pathlib import Path

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")

ROOT = Path(__file__).resolve().parent.parent
BANK = ROOT / "problem-bank" / "problems"

CONTEST_SLUG = "it004-thuc-hanh-demo"
CONTEST_TITLE = "IT004 - Kiểm tra thực hành (demo)"
CONTEST_DESCRIPTION = (
    "Kỳ thi mẫu theo luật ICPC, gồm 5 đề T-SQL trên hai database QLBH và QLGV của môn Cơ sở dữ liệu. "
    "Bài nộp do script `scripts/seed_demo.py` tạo."
)
# Nhãn trong kỳ thi -> thư mục đề trong problem-bank/problems.
CONTEST_PROBLEMS = {
    "A": "qlbh-01-san-pham-trung-quoc",
    "B": "qlbh-03-hoa-don-vang-lai",
    "C": "qlbh-05-nuoc-co-3-muc-gia",
    "D": "qlgv-02-giao-vien-khong-phan-cong",
    "E": "qlgv-05-diem-csdl-lan-thi-sau-cung",
}

CLASS_CODE = "IT004.DEMO"
CLASS_NAME = "Cơ sở dữ liệu - Lớp demo"
CLASS_SEMESTER = "HK1-2026"
CLASS_INSTRUCTOR = "instructor_khanhvi"
CLASS_ASSIGNMENT_TITLE = "Bài thực hành số 1 - T-SQL QLBH & QLGV"

# (tên đăng nhập, họ tên, MSSV, các bài nộp theo thứ tự). Mỗi bài nộp là (nhãn đề, file):
# "ok" là solution.sql, tên khác là wrong/<tên>.sql.
STUDENTS = [
    ("sv_demo_01", "Nguyễn Văn An", "23520001", [
        ("A", "ok"), ("B", "so-sanh-bang-null"), ("B", "ok"), ("C", "ok"), ("D", "ok"),
        ("E", "diem-cao-nhat"), ("E", "ok"),
    ]),
    ("sv_demo_02", "Trần Thị Bình", "23520002", [
        ("A", "ok"), ("B", "ok"), ("C", "lon-hon-3"), ("C", "ok"), ("D", "not-in-gap-null"),
    ]),
    ("sv_demo_03", "Lê Hoàng Cường", "23520003", [
        ("A", "thieu-cot"), ("A", "ok"), ("D", "ok"), ("E", "chi-lan-thi-1"),
    ]),
    ("sv_demo_04", "Phạm Minh Dũng", "23520004", [
        ("A", "ok"), ("B", "ok"), ("C", "ok"), ("E", "ok"),
    ]),
    ("sv_demo_05", "Võ Thị Giang", "23520005", [
        ("A", "ok"), ("B", "dem-cot-null"),
    ]),
    ("sv_demo_06", "Đặng Quốc Huy", "23520006", [
        ("B", "ok"), ("D", "left-join-thieu-is-null"), ("D", "ok"),
    ]),
]

# Đề mỗi sinh viên giải đúng ở phần Luyện tập. Bảng điểm lớp chỉ tính bài luyện tập nộp sau khi giao
# bài tập và vào lớp, không tính bài nộp trong kỳ thi.
CLASS_PRACTICE = {
    "sv_demo_01": "ABCDE",
    "sv_demo_02": "ABCD",
    "sv_demo_03": "AD",
    "sv_demo_04": "ABCE",
    "sv_demo_05": "A",
    "sv_demo_06": "BD",
}

# Ca chép bài cho trang "Bài làm giống nhau", đề E (QLGV-05):
# - thêm hai bạn giải theo lời giải chuẩn, để thấy cách viết nào là phổ biến;
# - sv_demo_06 giải đúng bằng một cách hiếm gặp (ROW_NUMBER) có chú thích riêng;
# - sv_demo_03 (đã sai một lần) thử thêm một hướng khác, vẫn sai, rồi nộp lại đúng bài của
#   sv_demo_06 nhưng đổi chữ thường, xuống dòng và tên bí danh, giữ nguyên chú thích.
COPY_CASE_LABEL = "E"
COPY_CASE_STANDARD_SOLVERS = ["sv_demo_02", "sv_demo_05"]
COPY_CASE_ORIGINAL_USER = "sv_demo_06"
COPY_CASE_ORIGINAL = """-- danh so lan thi tu moi nhat ve cu, lay dong so 1
WITH XEP AS (
    SELECT MAHV, DIEM,
           ROW_NUMBER() OVER (PARTITION BY MAHV ORDER BY LANTHI DESC) AS STT
    FROM KETQUATHI
    WHERE MAMH = 'CSDL'
)
SELECT H.MAHV, H.HO, H.TEN, X.DIEM
FROM XEP X
JOIN HOCVIEN H ON H.MAHV = X.MAHV
WHERE X.STT = 1
"""
COPY_CASE_COPIER = "sv_demo_03"
COPY_CASE_COPIER_TRY = "diem-cao-nhat"
COPY_CASE_COPY = """-- danh so lan thi tu moi nhat ve cu, lay dong so 1
with XEP as (select mahv, diem, row_number() over (partition by mahv order by lanthi desc) as thutu
  from ketquathi where mamh = 'CSDL')
select hv.mahv, hv.ho, hv.ten, x.diem
from XEP x join hocvien hv on hv.mahv = x.mahv
where x.thutu = 1;
"""
COPY_CASE_GAP_S = 20

FINAL_WAIT_S = 90
NETWORK_TRIES = 6
NETWORK_WAIT_S = 5


class Api:
    def __init__(self, base_url: str) -> None:
        self.base_url = base_url.rstrip("/")

    def call(self, method: str, path: str, token: str | None = None, body: dict | None = None):
        """Gọi API, rớt mạng thì thử lại khi chắc chắn không gửi trùng.

        URLError là lỗi lúc kết nối hoặc gửi đi, nên thử lại được. Lỗi lúc chờ trả lời thì server có
        thể đã nhận yêu cầu, nên chỉ thử lại với GET.
        """
        for attempt in range(1, NETWORK_TRIES + 1):
            try:
                return self._call_once(method, path, token, body)
            except (OSError, http.client.HTTPException) as e:
                reason = getattr(e, "reason", None) or e
                not_sent = isinstance(e, urllib.error.URLError)
                refused = isinstance(reason, ConnectionRefusedError)
                if refused or attempt == NETWORK_TRIES or not (not_sent or method == "GET"):
                    die(f"Mất kết nối tới {self.base_url}: {reason}\n"
                        "       Kiểm tra mạng và server rồi chạy lại đúng lệnh cũ, script sẽ làm tiếp.")
                print(f"  [MẠNG] Không kết nối được, thử lại lần {attempt + 1}/{NETWORK_TRIES}...")
                time.sleep(NETWORK_WAIT_S)

    def _call_once(self, method: str, path: str, token: str | None, body: dict | None):
        data = json.dumps(body).encode() if body is not None else None
        req = urllib.request.Request(self.base_url + path, data=data, method=method)
        req.add_header("User-Agent", "SQLJudge-SeedDemo/1.0")
        if data is not None:
            req.add_header("Content-Type", "application/json")
        if token:
            req.add_header("Authorization", f"Bearer {token}")
        try:
            with urllib.request.urlopen(req, timeout=60) as res:
                status, raw = res.status, res.read()
        except urllib.error.HTTPError as e:
            status, raw = e.code, e.read()
        text = raw.decode("utf-8", errors="replace")
        try:
            return status, json.loads(text)
        except json.JSONDecodeError:
            return status, text

    def call_retry(self, method: str, path: str, token: str | None = None, body: dict | None = None):
        """Gọi API, gặp 429 thì chờ đúng số giây server yêu cầu rồi thử lại."""
        for _ in range(30):
            status, data = self.call(method, path, token, body)
            if status != 429:
                return status, data
            wait = data.get("retry_after_secs", 3) if isinstance(data, dict) else 3
            time.sleep(max(1, int(wait)))
        return status, data


def die(msg: str) -> None:
    print(f"[DỪNG] {msg}")
    sys.exit(2)


def read_env_value(env_file: Path, key: str) -> str | None:
    if not env_file.exists():
        return None
    for line in env_file.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if line.startswith(f"{key}="):
            return line.split("=", 1)[1].strip().strip('"').strip("'")
    return None


def login(api: Api, username: str, password: str) -> dict | None:
    status, data = api.call_retry(
        "POST", "/api/v1/auth/login", body={"username": username, "password": password}
    )
    return data if status == 200 and isinstance(data, dict) else None


def ensure_student(api: Api, username: str, full_name: str, code: str, password: str) -> dict:
    status, data = api.call_retry("POST", "/api/v1/auth/register", body={
        "username": username,
        "email": f"{username}@demo.sqljudge.local",
        "password": password,
        "full_name": full_name,
        "student_code": code,
    })
    if status in (200, 201) and isinstance(data, dict) and data.get("token"):
        print(f"  Đã tạo {username} ({full_name}).")
        return data
    auth = login(api, username, password)
    if auth is None:
        die(f"Không tạo được và không đăng nhập được {username} (HTTP {status}: {data}).")
    print(f"  {username} đã có, đăng nhập lại.")
    return auth


def source_for(slug: str, variant: str) -> str:
    folder = BANK / slug
    path = folder / "solution.sql" if variant == "ok" else folder / "wrong" / f"{variant}.sql"
    if not path.exists():
        die(f"Không thấy file {path.relative_to(ROOT)}.")
    return path.read_text(encoding="utf-8")


def submitted_sources(api: Api, token: str) -> set[str]:
    """Mã nguồn các bài tài khoản này đã nộp trong kỳ thi demo."""
    status, data = api.call_retry(
        "GET", f"/api/v1/submissions?mine=true&contest={CONTEST_SLUG}&limit=200", token
    )
    if status != 200 or not isinstance(data, list):
        die(f"Không đọc được danh sách bài đã nộp (HTTP {status}): {data}")
    return {normalize_source(s.get("source_code") or "") for s in data}


def normalize_source(source: str) -> str:
    return source.replace("\r\n", "\n").strip()


def wait_verdict(api: Api, token: str, submission_id: int) -> str:
    deadline = time.time() + FINAL_WAIT_S
    verdict = "Pending"
    while time.time() < deadline:
        status, data = api.call("GET", f"/api/v1/submissions/{submission_id}", token)
        if status == 200 and isinstance(data, dict):
            verdict = str(data.get("verdict", verdict))
            if verdict not in ("Pending", "Judging"):
                return verdict
        time.sleep(1.5)
    return f"{verdict} (hết {FINAL_WAIT_S}s chờ)"


def submit_copy_case(
    api: Api, admin_token: str, tokens: dict[str, str], problem_ids: dict[str, int], contest_id: int,
    done: dict[str, set[str]],
) -> None:
    status, report = api.call("GET", f"/api/v1/subadmin/contests/{CONTEST_SLUG}/plagiarism", admin_token)
    if status == 200 and isinstance(report, dict) and any(
        c.get("level") == "high" for c in report.get("cases", [])
    ):
        print("  Kỳ thi đã có ca nghi vấn cao, không nộp thêm.")
        return
    slug = CONTEST_PROBLEMS[COPY_CASE_LABEL]
    plan = [(u, source_for(slug, "ok"), "Accepted") for u in COPY_CASE_STANDARD_SOLVERS]
    plan += [
        (COPY_CASE_ORIGINAL_USER, COPY_CASE_ORIGINAL, "Accepted"),
        (COPY_CASE_COPIER, source_for(slug, COPY_CASE_COPIER_TRY), "WrongAnswer"),
        (COPY_CASE_COPIER, COPY_CASE_COPY, "Accepted"),
    ]
    for i, (username, source, expected) in enumerate(plan):
        if normalize_source(source) in done[username]:
            print(f"     {username} {COPY_CASE_LABEL} -> đã nộp từ lần trước")
            continue
        if i >= len(COPY_CASE_STANDARD_SOLVERS):
            time.sleep(COPY_CASE_GAP_S)
        status, data = api.call_retry("POST", "/api/v1/submissions", tokens[username], {
            "problem_id": problem_ids[COPY_CASE_LABEL],
            "contest_id": contest_id,
            "dialect": "mssql",
            "source_code": source,
        })
        if status not in (200, 201, 202) or not isinstance(data, dict):
            die(f"{username} nộp bài thất bại (HTTP {status}): {data}")
        verdict = wait_verdict(api, tokens[username], int(data["submission_id"]))
        mark = "  " if verdict == expected else "!!"
        print(f"  {mark} {username} {COPY_CASE_LABEL} -> {verdict}")


def submit_class_practice(api: Api, tokens: dict[str, str], problem_ids: dict[str, int]) -> None:
    """Nộp bài luyện tập cho bài tập của lớp, bỏ qua đề lớp đã ghi nhận là giải xong."""
    for username, labels in CLASS_PRACTICE.items():
        status, cls = api.call_retry("GET", f"/api/v1/classes/{CLASS_CODE}", tokens[username])
        if status != 200 or not isinstance(cls, dict):
            die(f"{username} không đọc được lớp {CLASS_CODE} (HTTP {status}): {cls}")
        solved = {
            p["slug"]
            for assignment in cls.get("assignments") or []
            for p in assignment.get("problems") or []
            if p.get("is_solved")
        }
        for label in labels:
            slug = CONTEST_PROBLEMS[label]
            if slug in solved:
                print(f"     {username} {label} luyện tập -> đã giải từ lần trước")
                continue
            status, data = api.call_retry("POST", "/api/v1/submissions", tokens[username], {
                "problem_id": problem_ids[label],
                "dialect": "mssql",
                "source_code": source_for(slug, "ok"),
            })
            if status not in (200, 201, 202) or not isinstance(data, dict):
                die(f"{username} nộp bài luyện tập {label} thất bại (HTTP {status}): {data}")
            verdict = wait_verdict(api, tokens[username], int(data["submission_id"]))
            mark = "  " if verdict == "Accepted" else "!!"
            print(f"  {mark} {username} {label} luyện tập -> {verdict}")


def find_contest(api: Api, token: str) -> dict | None:
    status, data = api.call("GET", f"/api/v1/contests/{CONTEST_SLUG}", token)
    return data if status == 200 and isinstance(data, dict) else None


def create_contest(api: Api, admin_token: str, problem_ids: dict[str, int]) -> dict:
    now = datetime.now(timezone.utc)
    end = now + timedelta(days=21)
    ordered_ids = [problem_ids[label] for label in sorted(CONTEST_PROBLEMS)]
    body = {
        "title": CONTEST_TITLE,
        "slug": CONTEST_SLUG,
        "description_md": CONTEST_DESCRIPTION,
        "rule_type": "icpc",
        "allowed_dialects": ["mssql"],
        "start_time": (now - timedelta(minutes=45)).isoformat(),
        "end_time": end.isoformat(),
        "freeze_time": (end - timedelta(hours=1)).isoformat(),
        "penalty_minutes": 20,
        "problem_ids": ordered_ids,
        "access_password": None,
        "problem_customizations": {
            str(problem_ids[label]): {"label": label, "points": 100} for label in CONTEST_PROBLEMS
        },
    }
    status, data = api.call_retry("POST", "/api/v1/contests", admin_token, body)
    if status not in (200, 201):
        die(f"Tạo kỳ thi thất bại (HTTP {status}): {data}")
    print(f"  Đã tạo kỳ thi {CONTEST_SLUG} (id {data.get('contestId')}).")
    contest = find_contest(api, admin_token)
    if contest is None:
        die("Tạo kỳ thi xong nhưng không đọc lại được.")
    return contest


def ensure_class(
    api: Api,
    admin_token: str,
    tokens: dict[str, str],
    problem_ids: dict[str, int],
) -> None:
    status, cls = api.call_retry("GET", f"/api/v1/classes/{CLASS_CODE}", admin_token)
    if status == 404:
        status, cls = api.call_retry("POST", "/api/v1/classes", admin_token, {
            "code": CLASS_CODE,
            "name": CLASS_NAME,
            "semester": CLASS_SEMESTER,
            "instructor_username": CLASS_INSTRUCTOR,
        })
        if status not in (200, 201, 409):
            die(f"Tạo lớp {CLASS_CODE} thất bại (HTTP {status}): {cls}")
        print(f"  Đã tạo lớp {CLASS_CODE}.")
    elif status != 200 or not isinstance(cls, dict):
        die(f"Không kiểm tra được lớp {CLASS_CODE} (HTTP {status}): {cls}")
    else:
        print(f"  Lớp {CLASS_CODE} đã có.")

    # Sinh viên vào lớp bằng mã mời, không phải mã lớp. Chỉ giáo viên phụ trách và admin đọc được mã.
    status, cls = api.call_retry("GET", f"/api/v1/classes/{CLASS_CODE}", admin_token)
    invite_code = cls.get("invite_code") if status == 200 and isinstance(cls, dict) else None
    if not invite_code:
        die(f"Không lấy được mã mời của lớp {CLASS_CODE} (HTTP {status}).")
    for username, token in tokens.items():
        status, data = api.call_retry("POST", "/api/v1/classes/join", token, {"code": invite_code})
        if status not in (200, 201):
            die(f"{username} không vào được lớp {CLASS_CODE} (HTTP {status}): {data}")

    status, cls = api.call_retry("GET", f"/api/v1/classes/{CLASS_CODE}", admin_token)
    if status != 200 or not isinstance(cls, dict):
        die(f"Không đọc lại được lớp {CLASS_CODE} (HTTP {status}): {cls}")

    assignments = cls.get("assignments") or []
    if not assignments:
        ordered_ids = [problem_ids[label] for label in sorted(CONTEST_PROBLEMS)]
        deadline = (datetime.now(timezone.utc) + timedelta(days=21)).isoformat()
        status, assign_data = api.call_retry(
            "POST",
            f"/api/v1/classes/{CLASS_CODE}/assignments",
            admin_token,
            {
                "title": CLASS_ASSIGNMENT_TITLE,
                "description_md": "5 đề T-SQL thực hành trên hai CSDL QLBH và QLGV.",
                "deadline": deadline,
                "allow_late": True,
                "late_penalty_pct": 20,
                "problem_ids": ordered_ids,
            },
        )
        if status not in (200, 201):
            die(f"Tạo bài tập cho lớp {CLASS_CODE} thất bại (HTTP {status}): {assign_data}")
        print(f"  Đã tạo bài tập '{CLASS_ASSIGNMENT_TITLE}' ({len(ordered_ids)} đề).")

    submit_class_practice(api, tokens, problem_ids)

    status, grades = api.call_retry("GET", f"/api/v1/classes/{CLASS_CODE}/grades", admin_token)
    if status != 200 or not isinstance(grades, list):
        die(f"Không đọc được bảng điểm lớp {CLASS_CODE} (HTTP {status}): {grades}")
    print(f"  Lớp {CLASS_CODE} có {len(grades)} sinh viên trong bảng điểm (qua API):")
    for row in grades:
        print(f"     {row.get('student_code')} {row.get('full_name')}: "
              f"{row.get('solved_problems')}/{row.get('total_problems')} đề, {row.get('grade_10')} điểm")


def main() -> None:
    parser = argparse.ArgumentParser(description="Tạo dữ liệu demo cho SQL Judge.")
    parser.add_argument("--base-url", default="http://127.0.0.1:8080")
    parser.add_argument("--env-file", default=str(ROOT / "deploy" / ".env"),
                        help="Đọc INITIAL_ADMIN_PASSWORD từ file này nếu không có --admin-password")
    parser.add_argument("--admin-password", help="Mật khẩu tài khoản admin")
    parser.add_argument("--student-password", default="SinhVienDemo@2026",
                        help="Mật khẩu chung của các tài khoản sinh viên mẫu")
    parser.add_argument("--compose-file", default=str(ROOT / "deploy" / "docker-compose.yml"),
                        help=argparse.SUPPRESS)
    parser.add_argument("--skip-class", action="store_true",
                        help="Bỏ qua bước tạo lớp học và bài tập mẫu")
    parser.add_argument("--resubmit", action="store_true",
                        help="Nộp lại toàn bộ bài dù kỳ thi đã có")
    parser.add_argument("--copy-case", action="store_true",
                        help="Chỉ nộp thêm ca chép bài nếu kỳ thi chưa có ca nghi vấn cao")
    args = parser.parse_args()

    api = Api(args.base_url)
    status, _ = api.call("GET", "/health")
    if status != 200:
        die(f"Không gọi được {args.base_url}/health. Server đã chạy chưa?")

    admin_pw = args.admin_password or read_env_value(Path(args.env_file), "INITIAL_ADMIN_PASSWORD")
    if not admin_pw:
        die("Không có mật khẩu admin. Thêm --admin-password hoặc đặt INITIAL_ADMIN_PASSWORD trong deploy/.env.")
    admin = login(api, "admin", admin_pw)
    if admin is None:
        die("Đăng nhập admin thất bại. Kiểm tra INITIAL_ADMIN_PASSWORD.")
    admin_token = admin["token"]

    print("=== 1. Đề trong kỳ thi ===")
    status, problems = api.call("GET", "/api/v1/problems", admin_token)
    if status != 200 or not isinstance(problems, list):
        die(f"Không lấy được danh sách đề (HTTP {status}).")
    by_slug = {p["slug"]: p for p in problems}
    problem_ids: dict[str, int] = {}
    for label, slug in sorted(CONTEST_PROBLEMS.items()):
        if slug not in by_slug:
            die(f"Server chưa có đề {slug}. Build lại server để nạp problem-bank/ mới.")
        problem_ids[label] = by_slug[slug]["id"]
        print(f"  {label}. {by_slug[slug]['code']} {by_slug[slug]['title']}")

    print("\n=== 2. Tài khoản sinh viên ===")
    tokens: dict[str, str] = {}
    for username, full_name, code, _ in STUDENTS:
        tokens[username] = ensure_student(api, username, full_name, code, args.student_password)["token"]

    print("\n=== 3. Kỳ thi ===")
    contest = find_contest(api, admin_token)
    already = contest is not None
    if already:
        print(f"  Kỳ thi {CONTEST_SLUG} đã có (id {contest['id']}).")
    else:
        contest = create_contest(api, admin_token, problem_ids)
    contest_id = int(contest["id"])

    for username, *_ in STUDENTS:
        status, data = api.call_retry("POST", f"/api/v1/contests/{CONTEST_SLUG}/join", tokens[username], {})
        if status not in (200, 201, 409):
            die(f"{username} không tham gia được kỳ thi (HTTP {status}): {data}")

    print("\n=== 4. Bài nộp ===")
    done: dict[str, set[str]] = {username: set() for username in tokens}
    if already and not args.resubmit:
        done = {username: submitted_sources(api, token) for username, token in tokens.items()}
    if already and args.copy_case and not args.resubmit:
        print("  Bỏ qua bài nộp thường (--copy-case).")
    else:
        unexpected = 0
        for username, _, _, plan in STUDENTS:
            for label, variant in plan:
                slug = CONTEST_PROBLEMS[label]
                source = source_for(slug, variant)
                if normalize_source(source) in done[username]:
                    print(f"     {username} {label} {variant:<24} -> đã nộp từ lần trước")
                    continue
                status, data = api.call_retry("POST", "/api/v1/submissions", tokens[username], {
                    "problem_id": problem_ids[label],
                    "contest_id": contest_id,
                    "dialect": "mssql",
                    "source_code": source,
                })
                if status == 400 and isinstance(data, dict) and variant != "ok":
                    # Lớp chặn câu lệnh từ chối ngay, bài không được lưu thành bài nộp.
                    print(f"     {username} {label} {variant:<24} -> bị chặn: {data.get('error_code')}")
                    continue
                if status not in (200, 201, 202) or not isinstance(data, dict):
                    die(f"{username} nộp đề {label} thất bại (HTTP {status}): {data}")
                verdict = wait_verdict(api, tokens[username], int(data["submission_id"]))
                expected_ok = variant == "ok"
                ok = (verdict == "Accepted") == expected_ok
                unexpected += 0 if ok else 1
                mark = "  " if ok else "!!"
                print(f"  {mark} {username} {label} {variant:<24} -> {verdict}")
        if unexpected:
            print(f"  [CẢNH BÁO] {unexpected} bài nộp ra kết quả khác dự kiến (đánh dấu !!).")

    print("\n=== 4b. Ca chép bài ===")
    submit_copy_case(api, admin_token, tokens, problem_ids, contest_id, done)

    if args.skip_class:
        print("\n=== 5. Lớp học: bỏ qua (--skip-class) ===")
    else:
        print("\n=== 5. Lớp học ===")
        ensure_class(api, admin_token, tokens, problem_ids)

    print("\n=== Xong ===")
    print(f"  Kỳ thi:       /contests/{CONTEST_SLUG}  (bảng xếp hạng: /contests/{CONTEST_SLUG}/standings)")
    print(f"  Bài giống nhau: /contests/{CONTEST_SLUG}/plagiarism  (đăng nhập admin hoặc giảng viên)")
    print(f"  Lớp học:      /classes/{CLASS_CODE}")
    print(f"  Sinh viên:    sv_demo_01 ... sv_demo_06, mật khẩu {args.student_password}")


if __name__ == "__main__":
    main()

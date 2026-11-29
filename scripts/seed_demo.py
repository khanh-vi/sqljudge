"""Tạo dữ liệu demo cho SQL Judge qua API thật: tài khoản sinh viên mẫu, một kỳ thi ICPC dùng đề
T-SQL trong problem-bank/ có sẵn bài nộp đã chấm, và một lớp học chứa các sinh viên đó.

Bài nộp lấy từ chính problem-bank/: solution.sql (được Accepted) và các file trong wrong/ (bị chấm
sai). Nhờ vậy bảng xếp hạng kỳ thi và bảng điểm lớp đều tính từ bài nộp thật, không phải số liệu giả.

Cách chạy (cần stack đang chạy: docker compose -f deploy/docker-compose.yml up -d):

    python scripts/seed_demo.py

Chạy lại bao nhiêu lần cũng được: tài khoản đã có thì đăng nhập lại, kỳ thi đã có thì không nộp
thêm bài (trừ khi thêm --resubmit), lớp và thành viên đã có thì giữ nguyên.

Lớp học: server chưa có API tạo lớp (phần của Thịnh), nên script ghi thẳng vào Postgres bằng
`docker compose exec postgres psql`. Khi có API lớp học thì đổi bước này sang gọi API.
"""

from __future__ import annotations

import argparse
import json
import subprocess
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
CLASS_INSTRUCTOR = "instructor_khanhvi"  # giảng viên mẫu server tự tạo khi khởi động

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

FINAL_WAIT_S = 90


class Api:
    def __init__(self, base_url: str) -> None:
        self.base_url = base_url.rstrip("/")

    def call(self, method: str, path: str, token: str | None = None, body: dict | None = None):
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


def psql(compose_file: Path, sql: str) -> str:
    cmd = [
        "docker", "compose", "-f", str(compose_file), "exec", "-T", "postgres",
        "psql", "-U", "sqljudge", "-d", "sqljudge", "-v", "ON_ERROR_STOP=1", "-q", "-t", "-A",
    ]
    res = subprocess.run(cmd, input=sql, capture_output=True, text=True, encoding="utf-8")
    if res.returncode != 0:
        die(f"Lệnh psql thất bại: {res.stderr.strip() or res.stdout.strip()}")
    return res.stdout.strip()


def sql_literal(value: str) -> str:
    return "'" + value.replace("'", "''") + "'"


def ensure_class(compose_file: Path, usernames: list[str], contest_id: int) -> None:
    members = ", ".join(sql_literal(u) for u in usernames)
    sql = f"""
INSERT INTO classes (code, name, semester, instructor_id)
SELECT {sql_literal(CLASS_CODE)}, {sql_literal(CLASS_NAME)}, {sql_literal(CLASS_SEMESTER)}, id
FROM users WHERE username = {sql_literal(CLASS_INSTRUCTOR)}
ON CONFLICT (code) DO NOTHING;

INSERT INTO class_members (class_id, user_id)
SELECT c.id, u.id FROM classes c, users u
WHERE c.code = {sql_literal(CLASS_CODE)} AND u.username IN ({members})
ON CONFLICT DO NOTHING;

UPDATE contests SET class_id = (SELECT id FROM classes WHERE code = {sql_literal(CLASS_CODE)})
WHERE id = {int(contest_id)};

SELECT COUNT(*) FROM class_members cm JOIN classes c ON c.id = cm.class_id
WHERE c.code = {sql_literal(CLASS_CODE)};
"""
    count = psql(compose_file, sql).splitlines()[-1]
    print(f"  Lớp {CLASS_CODE} có {count} sinh viên, đã gắn với kỳ thi {CONTEST_SLUG}.")


def main() -> None:
    parser = argparse.ArgumentParser(description="Tạo dữ liệu demo cho SQL Judge.")
    parser.add_argument("--base-url", default="http://127.0.0.1:8080")
    parser.add_argument("--env-file", default=str(ROOT / "deploy" / ".env"),
                        help="Đọc INITIAL_ADMIN_PASSWORD từ file này nếu không có --admin-password")
    parser.add_argument("--admin-password", help="Mật khẩu tài khoản admin")
    parser.add_argument("--student-password", default="SinhVienDemo@2026",
                        help="Mật khẩu chung của các tài khoản sinh viên mẫu")
    parser.add_argument("--compose-file", default=str(ROOT / "deploy" / "docker-compose.yml"))
    parser.add_argument("--skip-class", action="store_true",
                        help="Bỏ qua bước tạo lớp (khi không chạy được docker compose, ví dụ server trên mạng)")
    parser.add_argument("--resubmit", action="store_true",
                        help="Nộp lại toàn bộ bài dù kỳ thi đã có")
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
    if already and not args.resubmit:
        print("  Kỳ thi đã có từ lần chạy trước nên không nộp thêm. Thêm --resubmit để nộp lại.")
    else:
        unexpected = 0
        for username, _, _, plan in STUDENTS:
            for label, variant in plan:
                slug = CONTEST_PROBLEMS[label]
                status, data = api.call_retry("POST", "/api/v1/submissions", tokens[username], {
                    "problem_id": problem_ids[label],
                    "contest_id": contest_id,
                    "dialect": "mssql",
                    "source_code": source_for(slug, variant),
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

    if args.skip_class:
        print("\n=== 5. Lớp học: bỏ qua (--skip-class) ===")
    else:
        print("\n=== 5. Lớp học ===")
        ensure_class(Path(args.compose_file), [s[0] for s in STUDENTS], contest_id)

    print("\n=== Xong ===")
    print(f"  Kỳ thi:       /contests/{CONTEST_SLUG}  (bảng xếp hạng: /contests/{CONTEST_SLUG}/standings)")
    print(f"  Lớp học:      /classes/{CLASS_CODE}")
    print(f"  Sinh viên:    sv_demo_01 ... sv_demo_06, mật khẩu {args.student_password}")


if __name__ == "__main__":
    main()

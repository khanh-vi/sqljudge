from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import time
import urllib.error
import urllib.request
from datetime import datetime, timedelta, timezone
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_COMPOSE_FILE = REPO_ROOT / "deploy" / "docker-compose.yml"
DEPLOY_ENV_FILE = REPO_ROOT / "deploy" / ".env"
PROBLEM_BANK_DIR = REPO_ROOT / "problem-bank" / "problems"

STUDENT_PASSWORD = "MatKhauSinhVien-123"
SAMPLE_PROBLEM = "engineering-staff-roster"
SUBMISSION_SQL = "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering';"
CONTEST_SUBMISSION_SQL = "SELECT id, name FROM Employees;"
PENDING_VERDICTS = {"Pending", "Judging"}

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")


# lệnh call API HTTP cho các test persistence


class Api:
    def __init__(self, base_url: str) -> None:
        self.base_url = base_url.rstrip("/")

    def call(self, method: str, path: str, token: str | None = None, body: dict | None = None):
        data = json.dumps(body).encode() if body is not None else None
        req = urllib.request.Request(self.base_url + path, data=data, method=method)
        req.add_header("User-Agent", "SQLJudge-PersistenceTest/1.0")
        if data is not None:
            req.add_header("Content-Type", "application/json")
        if token:
            req.add_header("Authorization", f"Bearer {token}")
        try:
            with urllib.request.urlopen(req, timeout=30) as res:
                status, raw = res.status, res.read()
        except urllib.error.HTTPError as e:
            status, raw = e.code, e.read()
        text = raw.decode("utf-8", errors="replace")
        try:
            return status, json.loads(text)
        except json.JSONDecodeError:
            return status, text

    def is_up(self) -> bool:
        try:
            status, _ = self.call("GET", "/health")
            return status == 200
        except (urllib.error.URLError, ConnectionError, TimeoutError, OSError):
            return False

    def wait_until_up(self, timeout_s: int) -> bool:
        deadline = time.time() + timeout_s
        while time.time() < deadline:
            if self.is_up():
                return True
            time.sleep(2)
        return False


# Kết quả


class Report:
    def __init__(self) -> None:
        self.failures: list[str] = []
        self.passed = 0

    def check(self, ok: bool, name: str, detail: str = "") -> bool:
        if ok:
            self.passed += 1
            print(f" [ĐẠT] {name}")
        else:
            self.failures.append(name)
            print(f" [LỖI] {name}")
            if detail:
                print(f"{detail}")
        return ok


class Abort(Exception):
    """Chờ đợi người dùng khởi động lại server, nếu không thì dừng hẳn test."""


def require(ok: bool, message: str) -> None:
    if not ok:
        raise Abort(message)


def section(title: str) -> None:
    print(f"\n=== {title} ===")


# Các bước


def bank_slugs() -> list[str]:
    if not PROBLEM_BANK_DIR.is_dir():
        return []
    return sorted(p.name for p in PROBLEM_BANK_DIR.iterdir() if (p / "problem.toml").is_file())


def problem_ids(api: Api, slugs: list[str]) -> dict[str, int | None]:
    ids: dict[str, int | None] = {}
    for slug in slugs:
        status, body = api.call("GET", f"/api/v1/problems/{slug}")
        ids[slug] = body.get("id") if status == 200 and isinstance(body, dict) else None
    return ids


def read_env_value(path: Path, key: str) -> str | None:
    """Đọc một biến từ file .env (KEY=value). Không in giá trị ra màn hình."""
    if not path.is_file():
        return None
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        k, v = line.split("=", 1)
        if k.strip() == key:
            return v.strip().strip('"').strip("'")
    return None


def submit(api: Api, token: str, body: dict) -> tuple[int, object]:
    """Nộp bài; nếu bị giới hạn tốc độ (429) thì chờ rồi thử lại tối đa 3 lần."""
    for _ in range(3):
        status, res = api.call("POST", "/api/v1/submissions", token=token, body=body)
        if status != 429:
            return status, res
        wait = res.get("retry_after_secs", 5) if isinstance(res, dict) else 5
        print(f"  Bị giới hạn tốc độ nộp bài, chờ {wait} giây...")
        time.sleep(min(int(wait) + 1, 60))
    return status, res


def wait_for_verdict(api: Api, token: str, submission_id: int, timeout_s: int = 90) -> str | None:
    """Chờ bài nộp được chấm xong; trả về verdict, hoặc None nếu quá thời gian."""
    deadline = time.time() + timeout_s
    while time.time() < deadline:
        status, body = api.call("GET", f"/api/v1/submissions/{submission_id}", token=token)
        if status == 200 and isinstance(body, dict) and body.get("verdict") not in PENDING_VERDICTS:
            return body.get("verdict")
        time.sleep(2)
    return None


def contest_snapshot(api: Api, slug: str, token: str, user_id: int) -> dict:
    """Lấy những gì cần so sánh trước và sau khi khởi động lại."""
    _, detail = api.call("GET", f"/api/v1/contests/{slug}", token=token)
    _, problems = api.call("GET", f"/api/v1/contests/{slug}/problems", token=token)
    _, standings = api.call("GET", f"/api/v1/contests/{slug}/standings", token=token)
    detail = detail if isinstance(detail, dict) else {}
    rows = standings.get("standings", []) if isinstance(standings, dict) else []
    row = next((r for r in rows if r.get("user_id") == user_id), None)
    return {
        "contest": {
            k: detail.get(k)
            for k in ("id", "slug", "title", "rule_type", "allowed_dialects", "penalty_minutes",
                      "start_time", "end_time", "freeze_time")
        },
        "is_joined": detail.get("is_joined"),
        "problems": problems if isinstance(problems, list) else None,
        "standing": None
        if row is None
        else {
            "total_score": row.get("total_score"),
            "total_penalty_sec": row.get("total_penalty_sec"),
            "problem_breakdown": row.get("problem_breakdown"),
        },
    }


def restart_server(api: Api, mode: str, compose_file: Path, service: str, timeout_s: int) -> None:
    if mode == "compose":
        cmd = ["docker", "compose", "-f", str(compose_file), "restart", service]
        print(f"  Chạy: {' '.join(cmd)}")
        result = subprocess.run(cmd, capture_output=True, text=True)
        require(
            result.returncode == 0,
            f"Lệnh khởi động lại thất bại (mã {result.returncode}):\n{result.stderr.strip()}",
        )
    else:
        print("Hãy khởi động lại server ngay bây giờ (ví dụ: nút Restart trên Render, hoặc tắt tiến trình cargo run rồi chạy lại).")
        input("Nhấn Enter khi server đã được khởi động lại")

    # Chờ server thật sự tắt rồi mới chờ nó lên lại, để không kiểm tra nhầm tiến trình cũ.
    time.sleep(3)
    print(f"  Chờ /health trả 200")
    require(api.wait_until_up(timeout_s), "Server không lên lại sau khi khởi động lại.")
    print("  Server đã lên lại.")


def run(args: argparse.Namespace) -> Report:
    api = Api(args.base_url)
    report = Report()
    suffix = int(time.time() * 1000)
    username = f"sv_luu_{suffix}"
    slugs = bank_slugs()

    section(f"0. Kết nối {api.base_url}")
    require(
        api.is_up(),
        f"Không gọi được {api.base_url}/health. Server đã chạy chưa? "
        "(docker compose -f deploy/docker-compose.yml up -d)",
    )
    print("Server đang chạy.")
    print(f"Tìm thấy {len(slugs)} đề trong problem-bank/")

    section("1. Ghi dữ liệu trước khi khởi động lại")

    status, reg = api.call(
        "POST",
        "/api/v1/auth/register",
        body={
            "username": username,
            "email": f"{username}@example.test",
            "password": STUDENT_PASSWORD,
            "full_name": "Sinh Vien Kiem Thu",
            "student_code": f"SV{suffix}",
        },
    )
    require(status == 200, f"Đăng ký tài khoản thất bại ({status}): {reg}")
    user_id = reg["user"]["id"]
    token = reg["token"]
    print(f"  Đã đăng ký {username} (id {user_id}).")

    ids_before = problem_ids(api, slugs)
    missing = [s for s, i in ids_before.items() if i is None]
    report.check(
        not missing,
        "Mọi đề trong problem-bank/ có trong database",
        f"Thiếu: {', '.join(missing)}",
    )

    status, sample = api.call("GET", f"/api/v1/problems/{SAMPLE_PROBLEM}")
    require(status == 200, f"Không thấy đề mẫu {SAMPLE_PROBLEM} ({status}): {sample}")
    sample_id = sample["id"]

    status, sub = submit(
        api,
        token,
        {"problem_id": sample_id, "dialect": "sqlite", "source_code": SUBMISSION_SQL},
    )
    require(status == 200, f"Nộp bài thất bại ({status}): {sub}")
    submission_id = sub["submission_id"]
    print(f"  Đã nộp bài #{submission_id} cho đề {SAMPLE_PROBLEM}.")
    # Chờ chấm xong để sinh viên được nộp bài tiếp (mỗi người chỉ một bài đang chấm).
    verdict = wait_for_verdict(api, token, submission_id)
    print(f"  Bài #{submission_id} đã chấm: {verdict or 'chưa xong sau 90 giây'}.")

    # ---------------------------------------------------------------- Kỳ thi
    contest = None
    admin_password = args.admin_password or os.environ.get("SQLJUDGE_ADMIN_PASSWORD")
    if not admin_password and args.base_url.startswith(("http://127.0.0.1", "http://localhost")):
        admin_password = read_env_value(DEPLOY_ENV_FILE, "INITIAL_ADMIN_PASSWORD")

    if args.skip_contest:
        print("  Bỏ qua phần kỳ thi (--skip-contest).")
    elif not admin_password:
        print("  [BỎ QUA] Phần kỳ thi: không có mật khẩu admin (--admin-password, biến "
              "SQLJUDGE_ADMIN_PASSWORD, hoặc INITIAL_ADMIN_PASSWORD trong deploy/.env).")
    else:
        section("1b. Tạo kỳ thi, tham gia và nộp bài trong kỳ thi")
        status, admin = api.call(
            "POST", "/api/v1/auth/login", body={"username": args.admin_user, "password": admin_password}
        )
        require(status == 200, f"Đăng nhập admin '{args.admin_user}' thất bại ({status}). "
                               "Kiểm tra mật khẩu admin.")
        admin_token = admin["token"]

        now = datetime.now(timezone.utc).replace(microsecond=0)
        contest_slug = f"kt-luu-{suffix}"
        status, created = api.call(
            "POST",
            "/api/v1/contests",
            token=admin_token,
            body={
                "title": "Kỳ thi kiểm thử lưu dữ liệu",
                "slug": contest_slug,
                "description_md": "Tạo tự động bởi scripts/test_persistence.py",
                "rule_type": "icpc",
                "allowed_dialects": ["sqlite"],
                "start_time": (now - timedelta(minutes=5)).isoformat(),
                "end_time": (now + timedelta(hours=2)).isoformat(),
                "freeze_time": (now + timedelta(hours=1)).isoformat(),
                "penalty_minutes": 20,
                "problem_ids": [sample_id],
            },
        )
        require(status == 201, f"Tạo kỳ thi thất bại ({status}): {created}")
        print(f"  Admin đã tạo kỳ thi {contest_slug} (id {created['contestId']}).")

        status, joined = api.call("POST", f"/api/v1/contests/{contest_slug}/join", token=token, body={})
        require(status == 200, f"Sinh viên tham gia kỳ thi thất bại ({status}): {joined}")
        print(f"  {username} đã tham gia kỳ thi.")

        status, csub = submit(
            api,
            token,
            {
                "problem_id": sample_id,
                "dialect": "sqlite",
                "source_code": CONTEST_SUBMISSION_SQL,
                "contest_id": created["contestId"],
            },
        )
        require(status == 200, f"Nộp bài trong kỳ thi thất bại ({status}): {csub}")
        contest_submission_id = csub["submission_id"]
        cverdict = wait_for_verdict(api, token, contest_submission_id)
        print(f"  Đã nộp bài #{contest_submission_id} trong kỳ thi, kết quả: {cverdict or 'chưa chấm xong'}.")

        before = contest_snapshot(api, contest_slug, token, user_id)
        report.check(
            before["standing"] is not None,
            "Bảng xếp hạng có dòng của sinh viên sau khi bài được chấm",
            f"Standings: {before}",
        )
        contest = {
            "slug": contest_slug,
            "id": created["contestId"],
            "submission_id": contest_submission_id,
            "before": before,
        }

    section("2. Khởi động lại server")
    restart_server(api, args.restart, Path(args.compose_file), args.service, args.timeout)


    section("3. Kiểm tra sau khi khởi động lại")

    # Tài khoản
    status, login = api.call(
        "POST",
        "/api/v1/auth/login",
        body={"username": username, "password": STUDENT_PASSWORD},
    )
    if report.check(
        status == 200,
        "Đăng nhập lại được bằng mật khẩu cũ",
        f"HTTP {status}: {login}",
    ):
        report.check(
            login["user"]["id"] == user_id,
            "Tài khoản giữ nguyên id",
            f"Trước: {user_id}, sau: {login['user']['id']}",
        )
        new_token = login["token"]
        status, me = api.call("GET", "/api/v1/auth/me", token=new_token)
        report.check(
            status == 200
            and me.get("username") == username
            and me.get("full_name") == "Sinh Vien Kiem Thu",
            "/auth/me trả đúng thông tin tài khoản",
            f"HTTP {status}: {me}",
        )
    else:
        new_token = token  # JWT cũ vẫn còn hạn; dùng tạm để kiểm tra tiếp

    # Bài nộp
    status, saved = api.call("GET", f"/api/v1/submissions/{submission_id}", token=new_token)
    if report.check(
        status == 200,
        f"Bài nộp #{submission_id} vẫn còn",
        f"HTTP {status}: {saved}",
    ):
        report.check(saved.get("user_id") == user_id, "Bài nộp đúng người nộp", f"user_id = {saved.get('user_id')}")
        report.check(saved.get("problem_id") == sample_id, "Bài nộp đúng đề", f"problem_id = {saved.get('problem_id')}")
        report.check(saved.get("dialect") == "sqlite", "Bài nộp đúng dialect", f"dialect = {saved.get('dialect')}")
        report.check(
            saved.get("source_code") == SUBMISSION_SQL,
            "Bài nộp giữ nguyên code",
            f"source_code = {saved.get('source_code')!r}",
        )

    # Đề
    ids_after = problem_ids(api, slugs)
    changed = [s for s in slugs if ids_before[s] != ids_after[s]]
    report.check(
        not changed,
        "Id các đề không đổi sau khi server nạp lại problem-bank/",
        "Đổi id: " + ", ".join(f"{s} ({ids_before[s]} -> {ids_after[s]})" for s in changed),
    )

    status, problems = api.call("GET", "/api/v1/problems")
    if report.check(status == 200 and isinstance(problems, list), "Lấy được danh sách đề", f"HTTP {status}"):
        dupes = [s for s in slugs if sum(1 for p in problems if p.get("slug") == s) != 1]
        report.check(not dupes, "Mỗi đề chỉ có một bản (không bị nhân đôi)", f"Trùng hoặc thiếu: {', '.join(dupes)}")

    # Người dùng
    status, users = api.call("GET", f"/api/v1/users?search={username}")
    report.check(
        status == 200 and isinstance(users, list) and any(u.get("username") == username for u in users),
        "Tài khoản mới có trong danh sách người dùng",
        f"HTTP {status}: {users}",
    )

    # Kỳ thi
    if contest:
        after = contest_snapshot(api, contest["slug"], new_token, user_id)
        before = contest["before"]
        report.check(
            after["contest"]["id"] == contest["id"],
            "Kỳ thi vẫn còn, giữ nguyên id",
            f"Sau khi khởi động lại: {after['contest']}",
        )
        report.check(
            after["contest"] == before["contest"],
            "Thông tin kỳ thi không đổi (tên, luật, dialect, giờ bắt đầu/kết thúc/đóng băng, phạt)",
            f"Trước: {before['contest']}\n         Sau:   {after['contest']}",
        )
        report.check(
            after["is_joined"] is True,
            "Sinh viên vẫn là thí sinh của kỳ thi",
            f"is_joined = {after['is_joined']}",
        )
        report.check(
            after["problems"] == before["problems"] and bool(after["problems"]),
            "Danh sách đề của kỳ thi không đổi",
            f"Trước: {before['problems']}\n         Sau:   {after['problems']}",
        )
        status, csaved = api.call("GET", f"/api/v1/submissions/{contest['submission_id']}", token=new_token)
        report.check(
            status == 200 and csaved.get("contest_id") == contest["id"],
            f"Bài nộp #{contest['submission_id']} vẫn gắn với kỳ thi",
            f"HTTP {status}: contest_id = {csaved.get('contest_id') if isinstance(csaved, dict) else csaved}",
        )
        report.check(
            after["standing"] is not None and after["standing"] == before["standing"],
            "Dòng bảng xếp hạng của sinh viên không đổi (điểm, phạt, từng đề)",
            f"Trước: {before['standing']}\n         Sau:   {after['standing']}",
        )

    return report


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Kiểm thử: tắt rồi mở lại server SQL Judge, dữ liệu vẫn còn."
    )
    parser.add_argument("--base-url", default="http://127.0.0.1:8080", help="Địa chỉ server (mặc định %(default)s)")
    parser.add_argument(
        "--restart",
        choices=["compose", "manual"],
        default="compose",
        help="compose: tự chạy 'docker compose restart'; manual: bạn tự khởi động lại (mặc định %(default)s)",
    )
    parser.add_argument("--compose-file", default=str(DEFAULT_COMPOSE_FILE), help="File docker compose")
    parser.add_argument("--service", default="server", help="Tên service server trong docker compose")
    parser.add_argument("--timeout", type=int, default=120, help="Số giây tối đa chờ server lên lại")
    parser.add_argument("--admin-user", default="admin", help="Tài khoản admin để tạo kỳ thi (mặc định %(default)s)")
    parser.add_argument(
        "--admin-password",
        default=None,
        help="Mật khẩu admin. Nếu bỏ trống: lấy từ biến SQLJUDGE_ADMIN_PASSWORD, hoặc "
        "INITIAL_ADMIN_PASSWORD trong deploy/.env khi chạy trên máy",
    )
    parser.add_argument("--skip-contest", action="store_true", help="Bỏ qua phần kiểm tra kỳ thi")
    args = parser.parse_args()

    try:
        report = run(args)
    except Abort as e:
        print(f"\n[DỪNG] {e}")
        return 2

    section("Kết quả")
    total = report.passed + len(report.failures)
    print(f"  {report.passed}/{total} kiểm tra đạt")
    if report.failures:
        print("  Không đạt:")
        for name in report.failures:
            print(f"    - {name}")
        return 1
    print("  Dữ liệu được lưu  qua lần khởi động lại")
    return 0


if __name__ == "__main__":
    sys.exit(main())

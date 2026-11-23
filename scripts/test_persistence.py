#!/usr/bin/env python3
"""Kiểm thử tầng lưu dữ liệu: tắt rồi mở lại server, dữ liệu vẫn còn.

Script gọi API của một server SQL Judge đang chạy (có DATABASE_URL), ghi dữ liệu,
khởi động lại server, rồi kiểm tra dữ liệu còn nguyên.

Chỉ dùng thư viện chuẩn của Python 3, không cần cài thêm gì.

Cách chạy: xem docs/kiem-thu-luu-du-lieu.md. Nhanh nhất:

    docker compose -f deploy/docker-compose.yml up -d --build
    python scripts/test_persistence.py

Server trên mạng (Render): khởi động lại bằng tay khi script yêu cầu.

    python scripts/test_persistence.py --base-url https://<server> --restart manual
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_COMPOSE_FILE = REPO_ROOT / "deploy" / "docker-compose.yml"
PROBLEM_BANK_DIR = REPO_ROOT / "problem-bank" / "problems"

STUDENT_PASSWORD = "MatKhauSinhVien-123"
SAMPLE_PROBLEM = "engineering-staff-roster"
SUBMISSION_SQL = "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering';"

# Windows console mặc định không phải UTF-8; tránh lỗi khi in tiếng Việt.
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")


# --------------------------------------------------------------------------- HTTP


class Api:
    def __init__(self, base_url: str) -> None:
        self.base_url = base_url.rstrip("/")

    def call(self, method: str, path: str, token: str | None = None, body: dict | None = None):
        """Trả về (status, json hoặc text). Không ném lỗi với mã HTTP 4xx/5xx."""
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


# --------------------------------------------------------------------------- Kết quả


class Report:
    def __init__(self) -> None:
        self.failures: list[str] = []
        self.passed = 0

    def check(self, ok: bool, name: str, detail: str = "") -> bool:
        if ok:
            self.passed += 1
            print(f"  [ĐẠT]  {name}")
        else:
            self.failures.append(name)
            print(f"  [LỖI]  {name}")
            if detail:
                print(f"         {detail}")
        return ok


class Abort(Exception):
    """Không thể chạy tiếp (ví dụ đăng ký thất bại ở bước chuẩn bị)."""


def require(ok: bool, message: str) -> None:
    if not ok:
        raise Abort(message)


def section(title: str) -> None:
    print(f"\n=== {title} ===")


# --------------------------------------------------------------------------- Các bước


def bank_slugs() -> list[str]:
    """Slug đề trong problem-bank chính là tên thư mục (server bắt buộc như vậy)."""
    if not PROBLEM_BANK_DIR.is_dir():
        return []
    return sorted(p.name for p in PROBLEM_BANK_DIR.iterdir() if (p / "problem.toml").is_file())


def problem_ids(api: Api, slugs: list[str]) -> dict[str, int | None]:
    ids: dict[str, int | None] = {}
    for slug in slugs:
        status, body = api.call("GET", f"/api/v1/problems/{slug}")
        ids[slug] = body.get("id") if status == 200 and isinstance(body, dict) else None
    return ids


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
        print("  Hãy khởi động lại server ngay bây giờ (ví dụ: nút Restart trên Render,")
        print("  hoặc tắt tiến trình cargo run rồi chạy lại).")
        input("  Nhấn Enter khi server đã được khởi động lại... ")

    # Chờ server thật sự tắt rồi mới chờ nó lên lại, để không kiểm tra nhầm tiến trình cũ.
    time.sleep(3)
    print(f"  Chờ /health trả 200 (tối đa {timeout_s} giây)...")
    require(api.wait_until_up(timeout_s), "Server không lên lại sau khi khởi động lại.")
    print("  Server đã lên lại.")


def run(args: argparse.Namespace) -> Report:
    api = Api(args.base_url)
    report = Report()
    suffix = int(time.time() * 1000)
    username = f"sv_luu_{suffix}"
    slugs = bank_slugs()

    # ------------------------------------------------------------- Chuẩn bị
    section(f"0. Kết nối {api.base_url}")
    require(
        api.is_up(),
        f"Không gọi được {api.base_url}/health. Server đã chạy chưa? "
        "(docker compose -f deploy/docker-compose.yml up -d)",
    )
    print("  Server đang chạy.")
    print(f"  Tìm thấy {len(slugs)} đề trong problem-bank/.")

    # ------------------------------------------------------------- Ghi dữ liệu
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

    status, sub = api.call(
        "POST",
        "/api/v1/submissions",
        token=token,
        body={"problem_id": sample_id, "dialect": "sqlite", "source_code": SUBMISSION_SQL},
    )
    require(status == 200, f"Nộp bài thất bại ({status}): {sub}")
    submission_id = sub["submission_id"]
    print(f"  Đã nộp bài #{submission_id} cho đề {SAMPLE_PROBLEM}.")

    # ------------------------------------------------------------- Khởi động lại
    section("2. Khởi động lại server")
    restart_server(api, args.restart, Path(args.compose_file), args.service, args.timeout)

    # ------------------------------------------------------------- Kiểm tra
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
    args = parser.parse_args()

    try:
        report = run(args)
    except Abort as e:
        print(f"\n[DỪNG] {e}")
        return 2

    section("Kết quả")
    total = report.passed + len(report.failures)
    print(f"  {report.passed}/{total} kiểm tra đạt.")
    if report.failures:
        print("  Không đạt:")
        for name in report.failures:
            print(f"    - {name}")
        return 1
    print("  Dữ liệu được lưu đúng qua lần khởi động lại.")
    return 0


if __name__ == "__main__":
    sys.exit(main())

"""
Chỉ chạy trên máy (docker compose), không chạy lên server thật: script tạo N tài khoản và vài
trăm bài nộp. Bài nộp dùng SQLite nên không tốn Azure.

Cách chạy:
    python scripts/test_contest.py # 100 thí sinh, khoảng 20 phút
    python scripts/test_contest.py --students 20  # chạy nhanh để thử

Mã thoát: 0 = mọi kiểm tra đạt, 1 = có kiểm tra không đạt, 2 = dừng giữa chừng.
"""

from __future__ import annotations

import argparse
import json
import os
import random
import sys
import threading
import time
import urllib.error
import urllib.request
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from datetime import datetime, timedelta, timezone
from pathlib import Path

if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")

REPO_ROOT = Path(__file__).resolve().parent.parent
DEPLOY_ENV_FILE = REPO_ROOT / "deploy" / ".env"

STUDENT_PASSWORD = "MatKhauThiSinh-123"
PENALTY_MINUTES = 20
START_OFFSET_MIN = 60  # giờ bắt đầu lùi về trước lúc tạo kỳ thi
PENDING_VERDICTS = {"Pending", "Judging"}
# Lỗi cú pháp và lỗi của bộ chấm không tính là một lần nộp (không phạt).
NOT_COUNTED_VERDICTS = {"SyntaxError", "SystemError"}

# Server giới hạn 60 bài nộp/phút cho mỗi dải IP, mỗi người 1 bài/5 giây và 1 bài đang chấm,
# 20 lần đăng ký hoặc đăng nhập/phút. Script tự giãn nhịp dưới các mức này.
SUBMIT_RATE_PER_SEC = 0.9

# Nhãn trong kỳ thi -> (slug đề, câu đúng, câu sai). Ba đề này chấm được bằng SQLite.
PROBLEMS = {
    "A": (
        "engineering-staff-roster",
        "SELECT id, name, Department FROM Employees WHERE Department = 'Engineering' ORDER BY id ASC;",
        "SELECT id, name, Department FROM Employees;",
    ),
    "B": (
        "student-highest-gpa-by-class",
        "SELECT h.MALOP, h.MAHV, h.HOTEN, h.GPA FROM HOCVIEN h "
        "WHERE h.GPA = (SELECT MAX(h2.GPA) FROM HOCVIEN h2 WHERE h2.MALOP = h.MALOP) ORDER BY h.MALOP ASC;",
        "SELECT MALOP, MAHV, HOTEN, GPA FROM HOCVIEN;",
    ),
    "C": (
        "high-gpa-students",
        "SELECT h.MAHV, h.HOTEN, l.TENLOP, h.GPA FROM HOCVIEN h JOIN LOP l ON h.MALOP = l.MALOP "
        "WHERE h.GPA >= 8.0 ORDER BY h.GPA DESC, h.MAHV ASC;",
        "SELECT h.MAHV, h.HOTEN, l.TENLOP, h.GPA FROM HOCVIEN h JOIN LOP l ON h.MALOP = l.MALOP;",
    ),
}
IOI_POINTS = {"A": 100, "B": 200, "C": 300}

# Kịch bản cho một đề: danh sách (đúng/sai, giai đoạn). "pre" = trước đóng băng, "post" = sau.
PATTERNS: list[tuple[int, list[tuple[str, str]]]] = [
    (30, []),                                          # không làm đề này
    (22, [("ok", "pre")]),                             # đúng ngay, trước đóng băng
    (14, [("wrong", "pre"), ("ok", "pre")]),           # sai một lần rồi đúng
    (10, [("wrong", "pre")]),                          # sai, bỏ
    (8, [("ok", "post")]),                             # đúng sau đóng băng -> phải bị ẩn
    (8, [("wrong", "pre"), ("ok", "post")]),           # sai trước, đúng sau -> phải bị ẩn
    (4, [("wrong", "post")]),                          # sai sau đóng băng -> phải bị ẩn
    (2, [("ok", "pre"), ("wrong", "post")]),           # đã đúng rồi nộp thêm -> không đổi, không ẩn
    (2, [("wrong", "pre"), ("wrong", "pre"), ("ok", "pre")]),
]

# 5 thí sinh đầu có kịch bản cố định để chắc chắn mọi trường hợp đều xuất hiện.
FIXED_PLANS: list[dict[str, list[tuple[str, str]]]] = [
    {"A": [("ok", "pre")], "B": [("wrong", "pre"), ("ok", "pre")], "C": [("wrong", "post")]},
    {"A": [("wrong", "pre"), ("ok", "post")], "B": [("ok", "pre")]},
    {"A": [("ok", "pre"), ("wrong", "post")], "C": [("ok", "post")]},
    {"C": [("wrong", "pre"), ("wrong", "pre"), ("ok", "pre")]},
    {},  # không nộp gì: không được có dòng trên bảng xếp hạng
]


# HTTP


class Api:
    def __init__(self, base_url: str) -> None:
        self.base_url = base_url.rstrip("/")

    def call(self, method: str, path: str, token: str | None = None, body: dict | None = None):
        data = json.dumps(body).encode() if body is not None else None
        req = urllib.request.Request(self.base_url + path, data=data, method=method)
        req.add_header("User-Agent", "SQLJudge-ContestTest/1.0")
        if data is not None:
            req.add_header("Content-Type", "application/json")
        if token:
            req.add_header("Authorization", f"Bearer {token}")
        try:
            with urllib.request.urlopen(req, timeout=60) as res:
                status, raw = res.status, res.read()
        except urllib.error.HTTPError as e:
            status, raw = e.code, e.read()
        except (urllib.error.URLError, ConnectionError, TimeoutError, OSError) as e:
            return 0, str(e)
        text = raw.decode("utf-8", errors="replace")
        try:
            return status, json.loads(text)
        except json.JSONDecodeError:
            return status, text

    def call_429(self, method: str, path: str, token: str | None = None, body: dict | None = None,
                 tries: int = 40):
        """Gọi API; gặp 429 thì chờ theo retry_after_secs rồi thử lại."""
        status, res = 0, None
        for _ in range(tries):
            status, res = self.call(method, path, token, body)
            if status != 429:
                return status, res
            wait = res.get("retry_after_secs", 3) if isinstance(res, dict) else 3
            time.sleep(min(max(int(wait), 1), 30) + 0.2)
        return status, res


class Pacer:
    """Giãn tgian nộp bài chung cho mọi luồng, dưới giới hạn 60 bài/phút của server."""

    def __init__(self, rate_per_sec: float) -> None:
        self.interval = 1.0 / rate_per_sec
        self.next_at = time.monotonic()
        self.lock = threading.Lock()

    def wait(self) -> None:
        with self.lock:
            now = time.monotonic()
            at = max(self.next_at, now)
            self.next_at = at + self.interval
        delay = at - time.monotonic()
        if delay > 0:
            time.sleep(delay)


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
                for line in detail.splitlines()[:12]:
                    print(f"{line}")
        return ok


class Abort(Exception):
    pass


def require(ok: bool, message: str) -> None:
    if not ok:
        raise Abort(message)


def section(title: str) -> None:
    print(f"\n=== {title} ===", flush=True)


def parse_time(value: str) -> datetime:
    s = value.strip().replace("Z", "+00:00")
    if "." in s: 
        head, rest = s.split(".", 1)
        digits = "".join(ch for ch in rest if ch.isdigit())
        tz = rest[len(digits):]
        s = f"{head}.{digits[:6].ljust(6, '0')}{tz}"
    dt = datetime.fromisoformat(s)
    return dt if dt.tzinfo else dt.replace(tzinfo=timezone.utc)


def read_env_value(path: Path, key: str) -> str | None:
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


# Dữ liệu


@dataclass
class Student:
    username: str
    user_id: int = 0
    token: str = ""


@dataclass
class Sub:
    """Một bài nộp theo kịch bản và kết quả thật."""
    contest: str          # "icpc" | "ioi"
    username: str
    label: str
    kind: str             # "ok" | "wrong"
    phase: str            # "pre" | "post"
    submission_id: int | None = None
    created_at: datetime | None = None
    verdict: str | None = None
    passed: int = 0
    total: int = 0
    skipped: str | None = None


@dataclass
class Contest:
    rule: str
    slug: str
    id: int = 0
    start: datetime | None = None
    freeze: datetime | None = None
    end: datetime | None = None
    subs: list[Sub] = field(default_factory=list)


def make_plan(n_students: int, seed: int) -> list[dict[str, dict[str, list[tuple[str, str]]]]]:
    """Kịch bản cho từng thí sinh: {"icpc": {nhãn: [(kind, phase)]}, "ioi": {...}}."""
    rng = random.Random(seed)
    weights = [w for w, _ in PATTERNS]
    plans = []
    for i in range(n_students):
        per_contest = {}
        for rule in ("icpc", "ioi"):
            if i < len(FIXED_PLANS):
                fixed = FIXED_PLANS[i] if rule == "icpc" else FIXED_PLANS[(i + 2) % len(FIXED_PLANS)]
                per_contest[rule] = {k: list(v) for k, v in fixed.items()}
            else:
                per_contest[rule] = {}
                for label in PROBLEMS:
                    pattern = rng.choices(PATTERNS, weights=weights)[0][1]
                    if pattern:
                        per_contest[rule][label] = list(pattern)
        plans.append(per_contest)
    return plans


# Tính kết quả đúng


@dataclass
class Cell:
    status: str = "unattempted"   # accepted | rejected
    attempts: int = 0
    penalty_min: int = 0
    penalty_alt: set[int] = field(default_factory=set)  # giá trị chấp nhận được khi sát mốc phút
    frozen: bool = False          # nộp sau giờ đóng băng
    score: int = 0                # IOI: điểm cao nhất
    pre_freeze_score: int = 0     # IOI: điểm cao nhất trước giờ đóng băng


def ioi_score(s: Sub, points: int) -> int:
    """IOI: Accepted = đủ điểm, còn lại = điểm × số bộ test đúng / tổng số bộ test (làm tròn xuống)."""
    if s.verdict == "Accepted":
        return points
    if s.total <= 0 or s.passed <= 0:
        return 0
    return points * min(s.passed, s.total) // s.total


def expected_cells(contest: Contest) -> dict[str, dict[str, Cell]]:
    """{username: {label: Cell}} theo luật chuẩn, từ giờ nộp thật."""
    cells: dict[str, dict[str, Cell]] = defaultdict(dict)
    judged = [s for s in contest.subs if s.submission_id is not None and s.verdict and s.created_at
              and s.verdict not in NOT_COUNTED_VERDICTS]
    judged.sort(key=lambda s: (s.created_at, s.submission_id))
    for s in judged:
        cell = cells[s.username].setdefault(s.label, Cell())
        if cell.status == "accepted":
            continue  # nộp sau khi đã đúng (hoặc đã đủ điểm IOI): không tính
        cell.attempts += 1
        if s.created_at >= contest.freeze:
            if not cell.frozen:
                cell.pre_freeze_score = cell.score
            cell.frozen = True
        if contest.rule == "ioi":
            points = IOI_POINTS[s.label]
            cell.score = max(cell.score, ioi_score(s, points))
            cell.status = "accepted" if cell.score >= points else "rejected"
        elif s.verdict == "Accepted":
            cell.status = "accepted"
            elapsed = (s.created_at - contest.start).total_seconds()
            wrong = (cell.attempts - 1) * PENALTY_MINUTES
            cell.penalty_min = int(elapsed // 60) + wrong
            # Giờ server dùng để tính phạt có thể lệch vài phần trăm giây so với created_at.
            cell.penalty_alt = {int((elapsed + d) // 60) + wrong for d in (-1.0, 0.0, 1.0)}
        else:
            cell.status = "rejected"
    return cells


def expected_totals(rule: str, row: dict[str, Cell], frozen_view: bool) -> tuple[int, int]:
    """ICPC: (số đề đúng, tổng phạt giây). IOI: (tổng điểm, 0).

    Lúc đóng băng, sinh viên chỉ thấy phần trước đóng băng: ICPC bỏ ô bị ẩn,
    IOI giữ điểm cao nhất đã đạt trước giờ đóng băng.
    """
    score, penalty = 0, 0
    for cell in row.values():
        hidden = frozen_view and cell.frozen
        if rule == "ioi":
            score += cell.pre_freeze_score if hidden else cell.score
        elif not hidden and cell.status == "accepted":
            score += 1
            penalty += cell.penalty_min * 60
    return score, penalty


# So sánh


def compare_view(report: Report, contest: Contest, view_name: str, resp: object,
                 frozen_view: bool, expect_is_frozen: bool, viewer: str | None = None) -> None:
    """So một lần lấy bảng xếp hạng với kết quả tự tính.

    Lúc đóng băng, sinh viên `viewer` vẫn thấy đủ kết quả của chính mình.
    """
    def masked(user: str) -> bool:
        return frozen_view and user != viewer

    tag = f"{contest.rule.upper()} – {view_name}"
    if not report.check(isinstance(resp, dict) and isinstance(resp.get("standings"), list),
                        f"{tag}: lấy được bảng xếp hạng", f"{resp}"):
        return
    rows = resp["standings"]
    report.check(resp.get("is_frozen") == expect_is_frozen,
                 f"{tag}: is_frozen = {expect_is_frozen}", f"is_frozen = {resp.get('is_frozen')}")

    exp = expected_cells(contest)
    by_user = {r.get("username"): r for r in rows}
    exp_users = {u for u, cells in exp.items() if cells}
    report.check(set(by_user) == exp_users,
                 f"{tag}: đúng danh sách thí sinh có bài nộp ({len(exp_users)} người)",
                 f"Thiếu: {sorted(exp_users - set(by_user))[:10]}\nThừa: {sorted(set(by_user) - exp_users)[:10]}")

    # Từng ô
    cell_errors, hidden_errors = [], []
    for user in sorted(exp_users & set(by_user)):
        got_cells = by_user[user].get("problem_breakdown") or {}
        for label, e in exp[user].items():
            g = got_cells.get(label)
            if g is None:
                cell_errors.append(f"{user} {label}: thiếu ô")
                continue
            if masked(user) and e.frozen:
                if g.get("status") != "frozen":
                    hidden_errors.append(f"{user} {label}: phải là frozen, server trả {g.get('status')}")
                continue
            if g.get("status") != e.status or g.get("attempts") != e.attempts:
                cell_errors.append(f"{user} {label}: mong đợi {e.status}/{e.attempts} lần, "
                                   f"server {g.get('status')}/{g.get('attempts')} lần")
            elif contest.rule == "ioi" and g.get("score") != e.score:
                cell_errors.append(f"{user} {label}: điểm mong đợi {e.score}, server {g.get('score')}")
            elif contest.rule == "icpc" and e.status == "accepted" and g.get("penalty_minutes") not in e.penalty_alt:
                cell_errors.append(f"{user} {label}: phạt mong đợi {e.penalty_min} phút, "
                                   f"server {g.get('penalty_minutes')}")
        extra = set(got_cells) - set(exp[user])
        if extra:
            cell_errors.append(f"{user}: thừa ô {sorted(extra)}")
    report.check(not cell_errors, f"{tag}: kết quả từng đề của từng thí sinh đúng",
                 "\n".join(cell_errors[:12]))
    if frozen_view:
        report.check(not hidden_errors, f"{tag}: đóng băng ẩn đúng các đề có bài nộp sau giờ đóng băng",
                     "\n".join(hidden_errors[:12]))
    else:
        leaked = [f"{u} {l}" for u in by_user for l, g in (by_user[u].get("problem_breakdown") or {}).items()
                  if g.get("status") == "frozen"]
        report.check(not leaked, f"{tag}: không còn ô nào bị ẩn", ", ".join(leaked[:12]))

    # Tổng điểm, tổng phạt
    total_errors = []
    for user in sorted(exp_users & set(by_user)):
        score, penalty = expected_totals(contest.rule, exp[user], masked(user))
        g = by_user[user]
        g_penalty = g.get("total_penalty_sec")
        if contest.rule == "icpc":
            # Cho phép lệch theo mốc phút đã chấp nhận ở từng ô.
            got_cells = g.get("problem_breakdown") or {}
            penalty_ok = g_penalty == sum(
                (got_cells.get(l) or {}).get("penalty_minutes", 0) * 60
                for l, c in exp[user].items()
                if c.status == "accepted" and not (masked(user) and c.frozen)
            )
        else:
            penalty_ok = g_penalty == penalty
        if g.get("total_score") != score or not penalty_ok:
            total_errors.append(f"{user}: mong đợi điểm {score}, phạt {penalty}s; "
                                f"server điểm {g.get('total_score')}, phạt {g_penalty}s")
    what = "tổng điểm và tổng phạt" if contest.rule == "icpc" else "tổng điểm (= tổng điểm các đề đúng), phạt = 0"
    report.check(not total_errors, f"{tag}: {what} đúng", "\n".join(total_errors[:12]))

    # Thứ tự và hạng
    # Đồng hạng kiểu "1, 1, 1, 4": hạng bằng vị trí, hoặc bằng hạng người đứng trên khi bằng điểm và phạt.
    ranks_ok = not rows or rows[0].get("rank") == 1
    for i, (a, b) in enumerate(zip(rows, rows[1:]), start=2):
        tied = (b.get("rank") == a.get("rank") and b["total_score"] == a["total_score"]
                and b["total_penalty_sec"] == a["total_penalty_sec"])
        ranks_ok = ranks_ok and (b.get("rank") == i or tied)
    order_errors = []
    for a, b in zip(rows, rows[1:]):
        ka = (-a["total_score"], a["total_penalty_sec"] if contest.rule == "icpc" else 0)
        kb = (-b["total_score"], b["total_penalty_sec"] if contest.rule == "icpc" else 0)
        if ka > kb:
            order_errors.append(f"{a['username']} (hạng {a['rank']}) đứng trên {b['username']} (hạng {b['rank']})")
    report.check(ranks_ok and not order_errors, f"{tag}: thứ hạng sắp đúng thứ tự",
                 ("Số hạng không đúng. " if not ranks_ok else "") + "\n".join(order_errors[:12]))

    # Thứ hạng so với kết quả tự tính (bỏ qua thứ tự giữa những người bằng điểm)
    def key(user: str) -> tuple:
        s, p = expected_totals(contest.rule, exp[user], masked(user))
        return (-s, p if contest.rule == "icpc" else 0)
    server_order = [r["username"] for r in rows if r["username"] in exp_users]
    expected_keys = sorted(key(u) for u in exp_users)
    got_keys = [key(u) for u in server_order]
    mismatch = [f"hạng {i + 1}: {server_order[i]} có (điểm, phạt) = {(-g[0], g[1])}, "
                f"mong đợi {(-w[0], w[1])}"
                for i, (g, w) in enumerate(zip(got_keys, expected_keys)) if g != w]
    report.check(got_keys == expected_keys,
                 f"{tag}: thứ hạng khớp kết quả tự tính (người bằng điểm xếp thứ tự nào cũng được)",
                 "\n".join(mismatch[:12]))


def print_top(contest: Contest, resp: object, n: int = 8) -> None:
    if not isinstance(resp, dict):
        return
    for r in resp.get("standings", [])[:n]:
        cells = r.get("problem_breakdown") or {}
        detail = " ".join(f"{l}:{(cells[l].get('status') or '')[:3]}" for l in sorted(cells))
        print(f"    #{r['rank']:<3} {r['username']:<16} điểm {r['total_score']:<4} "
              f"phạt {r['total_penalty_sec'] // 60:>4} phút  {detail}")


# Các bước


def submit_one(api: Api, pacer: Pacer, contest: Contest, student: Student, sub: Sub,
               problem_ids: dict[str, int], deadline: datetime) -> None:
    if datetime.now(timezone.utc) >= deadline:
        sub.skipped = "hết thời gian của giai đoạn"
        return
    slug, ok_sql, wrong_sql = PROBLEMS[sub.label]
    body = {
        "problem_id": problem_ids[sub.label],
        "contest_id": contest.id,
        "dialect": "sqlite",
        "source_code": ok_sql if sub.kind == "ok" else wrong_sql,
    }
    status, res = 0, None
    for _ in range(40):
        pacer.wait()
        status, res = api.call("POST", "/api/v1/submissions", student.token, body)
        if status != 429:
            break
        wait = res.get("retry_after_secs", 2) if isinstance(res, dict) else 2
        time.sleep(min(max(int(wait), 1), 30))
    if status not in (200, 201, 202) or not isinstance(res, dict):
        sub.skipped = f"nộp thất bại HTTP {status}: {res}"
        return
    sub.submission_id = int(res["submission_id"])
    end_wait = time.time() + 120
    while time.time() < end_wait:
        status, data = api.call("GET", f"/api/v1/submissions/{sub.submission_id}", student.token)
        if status == 200 and isinstance(data, dict):
            if data.get("created_at"):
                sub.created_at = parse_time(data["created_at"])
            if data.get("verdict") not in PENDING_VERDICTS:
                sub.verdict = data.get("verdict")
                sub.passed = int(data.get("passed_test_count") or 0)
                sub.total = int(data.get("total_test_count") or 0)
                return
        time.sleep(0.5)
    sub.skipped = "chấm quá 120 giây"


def run_phase(api: Api, pacer: Pacer, contests: dict[str, Contest], students: dict[str, Student],
              problem_ids: dict[str, int], phase: str, deadline: datetime, workers: int) -> None:
    """Nộp mọi bài của một giai đoạn. Mỗi thí sinh nộp lần lượt, chờ chấm xong mới nộp tiếp."""
    queues: dict[str, list[tuple[Contest, Sub]]] = defaultdict(list)
    for c in contests.values():
        for s in c.subs:
            if s.phase == phase:
                queues[s.username].append((c, s))

    done = [0]
    total = sum(len(q) for q in queues.values())
    lock = threading.Lock()

    def worker(username: str) -> None:
        for c, s in queues[username]:
            submit_one(api, pacer, c, students[username], s, problem_ids, deadline)
            with lock:
                done[0] += 1
                if done[0] % 25 == 0 or done[0] == total:
                    print(f"  {done[0]}/{total} bài", flush=True)

    with ThreadPoolExecutor(max_workers=workers) as pool:
        list(pool.map(worker, list(queues)))


def sleep_until(t: datetime, label: str) -> None:
    secs = (t - datetime.now(timezone.utc)).total_seconds()
    if secs > 0:
        print(f"  Chờ {secs:.0f} giây tới {label} ({t.astimezone().strftime('%H:%M:%S')})...", flush=True)
        time.sleep(secs)


def check_gate_and_password(api: Api, report: Report, admin_token: str, contest: Contest,
                            students: list[Student], problem_ids: dict[str, int], prefix: str,
                            end: datetime) -> None:
    """Các trường hợp server phải từ chối, và kỳ thi có mật khẩu."""
    st = students[-1]

    # Một đề có thật nhưng không thuộc kỳ thi.
    status, listing = api.call("GET", "/api/v1/problems", admin_token)
    items = listing if isinstance(listing, list) else (listing or {}).get("items", []) if isinstance(listing, dict) else []
    outside = next((int(p["id"]) for p in items if isinstance(p, dict) and int(p.get("id", 0)) not in problem_ids.values()), None)
    if outside is None:
        print("  Bỏ qua kiểm tra đề ngoài kỳ thi: không tìm được đề nào khác.")
    else:
        status, res = api.call_429("POST", "/api/v1/submissions", st.token, {
            "problem_id": outside, "contest_id": contest.id, "dialect": "sqlite", "source_code": "SELECT 1;",
        })
        report.check(status == 400 and isinstance(res, dict) and res.get("error_code") == "PROBLEM_NOT_IN_CONTEST",
                     "Nộp đề không thuộc kỳ thi bị từ chối (PROBLEM_NOT_IN_CONTEST)", f"HTTP {status}: {res}")

    status, res = api.call_429("POST", "/api/v1/submissions", st.token, {
        "problem_id": problem_ids["A"], "contest_id": contest.id, "dialect": "mssql",
        "source_code": PROBLEMS["A"][1],
    })
    report.check(status == 400 and isinstance(res, dict) and res.get("error_code") == "DIALECT_NOT_ALLOWED_IN_CONTEST",
                 "Nộp bằng loại SQL kỳ thi không cho phép bị từ chối (DIALECT_NOT_ALLOWED_IN_CONTEST)",
                 f"HTTP {status}: {res}")

    status, res = api.call_429("POST", "/api/v1/submissions", st.token, {
        "problem_id": problem_ids["A"], "contest_id": 2_000_000_000, "dialect": "sqlite",
        "source_code": PROBLEMS["A"][1],
    })
    report.check(status == 404 and isinstance(res, dict) and res.get("error_code") == "CONTEST_NOT_FOUND",
                 "Nộp vào kỳ thi không tồn tại bị từ chối (CONTEST_NOT_FOUND)", f"HTTP {status}: {res}")

    # Kỳ thi có mật khẩu.
    pw_slug, pw = f"{prefix}-matkhau", "MatKhauPhongThi-2026"
    now = datetime.now(timezone.utc).replace(microsecond=0)
    status, created = api.call_429("POST", "/api/v1/contests", admin_token, {
        "title": f"Kiểm thử mật khẩu {prefix}", "slug": pw_slug, "rule_type": "icpc",
        "allowed_dialects": ["sqlite"], "start_time": (now - timedelta(minutes=5)).isoformat(),
        "end_time": end.isoformat(), "penalty_minutes": PENALTY_MINUTES,
        "problem_ids": [problem_ids["A"]], "access_password": pw,
    })
    if not report.check(status in (200, 201), "Tạo kỳ thi có mật khẩu", f"HTTP {status}: {created}"):
        return
    status, detail = api.call("GET", f"/api/v1/contests/{pw_slug}", st.token)
    report.check(status == 200 and isinstance(detail, dict) and detail.get("requires_password") is True
                 and detail.get("privacy_mode") == "password",
                 "Kỳ thi có mật khẩu báo requires_password = true, privacy_mode = password",
                 f"HTTP {status}: {detail}")
    status, res = api.call_429("POST", f"/api/v1/contests/{pw_slug}/join", st.token, {})
    report.check(status == 403 and isinstance(res, dict) and res.get("error_code") == "INVALID_CONTEST_PASSWORD",
                 "Tham gia không có mật khẩu bị từ chối", f"HTTP {status}: {res}")
    status, res = api.call_429("POST", f"/api/v1/contests/{pw_slug}/join", st.token, {"access_password": "sai"})
    report.check(status == 403, "Tham gia sai mật khẩu bị từ chối", f"HTTP {status}: {res}")
    status, res = api.call_429("POST", f"/api/v1/contests/{pw_slug}/join", st.token, {"access_password": pw})
    report.check(status == 200, "Tham gia đúng mật khẩu thành công", f"HTTP {status}: {res}")


def run(args: argparse.Namespace) -> Report:
    api = Api(args.base_url)
    report = Report()
    run_id = datetime.now().strftime("%m%d%H%M")
    prefix = args.prefix or f"kt{run_id}"

    section(f"0. Chuẩn bị ({api.base_url})")
    status, _ = api.call("GET", "/health")
    require(status == 200, f"Không gọi được {api.base_url}/health. Server đã chạy chưa?")
    if not args.base_url.startswith(("http://127.0.0.1", "http://localhost")) and not args.allow_remote:
        raise Abort("Script tạo nhiều tài khoản và bài nộp, chỉ nên chạy trên máy. "
                    "Thêm --allow-remote nếu thật sự muốn chạy lên server khác.")

    admin_pw = args.admin_password or os.environ.get("SQLJUDGE_ADMIN_PASSWORD") \
        or read_env_value(DEPLOY_ENV_FILE, "INITIAL_ADMIN_PASSWORD")
    require(bool(admin_pw), "Không có mật khẩu admin (--admin-password hoặc INITIAL_ADMIN_PASSWORD trong deploy/.env).")
    status, admin = api.call_429("POST", "/api/v1/auth/login", body={"username": "admin", "password": admin_pw})
    require(status == 200, f"Đăng nhập admin thất bại (HTTP {status}).")
    admin_token = admin["token"]

    problem_ids: dict[str, int] = {}
    for label, (slug, _, _) in PROBLEMS.items():
        status, p = api.call("GET", f"/api/v1/problems/{slug}")
        require(status == 200 and isinstance(p, dict), f"Không thấy đề {slug} (HTTP {status}).")
        require("sqlite" in (p.get("supported_dialects") or ["sqlite"]), f"Đề {slug} không chấm được bằng SQLite.")
        problem_ids[label] = int(p["id"])
    print(f"  Đề: " + ", ".join(f"{l} = {PROBLEMS[l][0]} (id {i})" for l, i in problem_ids.items()))

    # Thí sinh
    section(f"1. Đăng ký {args.students} thí sinh (giới hạn khoảng 20 lần/phút, có thể mất vài phút)")
    students: dict[str, Student] = {}
    t0 = time.time()
    for i in range(1, args.students + 1):
        username = f"{prefix}_{i:03d}"
        status, reg = api.call_429("POST", "/api/v1/auth/register", body={
            "username": username,
            "email": f"{username}@example.test",
            "password": STUDENT_PASSWORD,
            "full_name": f"Thí Sinh {i:03d}",
            "student_code": f"TS{run_id}{i:03d}",
        })
        if status != 200:
            status, reg = api.call_429("POST", "/api/v1/auth/login",
                                       body={"username": username, "password": STUDENT_PASSWORD})
        require(status == 200 and isinstance(reg, dict), f"Không tạo được {username} (HTTP {status}): {reg}")
        students[username] = Student(username, int(reg["user"]["id"]), reg["token"])
        if i % 20 == 0 or i == args.students:
            print(f"  {i}/{args.students} ({time.time() - t0:.0f} giây)", flush=True)

    # Kịch bản và kỳ thi
    plans = make_plan(args.students, args.seed)
    usernames = list(students)
    contests = {rule: Contest(rule, f"{prefix}-{rule}") for rule in ("icpc", "ioi")}
    for idx, username in enumerate(usernames):
        for rule, c in contests.items():
            for label, steps in plans[idx][rule].items():
                for kind, phase in steps:
                    c.subs.append(Sub(rule, username, label, kind, phase))
    n_pre = sum(1 for c in contests.values() for s in c.subs if s.phase == "pre")
    n_post = sum(1 for c in contests.values() for s in c.subs if s.phase == "post")
    pre_secs = n_pre / SUBMIT_RATE_PER_SEC + 40
    post_secs = n_post / SUBMIT_RATE_PER_SEC + 40
    check_secs = 60

    section("2. Tạo kỳ thi")
    now = datetime.now(timezone.utc).replace(microsecond=0)
    freeze = now + timedelta(seconds=pre_secs + 30)
    end = freeze + timedelta(seconds=post_secs + check_secs)
    for rule, c in contests.items():
        status, created = api.call_429("POST", "/api/v1/contests", admin_token, {
            "title": f"Kiểm thử {rule.upper()} {prefix}",
            "slug": c.slug,
            "description_md": "Tạo tự động bởi scripts/test_contest.py",
            "rule_type": rule,
            "allowed_dialects": ["sqlite"],
            "start_time": (now - timedelta(minutes=START_OFFSET_MIN)).isoformat(),
            "end_time": end.isoformat(),
            "freeze_time": freeze.isoformat(),
            "penalty_minutes": PENALTY_MINUTES,
            "problem_ids": [problem_ids[l] for l in sorted(PROBLEMS)],
            "problem_customizations": {
                str(problem_ids[l]): {"label": l, "points": IOI_POINTS[l] if rule == "ioi" else 100}
                for l in PROBLEMS
            },
        })
        require(status in (200, 201) and isinstance(created, dict), f"Tạo kỳ thi {rule} thất bại (HTTP {status}): {created}")
        c.id = int(created.get("contestId") or created.get("contest_id"))
        status, detail = api.call("GET", f"/api/v1/contests/{c.slug}", admin_token)
        require(status == 200, f"Không đọc lại được kỳ thi {c.slug}.")
        c.start = parse_time(detail["start_time"])
        c.freeze = parse_time(detail["freeze_time"])
        c.end = parse_time(detail["end_time"])
        print(f"  {c.slug} (id {c.id}): bắt đầu {c.start.astimezone():%H:%M:%S}, "
              f"đóng băng {c.freeze.astimezone():%H:%M:%S}, kết thúc {c.end.astimezone():%H:%M:%S}")
    print(f"  Kịch bản: {n_pre} bài trước đóng băng, {n_post} bài sau đóng băng.")

    section("3. Thí sinh tham gia kỳ thi")
    join_errors = []
    for st in students.values():
        for c in contests.values():
            status, res = api.call("POST", f"/api/v1/contests/{c.slug}/join", st.token, {})
            if status not in (200, 201, 409):
                join_errors.append(f"{st.username} {c.slug}: HTTP {status} {res}")
    require(not join_errors, "Tham gia kỳ thi thất bại:\n" + "\n".join(join_errors[:5]))
    print(f"  {len(students)} thí sinh đã tham gia cả hai kỳ thi.")

    section("3b. Cổng nộp bài và kỳ thi có mật khẩu")
    check_gate_and_password(api, report, admin_token, contests["icpc"], list(students.values()),
                            problem_ids, prefix, end)

    pacer = Pacer(SUBMIT_RATE_PER_SEC)

    # Trước đóng băng
    section("4. Nộp bài trước giờ đóng băng")
    run_phase(api, pacer, contests, students, problem_ids, "pre",
              freeze - timedelta(seconds=5), args.workers)

    # Sau đóng băng
    section("5. Nộp bài trong thời gian đóng băng")
    sleep_until(freeze + timedelta(seconds=3), "giờ đóng băng")
    run_phase(api, pacer, contests, students, problem_ids, "post",
              end - timedelta(seconds=check_secs), args.workers)

    all_subs = [s for c in contests.values() for s in c.subs]
    skipped = [s for s in all_subs if s.skipped]
    judged = [s for s in all_subs if s.verdict]
    wrong_verdicts = [s for s in judged if (s.verdict == "Accepted") != (s.kind == "ok")]
    print(f"  Đã chấm {len(judged)} bài, bỏ {len(skipped)} bài.")
    for s in skipped[:5]:
        print(f"    bỏ: {s.username} {s.contest} {s.label} {s.kind}/{s.phase}: {s.skipped}")
    near_freeze = [s for c in contests.values() for s in c.subs
                   if s.created_at and abs((s.created_at - c.freeze).total_seconds()) < 2]

    section("6. Kiểm tra trong lúc đóng băng")
    report.check(not wrong_verdicts, "Bài nộp được chấm đúng như kịch bản (câu đúng → Accepted, câu sai → không)",
                 "\n".join(f"{s.username} {s.contest} {s.label} {s.kind}: {s.verdict}" for s in wrong_verdicts[:10]))
    report.check(not near_freeze, "Không có bài nộp sát giờ đóng băng (tránh kết quả nhập nhằng)",
                 "\n".join(f"#{s.submission_id} {s.created_at}" for s in near_freeze[:5]))
    report.check(len(skipped) <= len(all_subs) * 0.05,
                 f"Nộp được ít nhất 95% số bài theo kịch bản ({len(all_subs) - len(skipped)}/{len(all_subs)})")
    viewer = next(iter(students.values()))
    require(datetime.now(timezone.utc) < min(c.end for c in contests.values()) - timedelta(seconds=5),
            "Hết giờ kỳ thi trước khi kịp kiểm tra lúc đóng băng. Chạy lại với ít thí sinh hơn.")
    frozen_results = {}
    for c in contests.values():
        t = time.time()
        status, as_student = api.call("GET", f"/api/v1/contests/{c.slug}/standings", viewer.token)
        took = time.time() - t
        status2, as_admin = api.call("GET", f"/api/v1/contests/{c.slug}/standings", admin_token)
        frozen_results[c.rule] = (as_student, as_admin)
        print(f"\n  {c.slug}: bảng xếp hạng {len(as_student.get('standings', [])) if isinstance(as_student, dict) else '?'} "
              f"dòng, trả về trong {took * 1000:.0f} ms")
        compare_view(report, c, "sinh viên xem lúc đóng băng", as_student, frozen_view=True, expect_is_frozen=True,
                     viewer=viewer.username)
        compare_view(report, c, "admin xem lúc đóng băng", as_admin, frozen_view=False, expect_is_frozen=True)
        print("  Top sinh viên thấy lúc đóng băng:")
        print_top(c, as_student)

    # Sau khi kết thúc
    section("7. Kiểm tra sau giờ kết thúc")
    sleep_until(max(c.end for c in contests.values()) + timedelta(seconds=3), "giờ kết thúc")
    late_student = list(students.values())[-1]
    status, res = api.call_429("POST", "/api/v1/submissions", late_student.token, {
        "problem_id": problem_ids["A"], "contest_id": contests["icpc"].id,
        "dialect": "sqlite", "source_code": PROBLEMS["A"][1],
    })
    report.check(status == 403 and isinstance(res, dict) and res.get("error_code") == "CONTEST_ENDED",
                 "Nộp bài sau giờ kết thúc bị từ chối (CONTEST_ENDED)", f"HTTP {status}: {res}")
    for c in contests.values():
        status, final = api.call("GET", f"/api/v1/contests/{c.slug}/standings", viewer.token)
        print(f"\n  {c.slug}:")
        compare_view(report, c, "bảng cuối (sinh viên xem)", final, frozen_view=False, expect_is_frozen=False)
        print("  Top bảng cuối:")
        print_top(c, final)

    section("Tóm tắt kịch bản")
    for c in contests.values():
        exp = expected_cells(c)
        frozen_cells = sum(1 for u in exp.values() for cell in u.values() if cell.frozen)
        print(f"  {c.slug}: {len([s for s in c.subs if s.verdict])} bài nộp, "
              f"{len([u for u in exp.values() if u])} thí sinh có bài, {frozen_cells} ô bị ẩn lúc đóng băng")
    print(f"  Xem trên giao diện: /contests/{contests['icpc'].slug}/standings và /contests/{contests['ioi'].slug}/standings")
    return report


def main() -> int:
    parser = argparse.ArgumentParser(description="Kiểm thử bảng xếp hạng kỳ thi ICPC và IOI có đóng băng.")
    parser.add_argument("--base-url", default="http://127.0.0.1:8080")
    parser.add_argument("--students", type=int, default=100, help="Số thí sinh (mặc định %(default)s)")
    parser.add_argument("--admin-password", default=None,
                        help="Mặc định lấy từ SQLJUDGE_ADMIN_PASSWORD hoặc INITIAL_ADMIN_PASSWORD trong deploy/.env")
    parser.add_argument("--prefix", default=None, help="Tiền tố tên thí sinh và kỳ thi (mặc định kt<tháng ngày giờ phút>)")
    parser.add_argument("--seed", type=int, default=32, help="Hạt giống sinh kịch bản (mặc định %(default)s)")
    parser.add_argument("--workers", type=int, default=12, help="Số luồng nộp bài song song")
    parser.add_argument("--allow-remote", action="store_true", help="Cho phép chạy lên server không phải localhost")
    args = parser.parse_args()
    require_ok = args.students >= len(FIXED_PLANS)
    if not require_ok:
        print(f"Cần ít nhất {len(FIXED_PLANS)} thí sinh.")
        return 2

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
    print("  Bảng xếp hạng ICPC và IOI đúng, đóng băng ẩn đúng.")
    return 0


if __name__ == "__main__":
    sys.exit(main())

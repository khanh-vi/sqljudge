"""Bảng xếp hạng kỳ thi (ICPC / IOI), có hỗ trợ đóng băng.

ICPC:
  - Xếp theo số bài đúng (giảm dần), rồi tổng penalty (tăng dần).
  - Penalty mỗi bài = số phút từ lúc bắt đầu đến lần AC đầu tiên
    + penalty_minutes × số lần sai trước đó.
  - Lỗi SQL (RE) giống lỗi biên dịch: không tính là một lần sai. IE không tính.
  - Nộp lại sau khi đã AC thì không ảnh hưởng.
IOI:
  - Mỗi đề lấy điểm cao nhất; xếp theo tổng điểm.

Khi bảng bị đóng băng, các bài nộp từ thời điểm đóng băng trở đi không được áp dụng mà
chỉ hiện là "đang chờ" (pending) với người không phải ban tổ chức.
"""

from dataclasses import dataclass, field

from judge import verdicts as V
from submissions.models import Submission

ICPC_PENALIZED = {V.WRONG_ANSWER, V.TIME_LIMIT, V.OUTPUT_LIMIT}


@dataclass
class Cell:
    # ICPC
    solved: bool = False
    wrong: int = 0           # số lần sai trước AC (bị phạt)
    time: int | None = None  # phút AC
    first: bool = False      # người đầu tiên giải được đề này
    # IOI
    score: float | None = None
    full: bool = False       # đạt điểm tối đa của đề
    # Chung
    attempts: int = 0
    pending: int = 0         # bài đang chấm hoặc bị ẩn do đóng băng

    @property
    def tried(self):
        return self.attempts > 0 or self.pending > 0


@dataclass
class Row:
    user: object
    cells: list[Cell]
    rank: int = 0
    solved: int = 0
    penalty: int = 0
    total: float = 0


@dataclass
class Scoreboard:
    format: str
    items: list
    rows: list[Row] = field(default_factory=list)
    frozen: bool = False


def build_scoreboard(contest, *, hide_frozen: bool) -> Scoreboard:
    items = contest.ordered_items()
    col = {it.problem_id: i for i, it in enumerate(items)}
    participants = contest.participants.select_related("user").order_by("registered_at")
    rows = {p.user_id: Row(p.user, [Cell() for _ in items]) for p in participants}

    frozen = hide_frozen and contest.is_frozen()
    freeze_at = contest.freeze_at if frozen else None
    icpc = contest.format == contest.Format.ICPC

    subs = (Submission.objects
            .filter(contest=contest, mode=Submission.Mode.SUBMIT,
                    user_id__in=rows.keys(), problem_id__in=col.keys(),
                    created_at__gte=contest.start_at, created_at__lte=contest.end_at)
            .exclude(verdict=V.INTERNAL_ERROR)
            .order_by("created_at", "id")
            .values("user_id", "problem_id", "verdict", "score", "created_at"))

    first_ac = {}  # problem_id -> (created_at, user_id)
    for s in subs:
        cell = rows[s["user_id"]].cells[col[s["problem_id"]]]
        hidden = freeze_at is not None and s["created_at"] >= freeze_at
        if hidden or s["verdict"] not in V.FINAL:
            if not (icpc and cell.solved):
                cell.pending += 1
            continue
        if icpc:
            _apply_icpc(cell, s, contest)
            if cell.solved and s["verdict"] == V.ACCEPTED and s["problem_id"] not in first_ac:
                first_ac[s["problem_id"]] = s["user_id"]
        else:
            cell.attempts += 1
            cell.score = max(cell.score or 0, s["score"])

    for problem_id, user_id in first_ac.items():
        rows[user_id].cells[col[problem_id]].first = True

    result = list(rows.values())
    for row in result:
        if icpc:
            solved = [c for c in row.cells if c.solved]
            row.solved = len(solved)
            row.penalty = sum(c.time + c.wrong * contest.penalty_minutes for c in solved)
        else:
            for c, it in zip(row.cells, items):
                c.full = c.score is not None and c.score >= it.problem.points
            row.total = round(sum(c.score or 0 for c in row.cells), 2)
            row.solved = sum(c.full for c in row.cells)

    key = (lambda r: (-r.solved, r.penalty)) if icpc else (lambda r: (-r.total,))
    result.sort(key=key)  # sort ổn định: hoà điểm thì giữ thứ tự đăng ký
    for i, row in enumerate(result):
        same_as_prev = i > 0 and key(row) == key(result[i - 1])
        row.rank = result[i - 1].rank if same_as_prev else i + 1

    return Scoreboard(contest.format, items, result, frozen)


def _apply_icpc(cell, s, contest):
    if cell.solved:
        return  # nộp lại sau khi AC không ảnh hưởng
    if s["verdict"] == V.ACCEPTED:
        cell.solved = True
        cell.attempts += 1
        cell.time = int((s["created_at"] - contest.start_at).total_seconds() // 60)
    elif s["verdict"] in ICPC_PENALIZED:
        cell.wrong += 1
        cell.attempts += 1

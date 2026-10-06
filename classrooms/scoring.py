"""Tính điểm bài tập: mỗi học sinh × mỗi đề lấy điểm cao nhất (sau khi trừ nộp muộn)."""

from dataclasses import dataclass, field

from judge import verdicts as V
from submissions.models import Submission


@dataclass
class Cell:
    score: float | None = None      # None = chưa nộp
    verdict: str | None = None      # verdict của bài nộp được tính điểm
    late: bool = False              # bài được tính điểm là bài nộp muộn
    attempts: int = 0
    submission_id: int | None = None


@dataclass
class Row:
    user: object
    cells: list[Cell] = field(default_factory=list)

    @property
    def total(self):
        return round(sum(c.score or 0 for c in self.cells), 2)

    @property
    def solved(self):
        return sum(c.verdict == V.ACCEPTED for c in self.cells)


def effective_score(sub, assignment):
    """Điểm thực nhận của một bài nộp; None nếu bài không được tính."""
    if sub.created_at > assignment.due_at:
        if not assignment.allow_late:
            return None
        return round(sub.score * (100 - assignment.late_penalty) / 100, 2)
    return sub.score


def assignment_scores(assignment, users):
    """Trả về (danh sách đề, danh sách Row theo thứ tự users)."""
    problems = assignment.ordered_problems()
    col = {p.id: i for i, p in enumerate(problems)}
    rows = {u.id: Row(u, [Cell() for _ in problems]) for u in users}

    subs = (Submission.objects
            .filter(assignment=assignment, mode=Submission.Mode.SUBMIT,
                    verdict__in=V.FINAL, user_id__in=rows.keys(), problem_id__in=col.keys())
            .order_by("created_at"))
    for sub in subs:
        cell = rows[sub.user_id].cells[col[sub.problem_id]]
        cell.attempts += 1
        score = effective_score(sub, assignment)
        if score is not None and (cell.score is None or score > cell.score):
            cell.score = score
            cell.verdict = sub.verdict
            cell.late = sub.created_at > assignment.due_at
            cell.submission_id = sub.pk
    return problems, [rows[u.id] for u in users]

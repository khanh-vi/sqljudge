import markdown
from django.shortcuts import get_object_or_404, render
from django.utils.safestring import mark_safe

import judge
from judge import verdicts as V
from submissions.models import Submission

from .models import Problem


def _solved_ids(user):
    if not user.is_authenticated:
        return set()
    return set(Submission.objects.filter(
        user=user, mode=Submission.Mode.SUBMIT, verdict=V.ACCEPTED
    ).values_list("problem_id", flat=True))


def problem_list(request):
    problems = Problem.objects.filter(is_public=True).prefetch_related("tags")
    return render(request, "problems/list.html", {
        "problems": problems,
        "solved": _solved_ids(request.user),
    })


def render_problem(request, problem, extra=None):
    """Trang làm bài. Dùng chung cho luyện tập tự do và bài tập trong lớp."""
    sample = problem.testcases.filter(is_sample=True).first()
    tables = []
    if sample:
        tables = judge.dump_tables(f"{problem.schema_sql}\n{sample.data_sql}")
    return render(request, "problems/detail.html", {
        "problem": problem,
        # Đề bài chỉ do giáo viên/admin soạn nên được phép render HTML.
        "statement_html": mark_safe(markdown.markdown(
            problem.statement, extensions=["fenced_code", "tables"])),
        "sample_tables": tables,
        "can_submit": request.user.is_authenticated,
        **(extra or {}),
    })


def problem_detail(request, code):
    problem = get_object_or_404(Problem, code=code, is_public=True)
    return render_problem(request, problem)

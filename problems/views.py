import math

import markdown
from django.contrib.auth import get_user_model
from django.db.models import Count, Q
from django.shortcuts import get_object_or_404, render
from django.utils import timezone
from django.utils.safestring import mark_safe

import judge
from judge import verdicts as V
from submissions.models import Submission

from .models import Problem, Tag


def _user_progress(user):
    """(id các đề đã AC, id các đề đã thử nhưng chưa AC)."""
    if not user.is_authenticated:
        return set(), set()
    subs = Submission.objects.filter(user=user, mode=Submission.Mode.SUBMIT)
    solved = set(subs.filter(verdict=V.ACCEPTED).values_list("problem_id", flat=True))
    tried = set(subs.values_list("problem_id", flat=True)) - solved
    return solved, tried


def home(request):
    from contests.models import Contest  # tránh import vòng khi khởi động app

    now = timezone.now()
    contests = (Contest.objects.filter(is_published=True, classroom__isnull=True, end_at__gte=now)
                .order_by("start_at")[:3])
    public = Problem.objects.filter(is_public=True)
    submits = Submission.objects.filter(mode=Submission.Mode.SUBMIT)
    solved, _ = _user_progress(request.user)
    return render(request, "home.html", {
        "contests": contests,
        "stats": {
            "problems": public.count(),
            "users": get_user_model().objects.count(),
            "submissions": submits.count(),
            "accepted": submits.filter(verdict=V.ACCEPTED).count(),
        },
        "my_solved": len(solved & set(public.values_list("id", flat=True))),
        "featured": public.order_by("?")[:3] if public.exists() else [],
    })


def problem_list(request):
    q = request.GET.get("q", "").strip()
    difficulty = request.GET.get("difficulty", "")
    tag = request.GET.get("tag", "")
    status = request.GET.get("status", "")

    base = Problem.objects.filter(is_public=True)
    problems = base.prefetch_related("tags").annotate(
        n_submit=Count("submissions", filter=Q(submissions__mode=Submission.Mode.SUBMIT)),
        n_ac=Count("submissions", filter=Q(submissions__mode=Submission.Mode.SUBMIT,
                                           submissions__verdict=V.ACCEPTED)),
    )
    if q:
        problems = problems.filter(Q(title__icontains=q) | Q(code__icontains=q))
    if difficulty in Problem.Difficulty.values:
        problems = problems.filter(difficulty=difficulty)
    if tag:
        problems = problems.filter(tags__name=tag)

    solved, tried = _user_progress(request.user)
    if status == "solved":
        problems = problems.filter(id__in=solved)
    elif status == "todo":
        problems = problems.exclude(id__in=solved)

    problems = list(problems.distinct())
    for p in problems:
        p.ac_rate = round(100 * p.n_ac / p.n_submit) if p.n_submit else None

    total = base.count()
    solved_public = len(solved & set(base.values_list("id", flat=True)))
    # order_by() trống: bỏ ordering mặc định, nếu không GROUP BY sẽ gom theo cả id.
    counts = dict(base.order_by().values_list("difficulty").annotate(n=Count("id")))
    solved_counts = dict(base.filter(id__in=solved).order_by()
                         .values_list("difficulty").annotate(n=Count("id")))
    by_difficulty = []
    # Vòng tiến độ đồng tâm: Dễ ở ngoài cùng, Khó ở trong cùng (giống DataLemur).
    for (value, label), radius in zip(Problem.Difficulty.choices, (56, 44, 32)):
        total_d, solved_d = counts.get(value, 0), solved_counts.get(value, 0)
        circumference = 2 * math.pi * radius
        by_difficulty.append({
            "value": value, "label": label, "total": total_d, "solved": solved_d,
            "r": radius, "circ": round(circumference, 2),
            "dash": round(circumference * solved_d / total_d, 2) if total_d else 0,
        })
    from contests.models import Contest  # tránh import vòng khi khởi động app

    live_contest = (Contest.objects.filter(is_published=True, classroom__isnull=True,
                                           end_at__gte=timezone.now())
                    .order_by("start_at").first())
    return render(request, "problems/list.html", {
        "live_contest": live_contest,
        "problems": problems,
        "solved": solved,
        "tried": tried,
        "tags": (Tag.objects.filter(problem__is_public=True)
                 .annotate(n=Count("problem", distinct=True)).order_by("-n", "name")),
        "difficulties": Problem.Difficulty.choices,
        "filters": {"q": q, "difficulty": difficulty, "tag": tag, "status": status},
        "is_filtered": bool(q or difficulty or tag or status),
        "progress": {
            "solved": solved_public, "total": total,
            "percent": round(100 * solved_public / total) if total else 0,
            "by_difficulty": by_difficulty,
        },
    })


def render_problem(request, problem, extra=None):
    """Trang làm bài. Dùng chung cho luyện tập tự do, bài tập trong lớp và kỳ thi."""
    sample = problem.testcases.filter(is_sample=True).first()
    tables = []
    if sample:
        tables = judge.dump_tables(f"{problem.schema_sql}\n{sample.data_sql}")
    return render(request, "problems/detail.html", {
        "problem": problem,
        # Đề bài chỉ do giáo viên/admin soạn nên được phép render HTML.
        "statement_html": mark_safe(markdown.markdown(
            problem.statement, extensions=["fenced_code", "tables"])),
        "schema": judge.describe_schema(problem.schema_sql),
        "sample_tables": tables,
        "can_submit": request.user.is_authenticated,
        **(extra or {}),
    })


def problem_detail(request, code):
    problem = get_object_or_404(Problem, code=code, is_public=True)
    return render_problem(request, problem)

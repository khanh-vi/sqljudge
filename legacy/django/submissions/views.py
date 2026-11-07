import math
from datetime import timedelta

from django.conf import settings
from django.contrib.auth.decorators import login_required
from django.core.paginator import Paginator
from django.db import transaction
from django.http import Http404, JsonResponse
from django.shortcuts import get_object_or_404, render
from django.urls import reverse
from django.utils import timezone
from django.views.decorators.http import require_POST

from classrooms.models import Assignment, Membership
from contests.models import Contest
from judge import verdicts as V
from problems.models import Problem

from .models import Submission
from .tasks import judge_submission


def _get_own_submission(request, pk):
    sub = get_object_or_404(
        Submission.objects.select_related("problem", "user", "assignment__classroom",
                                          "contest__classroom"), pk=pk)
    if not sub.can_view(request.user):
        raise Http404
    return sub


def _resolve_context(request, problem):
    """Bài nộp thuộc đâu: luyện tập, bài tập của lớp hay kỳ thi.

    Trả về (các field gắn vào Submission, lỗi hoặc None).
    """
    if request.POST.get("contest"):
        contest, error = _resolve_contest(request, problem)
        return {"contest": contest}, error
    if request.POST.get("assignment"):
        assignment, error = _resolve_assignment(request, problem)
        return {"assignment": assignment}, error
    return {}, (None if problem.is_public else "Không tìm thấy đề bài")


def _resolve_contest(request, problem):
    contest = Contest.objects.select_related("classroom").filter(
        pk=request.POST["contest"]).first()
    if contest is None or not contest.items.filter(problem=problem).exists():
        return None, "Không tìm thấy kỳ thi"
    if not contest.can_see_problems(request.user):
        if contest.has_started() and contest.can_view(request.user):
            return None, "Bạn chưa đăng ký kỳ thi này"
        return None, "Kỳ thi chưa bắt đầu"
    return contest, None


def _resolve_assignment(request, problem):
    assignment = Assignment.objects.select_related("classroom").filter(
        pk=request.POST["assignment"]).first()
    if assignment is None or not assignment.items.filter(problem=problem).exists():
        return None, "Không tìm thấy bài tập"
    role = assignment.classroom.role_of(request.user)
    if role is None:
        return None, "Bạn không thuộc lớp này"
    if role == Membership.Role.STUDENT:
        if not assignment.is_visible_to_students():
            return None, "Bài tập chưa mở"
        if not assignment.accepts_submissions():
            return None, "Đã hết hạn nộp bài"
    return assignment, None


def _seconds_until_allowed(user):
    """Số giây phải chờ trước lần gửi tiếp theo; 0 nếu chưa vượt giới hạn.

    Đếm trong bảng Submission nên mọi tiến trình web đều thấy cùng một con số.
    """
    now = timezone.now()
    window = timedelta(seconds=settings.SUBMIT_RATE_WINDOW)
    recent = list(Submission.objects.filter(user=user, created_at__gt=now - window)
                  .order_by("-created_at")
                  .values_list("created_at", flat=True)[:settings.SUBMIT_RATE_LIMIT])
    if len(recent) < settings.SUBMIT_RATE_LIMIT:
        return 0
    return max(1, math.ceil((recent[-1] + window - now).total_seconds()))


@login_required
@require_POST
def create(request, code):
    problem = get_object_or_404(Problem, code=code)
    context, error = _resolve_context(request, problem)
    if error:
        return JsonResponse({"error": error}, status=403)
    sql = request.POST.get("code", "")
    mode = request.POST.get("mode", Submission.Mode.SUBMIT)
    if mode not in Submission.Mode.values:
        return JsonResponse({"error": "Chế độ không hợp lệ"}, status=400)
    if not sql.strip():
        return JsonResponse({"error": "Bài nộp trống"}, status=400)
    if len(sql) > settings.MAX_CODE_LENGTH:
        return JsonResponse({"error": "Bài nộp quá dài"}, status=400)
    wait = _seconds_until_allowed(request.user)
    if wait:
        return JsonResponse({"error": f"Bạn gửi bài quá nhanh, hãy thử lại sau {wait} giây",
                             "retry_after": wait},
                            status=429, headers={"Retry-After": str(wait)})

    sub = Submission.objects.create(user=request.user, problem=problem, code=sql, mode=mode,
                                    **context)
    transaction.on_commit(lambda: judge_submission.delay(sub.pk))
    return JsonResponse({"id": sub.pk, "status_url": reverse("submission_status", args=[sub.pk])})


@login_required
def status(request, pk):
    sub = _get_own_submission(request, pk)
    return JsonResponse({
        "id": sub.pk,
        "mode": sub.mode,
        "done": sub.is_done,
        "verdict": sub.verdict,
        "verdict_label": V.LABELS[sub.verdict],
        "score": sub.score,
        "time_ms": sub.time_ms,
        "detail": sub.detail,
        "url": reverse("submission_detail", args=[sub.pk]),
    })


@login_required
def submission_list(request):
    qs = Submission.objects.filter(user=request.user, mode=Submission.Mode.SUBMIT) \
        .select_related("problem", "assignment__classroom", "contest")
    page = Paginator(qs, 50).get_page(request.GET.get("page"))
    return render(request, "submissions/list.html", {"page": page})


@login_required
def submission_detail(request, pk):
    return render(request, "submissions/detail.html", {"sub": _get_own_submission(request, pk)})

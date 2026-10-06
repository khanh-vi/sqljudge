from django.conf import settings
from django.contrib.auth.decorators import login_required
from django.core.paginator import Paginator
from django.db import transaction
from django.http import Http404, JsonResponse
from django.shortcuts import get_object_or_404, render
from django.urls import reverse
from django.views.decorators.http import require_POST

from classrooms.models import Assignment, Membership
from judge import verdicts as V
from problems.models import Problem

from .models import Submission
from .tasks import judge_submission


def _get_own_submission(request, pk):
    sub = get_object_or_404(
        Submission.objects.select_related("problem", "user", "assignment__classroom"), pk=pk)
    if not sub.can_view(request.user):
        raise Http404
    return sub


def _resolve_assignment(request, problem):
    """Trả về (assignment hoặc None, lỗi hoặc None) cho một lần nộp."""
    assignment_id = request.POST.get("assignment")
    if not assignment_id:
        return None, (None if problem.is_public else "Không tìm thấy đề bài")
    assignment = Assignment.objects.select_related("classroom").filter(pk=assignment_id).first()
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


@login_required
@require_POST
def create(request, code):
    problem = get_object_or_404(Problem, code=code)
    assignment, error = _resolve_assignment(request, problem)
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

    sub = Submission.objects.create(user=request.user, problem=problem, code=sql, mode=mode,
                                    assignment=assignment)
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
        .select_related("problem", "assignment__classroom")
    page = Paginator(qs, 50).get_page(request.GET.get("page"))
    return render(request, "submissions/list.html", {"page": page})


@login_required
def submission_detail(request, pk):
    return render(request, "submissions/detail.html", {"sub": _get_own_submission(request, pk)})

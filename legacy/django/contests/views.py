from django.contrib import messages
from django.contrib.auth.decorators import login_required
from django.db.models import Q
from django.http import Http404
from django.shortcuts import get_object_or_404, redirect, render
from django.views.decorators.http import require_POST

from judge import verdicts as V
from problems.views import render_problem
from submissions.models import Submission

from .models import Contest, Participant
from .scoreboard import build_scoreboard


def _contest_for(request, code):
    contest = get_object_or_404(Contest.objects.select_related("classroom"), code=code)
    if not contest.can_view(request.user):
        raise Http404
    return contest


def contest_list(request):
    user = request.user
    qs = Contest.objects.select_related("classroom")
    if not user.is_superuser:
        visible = Q(is_published=True, classroom__isnull=True)
        if user.is_authenticated:
            visible |= Q(is_published=True, classroom__memberships__user=user)
            visible |= Q(created_by=user)
            visible |= Q(classroom__memberships__user=user,
                         classroom__memberships__role="teacher")
        qs = qs.filter(visible).distinct()

    groups = {"running": [], "upcoming": [], "ended": []}
    for contest in qs:
        groups[contest.status()].append(contest)
    groups["upcoming"].reverse()  # sắp diễn ra: gần nhất lên đầu

    registered = set()
    if user.is_authenticated:
        registered = set(Participant.objects.filter(user=user).values_list("contest_id", flat=True))
    return render(request, "contests/list.html", {
        "groups": [("Đang diễn ra", groups["running"]), ("Sắp diễn ra", groups["upcoming"]),
                   ("Đã kết thúc", groups["ended"])],
        "registered": registered,
        "can_create": user.has_perm("contests.add_contest"),
    })


def contest_detail(request, code):
    contest = _contest_for(request, code)
    user = request.user
    solved, tried = set(), set()
    if user.is_authenticated:
        mine = Submission.objects.filter(contest=contest, user=user, mode=Submission.Mode.SUBMIT)
        tried = set(mine.values_list("problem_id", flat=True))
        solved = set(mine.filter(verdict=V.ACCEPTED).values_list("problem_id", flat=True))
    return render(request, "contests/detail.html", {
        "contest": contest,
        "status": contest.status(),
        "is_organizer": contest.is_organizer(user),
        "is_participant": contest.is_participant(user),
        "can_register": contest.can_register(user) and not contest.is_participant(user),
        "can_see_problems": contest.can_see_problems(user),
        "items": contest.ordered_items(),
        "solved": solved,
        "tried": tried,
        "participant_count": contest.participants.count(),
    })


@login_required
@require_POST
def contest_register(request, code):
    contest = _contest_for(request, code)
    if not contest.can_register(request.user):
        messages.error(request, "Không thể đăng ký kỳ thi này.")
    else:
        _, created = Participant.objects.get_or_create(contest=contest, user=request.user)
        if created:
            messages.success(request, "Đăng ký thành công. Chúc bạn thi tốt!")
    return redirect("contest_detail", contest.code)


def contest_problem(request, code, label):
    contest = _contest_for(request, code)
    if not contest.can_see_problems(request.user):
        raise Http404
    item = get_object_or_404(contest.items.select_related("problem"), label=label.upper())
    return render_problem(request, item.problem, {
        "contest": contest,
        "contest_label": item.label,
    })


def contest_scoreboard(request, code):
    contest = _contest_for(request, code)
    is_organizer = contest.is_organizer(request.user)
    if not contest.has_started() and not is_organizer:
        raise Http404
    board = build_scoreboard(contest, hide_frozen=not is_organizer)
    context = {
        "contest": contest,
        "board": board,
        "is_organizer": is_organizer,
        "is_icpc": contest.format == Contest.Format.ICPC,
        "real_frozen": is_organizer and contest.is_frozen(),
    }
    if request.GET.get("partial"):
        return render(request, "contests/_scoreboard_table.html", context)
    return render(request, "contests/scoreboard.html", context)


@login_required
@require_POST
def contest_unfreeze(request, code):
    contest = _contest_for(request, code)
    if not contest.is_organizer(request.user):
        raise Http404
    if contest.status() != "ended":
        messages.error(request, "Chỉ mở băng được sau khi kỳ thi kết thúc.")
    else:
        contest.is_unfrozen = True
        contest.save(update_fields=["is_unfrozen"])
        messages.success(request, "Đã mở băng bảng xếp hạng.")
    return redirect("contest_scoreboard", contest.code)

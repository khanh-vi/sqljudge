import csv

from django.contrib import messages
from django.contrib.auth.decorators import login_required, permission_required
from django.db import transaction
from django.http import Http404, HttpResponse
from django.shortcuts import get_object_or_404, redirect, render
from django.utils import timezone
from django.views.decorators.http import require_POST

from problems.views import render_problem

from .forms import AssignmentForm, ClassroomForm, JoinForm
from .models import Assignment, Classroom, Membership, generate_join_code
from .scoring import assignment_scores


# ---------- Helpers phân quyền ----------

def _classroom_for(request, code, teacher=False):
    """Lấy lớp + vai trò của user; 404 nếu không phải thành viên (hoặc không phải GV)."""
    classroom = get_object_or_404(Classroom, code=code)
    role = classroom.role_of(request.user)
    if role is None or (teacher and role != Membership.Role.TEACHER):
        raise Http404
    return classroom, role


def _assignment_for(request, code, pk, teacher=False):
    classroom, role = _classroom_for(request, code, teacher)
    assignment = get_object_or_404(Assignment.objects.select_related("classroom"),
                                   pk=pk, classroom=classroom)
    is_teacher = role == Membership.Role.TEACHER
    if not is_teacher and not assignment.is_visible_to_students():
        raise Http404
    return assignment, is_teacher


# ---------- Lớp học ----------

@login_required
def classroom_list(request):
    memberships = (Membership.objects.filter(user=request.user)
                   .select_related("classroom").order_by("-classroom__created_at"))
    return render(request, "classrooms/list.html", {
        "memberships": memberships,
        "join_form": JoinForm(),
        "can_create": request.user.has_perm("classrooms.add_classroom"),
    })


@login_required
@permission_required("classrooms.add_classroom", raise_exception=True)
def classroom_create(request):
    form = ClassroomForm(request.POST or None)
    if request.method == "POST" and form.is_valid():
        with transaction.atomic():
            classroom = form.save(commit=False)
            classroom.created_by = request.user
            classroom.save()
            Membership.objects.create(classroom=classroom, user=request.user,
                                      role=Membership.Role.TEACHER)
        messages.success(request, f"Đã tạo lớp. Mã tham gia: {classroom.join_code}")
        return redirect("classroom_detail", classroom.code)
    return render(request, "classrooms/form.html", {"form": form, "title": "Tạo lớp học"})


@login_required
@require_POST
def classroom_join(request):
    form = JoinForm(request.POST)
    classroom = None
    if form.is_valid():
        classroom = Classroom.objects.filter(join_code=form.cleaned_data["join_code"],
                                             is_open=True).first()
    if classroom is None:
        messages.error(request, "Mã tham gia không đúng hoặc lớp đã khoá.")
        return redirect("classroom_list")
    _, created = Membership.objects.get_or_create(classroom=classroom, user=request.user)
    if created:
        messages.success(request, f"Đã tham gia lớp {classroom.name}.")
    return redirect("classroom_detail", classroom.code)


@login_required
def classroom_detail(request, code):
    classroom, role = _classroom_for(request, code)
    is_teacher = role == Membership.Role.TEACHER
    assignments = classroom.assignments.all()
    if not is_teacher:
        assignments = assignments.filter(is_published=True)
    return render(request, "classrooms/detail.html", {
        "classroom": classroom,
        "is_teacher": is_teacher,
        "assignments": assignments,
        "memberships": classroom.memberships.select_related("user") if is_teacher else None,
        "now": timezone.now(),
    })


@login_required
def classroom_edit(request, code):
    classroom, _ = _classroom_for(request, code, teacher=True)
    form = ClassroomForm(request.POST or None, instance=classroom)
    if request.method == "POST" and form.is_valid():
        form.save()
        messages.success(request, "Đã lưu.")
        return redirect("classroom_detail", classroom.code)
    return render(request, "classrooms/form.html",
                  {"form": form, "title": "Sửa lớp học", "classroom": classroom})


@login_required
@require_POST
def classroom_reset_code(request, code):
    classroom, _ = _classroom_for(request, code, teacher=True)
    classroom.join_code = generate_join_code()
    classroom.save(update_fields=["join_code"])
    messages.success(request, f"Mã tham gia mới: {classroom.join_code}")
    return redirect("classroom_detail", classroom.code)


@login_required
@require_POST
def member_remove(request, code, user_id):
    classroom, _ = _classroom_for(request, code, teacher=True)
    deleted, _ = classroom.memberships.filter(
        user_id=user_id, role=Membership.Role.STUDENT).delete()
    if deleted:
        messages.success(request, "Đã xoá học sinh khỏi lớp.")
    return redirect("classroom_detail", classroom.code)


# ---------- Bài tập ----------

@login_required
def assignment_create(request, code):
    classroom, _ = _classroom_for(request, code, teacher=True)
    form = AssignmentForm(request.POST or None, instance=Assignment(classroom=classroom))
    if request.method == "POST" and form.is_valid():
        assignment = form.save()
        messages.success(request, "Đã tạo bài tập.")
        return redirect("assignment_detail", classroom.code, assignment.pk)
    return render(request, "classrooms/form.html",
                  {"form": form, "title": "Tạo bài tập", "classroom": classroom})


@login_required
def assignment_edit(request, code, pk):
    assignment, _ = _assignment_for(request, code, pk, teacher=True)
    form = AssignmentForm(request.POST or None, instance=assignment)
    if request.method == "POST" and form.is_valid():
        form.save()
        messages.success(request, "Đã lưu bài tập.")
        return redirect("assignment_detail", code, pk)
    return render(request, "classrooms/form.html",
                  {"form": form, "title": "Sửa bài tập", "classroom": assignment.classroom})


@login_required
def assignment_detail(request, code, pk):
    assignment, is_teacher = _assignment_for(request, code, pk)
    problems, rows = assignment_scores(assignment, [request.user])
    return render(request, "classrooms/assignment.html", {
        "assignment": assignment,
        "classroom": assignment.classroom,
        "is_teacher": is_teacher,
        "items": list(zip(problems, rows[0].cells)),
        "my_total": rows[0].total,
        "total_points": sum(p.points for p in problems),
    })


@login_required
def assignment_problem(request, code, pk, problem_code):
    assignment, is_teacher = _assignment_for(request, code, pk)
    item = get_object_or_404(assignment.items.select_related("problem"),
                             problem__code=problem_code)
    return render_problem(request, item.problem, {
        "assignment": assignment,
        "can_submit": is_teacher or assignment.accepts_submissions(),
    })


@login_required
def assignment_scores_view(request, code, pk):
    assignment, _ = _assignment_for(request, code, pk, teacher=True)
    students = list(assignment.classroom.students().order_by("username"))
    problems, rows = assignment_scores(assignment, students)

    if request.GET.get("format") == "csv":
        return _scores_csv(assignment, problems, rows)

    return render(request, "classrooms/scores.html", {
        "assignment": assignment,
        "classroom": assignment.classroom,
        "problems": problems,
        "rows": rows,
        "total_points": sum(p.points for p in problems),
    })


def _scores_csv(assignment, problems, rows):
    response = HttpResponse(content_type="text/csv; charset=utf-8")
    filename = f"diem-{assignment.classroom.code}-{assignment.pk}.csv"
    response["Content-Disposition"] = f'attachment; filename="{filename}"'
    response.write("﻿")  # BOM để Excel đọc đúng tiếng Việt
    writer = csv.writer(response)
    writer.writerow(["Tài khoản", "Họ tên", *[p.code for p in problems], "Tổng", "Số bài đúng"])
    for row in rows:
        writer.writerow([
            row.user.username,
            row.user.get_full_name(),
            *[_num(c.score) for c in row.cells],
            _num(row.total),
            row.solved,
        ])
    return response


def _num(x):
    """100.0 -> 100, 12.5 -> 12.5, None -> ô trống."""
    if x is None:
        return ""
    return int(x) if float(x).is_integer() else x

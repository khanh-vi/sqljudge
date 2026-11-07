from datetime import timedelta
from io import StringIO

from django.contrib.auth.models import Group, User
from django.core.management import call_command
from django.test import TestCase, override_settings
from django.urls import reverse
from django.utils import timezone

from judge import verdicts as V
from problems.models import Problem
from submissions.models import Submission

from .apps import TEACHER_GROUP
from .models import Assignment, AssignmentProblem, Classroom, Membership

CORRECT = ("SELECT name, salary FROM employees WHERE salary > 10000 "
           "ORDER BY salary DESC, name ASC")
WRONG = "SELECT name, salary FROM employees"


@override_settings(CELERY_TASK_ALWAYS_EAGER=True)
class ClassroomFlowTests(TestCase):
    @classmethod
    def setUpTestData(cls):
        call_command("seed_problems", stdout=StringIO())
        cls.teacher = User.objects.create_user("gv", password="x-matkhau-1")
        cls.teacher.groups.add(Group.objects.get(name=TEACHER_GROUP))
        cls.student = User.objects.create_user("hs", password="x-matkhau-2")
        cls.outsider = User.objects.create_user("nguoila", password="x-matkhau-3")
        cls.problem = Problem.objects.get(code="nhan-vien-luong-cao")
        # Đề riêng của lớp: không công khai.
        cls.private = Problem.objects.get(code="tang-luong-phong-it")
        cls.private.is_public = False
        cls.private.save()

    def setUp(self):
        self.client.force_login(self.teacher)
        res = self.client.post(reverse("classroom_create"), {
            "name": "CSDL K20", "code": "csdl-k20", "description": "", "is_open": "on"})
        self.assertEqual(res.status_code, 302)
        self.classroom = Classroom.objects.get(code="csdl-k20")
        now = timezone.now()
        self.assignment = Assignment.objects.create(
            classroom=self.classroom, title="Tuần 1",
            start_at=now - timedelta(hours=1), due_at=now + timedelta(days=1),
            allow_late=True, late_penalty=50)
        for i, p in enumerate([self.problem, self.private], start=1):
            AssignmentProblem.objects.create(assignment=self.assignment, problem=p, order=i)

    # ---- helpers ----
    def join(self, user):
        self.client.force_login(user)
        return self.client.post(reverse("classroom_join"),
                                {"join_code": self.classroom.join_code.lower()})

    def submit(self, problem, sql, assignment=None):
        data = {"code": sql, "mode": "submit"}
        if assignment:
            data["assignment"] = assignment.pk
        with self.captureOnCommitCallbacks(execute=True):
            return self.client.post(reverse("submission_create", args=[problem.code]), data)

    def url(self, name, *args):
        return reverse(name, args=[self.classroom.code, *args])

    # ---- tests ----
    def test_teacher_group_created_with_permission(self):
        self.assertTrue(self.teacher.has_perm("classrooms.add_classroom"))
        self.assertFalse(self.student.has_perm("classrooms.add_classroom"))

    def test_creator_is_teacher(self):
        self.assertTrue(self.classroom.is_teacher(self.teacher))

    def test_student_cannot_create_classroom(self):
        self.client.force_login(self.student)
        self.assertEqual(self.client.get(reverse("classroom_create")).status_code, 403)

    def test_join_with_code(self):
        res = self.join(self.student)
        self.assertRedirects(res, self.url("classroom_detail"))
        self.assertEqual(self.classroom.role_of(self.student), Membership.Role.STUDENT)

    def test_wrong_code_or_closed_class(self):
        self.client.force_login(self.student)
        self.client.post(reverse("classroom_join"), {"join_code": "SAIMA123"})
        self.classroom.is_open = False
        self.classroom.save()
        self.join(self.student)
        self.assertIsNone(self.classroom.role_of(self.student))

    def test_outsider_gets_404(self):
        self.client.force_login(self.outsider)
        self.assertEqual(self.client.get(self.url("classroom_detail")).status_code, 404)
        self.assertEqual(self.client.get(
            self.url("assignment_detail", self.assignment.pk)).status_code, 404)
        res = self.submit(self.problem, CORRECT, self.assignment)
        self.assertEqual(res.status_code, 403)

    def test_student_cannot_see_teacher_pages(self):
        self.join(self.student)
        for url in [self.url("assignment_scores", self.assignment.pk),
                    self.url("assignment_create"), self.url("classroom_edit")]:
            self.assertEqual(self.client.get(url).status_code, 404, url)

    def test_private_problem_only_through_assignment(self):
        self.join(self.student)
        self.assertEqual(self.client.get(
            reverse("problem_detail", args=[self.private.code])).status_code, 404)
        self.assertEqual(self.submit(self.private, "SELECT 1").status_code, 403)
        page = self.client.get(self.url("assignment_problem", self.assignment.pk,
                                        self.private.code))
        self.assertEqual(page.status_code, 200)
        self.assertContains(page, f'data-assignment="{self.assignment.pk}"')

    def test_unstarted_or_unpublished_assignment_hidden(self):
        self.join(self.student)
        self.assignment.start_at = timezone.now() + timedelta(hours=2)
        self.assignment.save()
        self.assertEqual(self.client.get(
            self.url("assignment_detail", self.assignment.pk)).status_code, 404)
        self.assertEqual(self.submit(self.problem, CORRECT, self.assignment).status_code, 403)

    def test_closed_assignment_rejects_submissions(self):
        self.join(self.student)
        self.assignment.allow_late = False
        self.assignment.start_at = timezone.now() - timedelta(days=2)
        self.assignment.due_at = timezone.now() - timedelta(minutes=1)
        self.assignment.save()
        res = self.submit(self.problem, CORRECT, self.assignment)
        self.assertEqual(res.status_code, 403)
        self.assertIn("hết hạn", res.json()["error"])

    def test_scores_best_submission_and_late_penalty(self):
        self.join(self.student)
        self.submit(self.problem, WRONG, self.assignment)
        self.submit(self.problem, CORRECT, self.assignment)
        # Bài nộp muộn cho đề thứ hai: đúng nhưng bị trừ 50%.
        self.submit(self.private, self.private.solution_sql, self.assignment)
        late = Submission.objects.filter(problem=self.private).latest("created_at")
        Submission.objects.filter(pk=late.pk).update(
            created_at=self.assignment.due_at + timedelta(minutes=5))

        self.client.force_login(self.teacher)
        res = self.client.get(self.url("assignment_scores", self.assignment.pk))
        row = res.context["rows"][0]
        self.assertEqual(row.user, self.student)
        self.assertEqual([c.score for c in row.cells], [100, 50])
        self.assertEqual([c.attempts for c in row.cells], [2, 1])
        self.assertTrue(row.cells[1].late)
        self.assertEqual(row.total, 150)

        csv = self.client.get(self.url("assignment_scores", self.assignment.pk) + "?format=csv")
        content = csv.content.decode("utf-8-sig")
        self.assertIn("hs,,100,50,150,2", content.replace("\r", ""))

    def test_practice_submissions_do_not_count(self):
        self.join(self.student)
        self.submit(self.problem, CORRECT)  # luyện tập tự do, không gắn bài tập
        res = self.client.get(self.url("assignment_detail", self.assignment.pk))
        self.assertIsNone(res.context["items"][0][1].score)

    def test_teacher_can_view_student_submission(self):
        self.join(self.student)
        self.submit(self.problem, CORRECT, self.assignment)
        sub = Submission.objects.get(user=self.student)
        self.assertEqual(sub.verdict, V.ACCEPTED)
        self.client.force_login(self.teacher)
        self.assertEqual(self.client.get(
            reverse("submission_detail", args=[sub.pk])).status_code, 200)
        self.client.force_login(self.outsider)
        self.assertEqual(self.client.get(
            reverse("submission_detail", args=[sub.pk])).status_code, 404)

    def test_assignment_form_creates_items_and_validates_dates(self):
        now = timezone.localtime()
        data = {
            "title": "Tuần 2", "description": "", "late_penalty": 10, "is_published": "on",
            "start_at": now.strftime("%Y-%m-%dT%H:%M"),
            "due_at": (now - timedelta(days=1)).strftime("%Y-%m-%dT%H:%M"),
            "problem_list": [self.problem.pk],
        }
        res = self.client.post(self.url("assignment_create"), data)
        self.assertEqual(res.status_code, 200)  # hạn nộp trước thời điểm mở -> lỗi
        data["due_at"] = (now + timedelta(days=7)).strftime("%Y-%m-%dT%H:%M")
        res = self.client.post(self.url("assignment_create"), data)
        self.assertEqual(res.status_code, 302)
        a = Assignment.objects.get(title="Tuần 2")
        self.assertEqual(a.ordered_problems(), [self.problem])

    def test_remove_student_and_reset_code(self):
        self.join(self.student)
        old_code = self.classroom.join_code
        self.client.force_login(self.teacher)
        self.client.post(self.url("classroom_reset_code"))
        self.client.post(self.url("member_remove", self.student.pk))
        self.classroom.refresh_from_db()
        self.assertNotEqual(self.classroom.join_code, old_code)
        self.assertIsNone(self.classroom.role_of(self.student))

    def test_pages_render(self):
        self.join(self.student)
        for url in [reverse("classroom_list"), self.url("classroom_detail"),
                    self.url("assignment_detail", self.assignment.pk),
                    self.url("assignment_problem", self.assignment.pk, self.problem.code)]:
            self.assertEqual(self.client.get(url).status_code, 200, url)
        self.client.force_login(self.teacher)
        for url in [self.url("classroom_detail"), self.url("assignment_create"),
                    self.url("assignment_edit", self.assignment.pk),
                    self.url("assignment_scores", self.assignment.pk)]:
            self.assertEqual(self.client.get(url).status_code, 200, url)

from datetime import timedelta
from io import StringIO

from django.contrib.auth.models import Group, User
from django.core.management import call_command
from django.test import TestCase, override_settings
from django.urls import reverse
from django.utils import timezone

from classrooms.apps import TEACHER_GROUP
from classrooms.models import Classroom, Membership
from judge import verdicts as V
from problems.models import Problem
from submissions.models import Submission

from .models import Contest, ContestProblem, Participant
from .scoreboard import build_scoreboard

CORRECT = ("SELECT name, salary FROM employees WHERE salary > 10000 "
           "ORDER BY salary DESC, name ASC")


class ContestTestBase(TestCase):
    @classmethod
    def setUpTestData(cls):
        call_command("seed_problems", stdout=StringIO())
        cls.admin = User.objects.create_user("btc", password="x-matkhau-0")
        cls.a = User.objects.create_user("an", password="x-matkhau-1")
        cls.b = User.objects.create_user("binh", password="x-matkhau-2")
        cls.c = User.objects.create_user("chi", password="x-matkhau-3")
        cls.p1 = Problem.objects.get(code="nhan-vien-luong-cao")
        cls.p2 = Problem.objects.get(code="so-nhan-vien-moi-phong")

    def make_contest(self, fmt=Contest.Format.ICPC, started_minutes_ago=60, length=120, **kw):
        start = timezone.now() - timedelta(minutes=started_minutes_ago)
        contest = Contest.objects.create(
            code=f"c-{fmt}-{Contest.objects.count()}", title="Kỳ thi thử", format=fmt,
            start_at=start, end_at=start + timedelta(minutes=length),
            created_by=self.admin, **kw)
        ContestProblem.objects.create(contest=contest, problem=self.p1, order=1)
        ContestProblem.objects.create(contest=contest, problem=self.p2, order=2)
        return contest

    def register(self, contest, *users):
        for u in users:
            Participant.objects.create(contest=contest, user=u)

    def sub(self, contest, user, problem, verdict, minute, score=None):
        s = Submission.objects.create(
            user=user, problem=problem, contest=contest, code="--", verdict=verdict,
            score=score if score is not None else (100 if verdict == V.ACCEPTED else 0))
        Submission.objects.filter(pk=s.pk).update(
            created_at=contest.start_at + timedelta(minutes=minute))
        return s


class ScoreboardTests(ContestTestBase):
    def test_labels_auto_assigned(self):
        contest = self.make_contest()
        self.assertEqual([it.label for it in contest.ordered_items()], ["A", "B"])

    def test_icpc_ranking_and_penalty(self):
        contest = self.make_contest()
        self.register(contest, self.a, self.b, self.c)
        # An: A đúng phút 10 sau 1 lần sai; B đúng phút 30  -> 2 bài, penalty 10+20 + 30 = 60
        self.sub(contest, self.a, self.p1, V.WRONG_ANSWER, 5)
        self.sub(contest, self.a, self.p1, V.ACCEPTED, 10)
        self.sub(contest, self.a, self.p2, V.ACCEPTED, 30)
        # Bình: A đúng phút 8, B đúng phút 20 -> 2 bài, penalty 28 (hạng 1)
        self.sub(contest, self.b, self.p1, V.ACCEPTED, 8)
        self.sub(contest, self.b, self.p2, V.ACCEPTED, 20)
        # Chi: chỉ sai
        self.sub(contest, self.c, self.p1, V.WRONG_ANSWER, 3)

        board = build_scoreboard(contest, hide_frozen=True)
        self.assertEqual([(r.user.username, r.rank, r.solved, r.penalty) for r in board.rows],
                         [("binh", 1, 2, 28), ("an", 2, 2, 60), ("chi", 3, 0, 0)])
        binh, an, chi = board.rows
        self.assertTrue(binh.cells[0].first and binh.cells[1].first)
        self.assertFalse(an.cells[0].first)
        self.assertEqual((an.cells[0].wrong, an.cells[0].time), (1, 10))
        self.assertEqual(chi.cells[0].wrong, 1)

    def test_runtime_error_not_penalized_and_resubmit_after_ac_ignored(self):
        contest = self.make_contest()
        self.register(contest, self.a)
        self.sub(contest, self.a, self.p1, V.RUNTIME_ERROR, 1)
        self.sub(contest, self.a, self.p1, V.INTERNAL_ERROR, 2)
        self.sub(contest, self.a, self.p1, V.ACCEPTED, 5)
        self.sub(contest, self.a, self.p1, V.WRONG_ANSWER, 6)
        row = build_scoreboard(contest, hide_frozen=True).rows[0]
        self.assertEqual((row.solved, row.penalty), (1, 5))

    def test_ties_share_rank(self):
        contest = self.make_contest()
        self.register(contest, self.a, self.b, self.c)
        self.sub(contest, self.a, self.p1, V.ACCEPTED, 10)
        self.sub(contest, self.b, self.p1, V.ACCEPTED, 10)
        ranks = [r.rank for r in build_scoreboard(contest, hide_frozen=True).rows]
        self.assertEqual(ranks, [1, 1, 3])

    def test_submissions_outside_contest_time_and_non_participants_ignored(self):
        contest = self.make_contest(started_minutes_ago=200, length=120)  # đã kết thúc
        self.register(contest, self.a)
        self.sub(contest, self.a, self.p1, V.ACCEPTED, 130)  # sau giờ thi (luyện lại)
        self.sub(contest, self.b, self.p1, V.ACCEPTED, 10)   # không đăng ký
        board = build_scoreboard(contest, hide_frozen=True)
        self.assertEqual(len(board.rows), 1)
        self.assertEqual(board.rows[0].solved, 0)

    def test_freeze_hides_late_results_for_public_only(self):
        # Kỳ thi 120 phút, đã chạy 110 phút, đóng băng 30 phút cuối (từ phút 90).
        contest = self.make_contest(started_minutes_ago=110, freeze_minutes=30)
        self.register(contest, self.a, self.b)
        self.sub(contest, self.a, self.p1, V.ACCEPTED, 50)
        self.sub(contest, self.b, self.p1, V.WRONG_ANSWER, 95)
        self.sub(contest, self.b, self.p1, V.ACCEPTED, 100)

        public = build_scoreboard(contest, hide_frozen=True)
        self.assertTrue(public.frozen)
        b_public = next(r for r in public.rows if r.user == self.b)
        self.assertEqual((b_public.solved, b_public.cells[0].pending), (0, 2))

        real = build_scoreboard(contest, hide_frozen=False)
        self.assertFalse(real.frozen)
        b_real = next(r for r in real.rows if r.user == self.b)
        self.assertEqual((b_real.solved, b_real.penalty), (1, 120))

        contest.is_unfrozen = True
        contest.save()
        self.assertFalse(build_scoreboard(contest, hide_frozen=True).frozen)

    def test_pending_judging_shown_as_pending(self):
        contest = self.make_contest()
        self.register(contest, self.a)
        self.sub(contest, self.a, self.p1, V.JUDGING, 5)
        cell = build_scoreboard(contest, hide_frozen=False).rows[0].cells[0]
        self.assertEqual((cell.solved, cell.pending), (False, 1))

    def test_ioi_best_score(self):
        contest = self.make_contest(fmt=Contest.Format.IOI)
        self.register(contest, self.a, self.b)
        self.sub(contest, self.a, self.p1, V.WRONG_ANSWER, 5, score=50)
        self.sub(contest, self.a, self.p1, V.WRONG_ANSWER, 6, score=25)
        self.sub(contest, self.a, self.p2, V.ACCEPTED, 9)
        self.sub(contest, self.b, self.p1, V.ACCEPTED, 3)
        board = build_scoreboard(contest, hide_frozen=True)
        self.assertEqual([(r.user.username, r.total, r.solved) for r in board.rows],
                         [("an", 150, 1), ("binh", 100, 1)])
        self.assertEqual(board.rows[0].cells[0].score, 50)
        self.assertTrue(board.rows[0].cells[1].full)


@override_settings(CELERY_TASK_ALWAYS_EAGER=True)
class ContestFlowTests(ContestTestBase):
    def submit(self, contest, problem, sql=CORRECT):
        with self.captureOnCommitCallbacks(execute=True):
            return self.client.post(reverse("submission_create", args=[problem.code]),
                                    {"code": sql, "mode": "submit", "contest": contest.pk})

    def test_full_flow_register_submit_scoreboard(self):
        contest = self.make_contest()
        self.client.force_login(self.a)
        # Chưa đăng ký: không thấy đề, không nộp được.
        self.assertEqual(self.client.get(
            reverse("contest_problem", args=[contest.code, "A"])).status_code, 404)
        res = self.submit(contest, self.p1)
        self.assertEqual(res.status_code, 403)
        self.assertIn("chưa đăng ký", res.json()["error"])

        self.client.post(reverse("contest_register", args=[contest.code]))
        self.assertTrue(contest.is_participant(self.a))
        page = self.client.get(reverse("contest_problem", args=[contest.code, "a"]))
        self.assertContains(page, f'data-contest="{contest.pk}"')
        self.assertEqual(self.submit(contest, self.p1).status_code, 200)

        board = self.client.get(reverse("contest_scoreboard", args=[contest.code]))
        row = board.context["board"].rows[0]
        self.assertEqual((row.user, row.solved), (self.a, 1))
        partial = self.client.get(reverse("contest_scoreboard", args=[contest.code]) + "?partial=1")
        self.assertNotContains(partial, "<html")
        self.assertContains(partial, "an")

    def test_upcoming_contest_hides_problems_and_scoreboard(self):
        contest = self.make_contest(started_minutes_ago=-30)
        self.client.force_login(self.a)
        self.client.post(reverse("contest_register", args=[contest.code]))
        self.assertTrue(contest.is_participant(self.a))  # đăng ký trước được
        for url in [reverse("contest_problem", args=[contest.code, "A"]),
                    reverse("contest_scoreboard", args=[contest.code])]:
            self.assertEqual(self.client.get(url).status_code, 404, url)
        self.assertEqual(self.submit(contest, self.p1).status_code, 403)
        # Ban tổ chức xem trước được.
        self.client.force_login(self.admin)
        self.assertEqual(self.client.get(
            reverse("contest_problem", args=[contest.code, "A"])).status_code, 200)

    def test_ended_contest_allows_upsolving_without_registration(self):
        contest = self.make_contest(started_minutes_ago=300)
        self.client.force_login(self.b)
        self.client.post(reverse("contest_register", args=[contest.code]))
        self.assertFalse(contest.is_participant(self.b))  # hết giờ: không đăng ký được
        self.assertEqual(self.client.get(
            reverse("contest_problem", args=[contest.code, "B"])).status_code, 200)
        self.assertEqual(self.submit(contest, self.p1).status_code, 200)
        self.assertEqual(build_scoreboard(contest, hide_frozen=True).rows, [])

    def test_organizer_cannot_register(self):
        contest = self.make_contest()
        self.client.force_login(self.admin)
        self.client.post(reverse("contest_register", args=[contest.code]))
        self.assertFalse(contest.is_participant(self.admin))

    def test_classroom_contest_only_for_members(self):
        teacher = User.objects.create_user("gv", password="x-matkhau-9")
        classroom = Classroom.objects.create(code="lop", name="Lớp", created_by=teacher)
        Membership.objects.create(classroom=classroom, user=teacher, role=Membership.Role.TEACHER)
        Membership.objects.create(classroom=classroom, user=self.a)
        contest = self.make_contest(classroom=classroom)

        self.client.force_login(self.b)  # không thuộc lớp
        self.assertEqual(self.client.get(
            reverse("contest_detail", args=[contest.code])).status_code, 404)
        self.assertNotContains(self.client.get(reverse("contest_list")), contest.title)

        self.client.force_login(self.a)
        self.assertContains(self.client.get(reverse("contest_list")), contest.title)
        self.assertTrue(contest.can_register(self.a))
        self.assertTrue(contest.is_organizer(teacher))  # GV của lớp là ban tổ chức

    def test_unpublished_contest_hidden(self):
        contest = self.make_contest(is_published=False)
        self.client.force_login(self.a)
        self.assertEqual(self.client.get(
            reverse("contest_detail", args=[contest.code])).status_code, 404)

    def test_unfreeze_only_after_end_by_organizer(self):
        contest = self.make_contest(started_minutes_ago=110, freeze_minutes=30)
        url = reverse("contest_unfreeze", args=[contest.code])
        self.client.force_login(self.a)
        self.assertEqual(self.client.post(url).status_code, 404)
        self.client.force_login(self.admin)
        self.client.post(url)
        contest.refresh_from_db()
        self.assertFalse(contest.is_unfrozen)  # chưa kết thúc
        Contest.objects.filter(pk=contest.pk).update(
            end_at=timezone.now() - timedelta(minutes=1))
        self.client.post(url)
        contest.refresh_from_db()
        self.assertTrue(contest.is_unfrozen)

    def test_organizer_can_view_participant_submission(self):
        contest = self.make_contest()
        self.register(contest, self.a)
        self.client.force_login(self.a)
        self.submit(contest, self.p1)
        sub = Submission.objects.get(user=self.a)
        self.client.force_login(self.admin)
        self.assertEqual(self.client.get(
            reverse("submission_detail", args=[sub.pk])).status_code, 200)
        self.client.force_login(self.b)
        self.assertEqual(self.client.get(
            reverse("submission_detail", args=[sub.pk])).status_code, 404)

    def test_teacher_group_has_contest_permission(self):
        teacher = User.objects.create_user("gv2", password="x-matkhau-8")
        teacher.groups.add(Group.objects.get(name=TEACHER_GROUP))
        self.assertTrue(teacher.has_perm("contests.add_contest"))

    def test_pages_render(self):
        contest = self.make_contest(freeze_minutes=90)
        self.register(contest, self.a)
        self.client.force_login(self.a)
        for url in [reverse("contest_list"), reverse("contest_detail", args=[contest.code]),
                    reverse("contest_scoreboard", args=[contest.code]),
                    reverse("contest_problem", args=[contest.code, "B"])]:
            self.assertEqual(self.client.get(url).status_code, 200, url)
        self.client.logout()
        self.assertEqual(self.client.get(reverse("contest_list")).status_code, 200)

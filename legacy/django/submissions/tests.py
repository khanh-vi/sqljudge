from datetime import timedelta
from io import StringIO

from django.contrib.auth.models import User
from django.core.management import call_command
from django.test import TestCase, override_settings
from django.urls import reverse
from django.utils import timezone

from judge import verdicts as V
from problems.models import Problem

from .models import Submission


@override_settings(CELERY_TASK_ALWAYS_EAGER=True, SUBMIT_RATE_LIMIT=1000)
class SubmitFlowTests(TestCase):
    @classmethod
    def setUpTestData(cls):
        call_command("seed_problems", stdout=StringIO())
        cls.user = User.objects.create_user("hs1", password="matkhau-123")

    def setUp(self):
        self.client.force_login(self.user)

    def submit(self, code, sql, mode="submit"):
        url = reverse("submission_create", args=[code])
        with self.captureOnCommitCallbacks(execute=True):
            res = self.client.post(url, {"code": sql, "mode": mode})
        self.assertEqual(res.status_code, 200, res.content)
        return self.client.get(res.json()["status_url"]).json()

    def test_seeded_reference_solutions_pass(self):
        for problem in Problem.objects.all():
            data = self.submit(problem.code, problem.solution_sql)
            self.assertEqual(data["verdict"], V.ACCEPTED, problem.code)
            self.assertEqual(data["score"], problem.points)

    def test_inner_join_gets_wrong_answer(self):
        data = self.submit("so-nhan-vien-moi-phong",
                           "SELECT d.name, COUNT(*) FROM departments d "
                           "JOIN employees e ON e.department_id = d.id GROUP BY d.id")
        self.assertEqual(data["verdict"], V.WRONG_ANSWER)
        self.assertEqual(data["detail"]["tests"][0]["verdict"], V.ACCEPTED)  # qua test mẫu
        self.assertLess(data["score"], 100)

    def test_run_mode_only_uses_samples_and_returns_tables(self):
        data = self.submit("nhan-vien-luong-cao", "SELECT name, salary FROM employees", mode="run")
        self.assertEqual(data["detail"]["total"], 1)
        self.assertIn("actual", data["detail"]["tests"][0])
        self.assertEqual(Submission.objects.get().score, 0)

    def test_pages_render(self):
        for url in [reverse("problem_list"),
                    reverse("problem_detail", args=["nhan-vien-luong-cao"]),
                    reverse("submission_list")]:
            self.assertEqual(self.client.get(url).status_code, 200, url)

    def test_cannot_see_other_users_submission(self):
        data = self.submit("nhan-vien-luong-cao", "SELECT 1")
        other = User.objects.create_user("hs2", password="matkhau-456")
        self.client.force_login(other)
        res = self.client.get(reverse("submission_status", args=[data["id"]]))
        self.assertEqual(res.status_code, 404)

    def test_anonymous_cannot_submit(self):
        self.client.logout()
        res = self.client.post(reverse("submission_create", args=["nhan-vien-luong-cao"]),
                               {"code": "SELECT 1"})
        self.assertEqual(res.status_code, 302)


@override_settings(CELERY_TASK_ALWAYS_EAGER=True, SUBMIT_RATE_LIMIT=3, SUBMIT_RATE_WINDOW=60)
class RateLimitTests(TestCase):
    @classmethod
    def setUpTestData(cls):
        call_command("seed_problems", stdout=StringIO())
        cls.user = User.objects.create_user("hs1", password="matkhau-123")
        cls.url = reverse("submission_create", args=["nhan-vien-luong-cao"])

    def setUp(self):
        self.client.force_login(self.user)

    def send(self, mode="submit"):
        with self.captureOnCommitCallbacks(execute=True):
            return self.client.post(self.url, {"code": "SELECT 1", "mode": mode})

    def test_blocks_after_limit_and_counts_run_mode(self):
        for mode in ["run", "submit", "run"]:
            self.assertEqual(self.send(mode).status_code, 200)
        res = self.send()
        self.assertEqual(res.status_code, 429)
        wait = res.json()["retry_after"]
        self.assertTrue(1 <= wait <= 60)
        self.assertEqual(res["Retry-After"], str(wait))
        self.assertEqual(Submission.objects.count(), 3)

    def test_allowed_again_after_window(self):
        for _ in range(3):
            self.send()
        Submission.objects.update(created_at=timezone.now() - timedelta(seconds=61))
        self.assertEqual(self.send().status_code, 200)

    def test_retry_after_follows_oldest_submission_in_window(self):
        for _ in range(3):
            self.send()
        oldest = Submission.objects.order_by("created_at").first()
        Submission.objects.filter(pk=oldest.pk).update(
            created_at=timezone.now() - timedelta(seconds=50))
        self.assertLessEqual(self.send().json()["retry_after"], 10)

    def test_limit_is_per_user(self):
        for _ in range(3):
            self.send()
        self.client.force_login(User.objects.create_user("hs2", password="matkhau-456"))
        self.assertEqual(self.send().status_code, 200)

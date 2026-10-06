from io import StringIO

from django.contrib.auth.models import User
from django.core.management import call_command
from django.test import TestCase, override_settings
from django.urls import reverse

from judge import verdicts as V
from submissions.models import Submission

from .models import Problem


@override_settings(CELERY_TASK_ALWAYS_EAGER=True)
class PageTests(TestCase):
    @classmethod
    def setUpTestData(cls):
        call_command("seed_problems", stdout=StringIO())
        cls.user = User.objects.create_user("hs", password="x-matkhau-1", first_name="Lan")
        cls.easy = Problem.objects.get(code="nhan-vien-luong-cao")
        cls.medium = Problem.objects.get(code="so-nhan-vien-moi-phong")

    def codes(self, response):
        return [p.code for p in response.context["problems"]]

    def test_home_anonymous_and_logged_in(self):
        res = self.client.get(reverse("home"))
        self.assertEqual(res.status_code, 200)
        self.assertEqual(res.context["stats"]["problems"], 3)
        self.assertContains(res, "Đăng ký")
        self.client.force_login(self.user)
        res = self.client.get(reverse("home"))
        self.assertContains(res, "Đề bạn đã giải")
        self.assertContains(res, '<span class="avatar">L</span>', html=False)

    def test_filters(self):
        url = reverse("problem_list")
        self.assertEqual(len(self.codes(self.client.get(url))), 3)
        self.assertEqual(self.codes(self.client.get(url, {"q": "phòng ban"})), [self.medium.code])
        self.assertEqual(self.codes(self.client.get(url, {"difficulty": "medium"})), [self.medium.code])
        self.assertEqual(self.codes(self.client.get(url, {"tag": "JOIN"})), [self.medium.code])
        self.assertEqual(self.codes(self.client.get(url, {"q": "khong-co-de-nay"})), [])

    def test_status_filter_and_progress(self):
        Submission.objects.create(user=self.user, problem=self.easy, code="--",
                                  verdict=V.ACCEPTED, score=100)
        Submission.objects.create(user=self.user, problem=self.medium, code="--",
                                  verdict=V.WRONG_ANSWER)
        self.client.force_login(self.user)
        url = reverse("problem_list")
        res = self.client.get(url)
        self.assertEqual(res.context["progress"]["solved"], 1)
        self.assertEqual(res.context["solved"], {self.easy.id})
        self.assertEqual(res.context["tried"], {self.medium.id})
        self.assertEqual(self.codes(self.client.get(url, {"status": "solved"})), [self.easy.code])
        self.assertNotIn(self.easy.code, self.codes(self.client.get(url, {"status": "todo"})))
        rates = {p.code: p.ac_rate for p in res.context["problems"]}
        self.assertEqual((rates[self.easy.code], rates[self.medium.code]), (100, 0))
        counts = {d["value"]: d["total"] for d in res.context["progress"]["by_difficulty"]}
        self.assertEqual(counts, {"easy": 2, "medium": 1, "hard": 0})
        easy = res.context["progress"]["by_difficulty"][0]
        self.assertEqual((easy["solved"], easy["total"]), (1, 2))
        self.assertAlmostEqual(easy["dash"], easy["circ"] / 2, places=1)
        # SVG cần dấu chấm thập phân, không phải dấu phẩy kiểu tiếng Việt.
        self.assertContains(res, f'stroke-dasharray="{easy["dash"]} {easy["circ"]}"')

    def test_problem_page_shows_schema_diagram(self):
        res = self.client.get(reverse("problem_detail", args=[self.medium.code]))
        schema = dict(res.context["schema"])
        fk = next(c for c in schema["employees"] if c.name == "department_id")
        self.assertEqual(fk.fk, "departments.id")
        self.assertContains(res, "→ departments.id")
        self.assertContains(res, 'title="Khoá chính"')

    def test_other_pages_render(self):
        sub = Submission.objects.create(user=self.user, problem=self.easy, code="SELECT 1",
                                        verdict=V.ACCEPTED, score=100)
        for url in [reverse("login"), reverse("signup")]:
            self.assertEqual(self.client.get(url).status_code, 200, url)
        self.client.force_login(self.user)
        for url in [reverse("submission_list"), reverse("submission_detail", args=[sub.pk])]:
            self.assertEqual(self.client.get(url).status_code, 200, url)

import secrets

from django.conf import settings
from django.core.exceptions import ValidationError
from django.db import models
from django.utils import timezone

from problems.models import Problem

JOIN_CODE_ALPHABET = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789"  # bỏ 0/O, 1/I cho dễ đọc


def generate_join_code(length=8):
    return "".join(secrets.choice(JOIN_CODE_ALPHABET) for _ in range(length))


class Classroom(models.Model):
    code = models.SlugField("Mã lớp", max_length=64, unique=True,
                            help_text="Dùng trong đường dẫn, ví dụ: csdl-k20")
    name = models.CharField("Tên lớp", max_length=200)
    description = models.TextField("Mô tả", blank=True)
    join_code = models.CharField("Mã tham gia", max_length=16, unique=True,
                                 default=generate_join_code)
    is_open = models.BooleanField("Cho phép tham gia bằng mã", default=True)
    created_by = models.ForeignKey(settings.AUTH_USER_MODEL, on_delete=models.PROTECT,
                                   related_name="created_classrooms")
    members = models.ManyToManyField(settings.AUTH_USER_MODEL, through="Membership",
                                     related_name="classrooms")
    created_at = models.DateTimeField(auto_now_add=True)

    class Meta:
        ordering = ["-created_at"]
        verbose_name = "Lớp học"
        verbose_name_plural = "Lớp học"

    def __str__(self):
        return self.name

    def role_of(self, user):
        """Vai trò của user trong lớp: TEACHER, STUDENT hoặc None."""
        if not user.is_authenticated:
            return None
        if user.is_superuser:
            return Membership.Role.TEACHER
        m = self.memberships.filter(user=user).first()
        return m.role if m else None

    def is_teacher(self, user):
        return self.role_of(user) == Membership.Role.TEACHER

    def students(self):
        return self.members.filter(memberships__classroom=self,
                                   memberships__role=Membership.Role.STUDENT)


class Membership(models.Model):
    class Role(models.TextChoices):
        TEACHER = "teacher", "Giáo viên"
        STUDENT = "student", "Học sinh"

    classroom = models.ForeignKey(Classroom, on_delete=models.CASCADE, related_name="memberships")
    user = models.ForeignKey(settings.AUTH_USER_MODEL, on_delete=models.CASCADE,
                             related_name="memberships")
    role = models.CharField("Vai trò", max_length=10, choices=Role.choices, default=Role.STUDENT)
    joined_at = models.DateTimeField(auto_now_add=True)

    class Meta:
        constraints = [models.UniqueConstraint(fields=["classroom", "user"],
                                               name="unique_membership")]
        ordering = ["role", "user__username"]
        verbose_name = "Thành viên"
        verbose_name_plural = "Thành viên"

    def __str__(self):
        return f"{self.user} – {self.classroom} ({self.get_role_display()})"


class Assignment(models.Model):
    classroom = models.ForeignKey(Classroom, on_delete=models.CASCADE, related_name="assignments")
    title = models.CharField("Tên bài tập", max_length=200)
    description = models.TextField("Mô tả / hướng dẫn", blank=True)
    problems = models.ManyToManyField(Problem, through="AssignmentProblem",
                                      related_name="assignments", verbose_name="Đề bài")
    start_at = models.DateTimeField("Mở từ")
    due_at = models.DateTimeField("Hạn nộp")
    allow_late = models.BooleanField("Cho nộp muộn", default=False)
    late_penalty = models.PositiveSmallIntegerField(
        "Trừ điểm nộp muộn (%)", default=20,
        help_text="Điểm của bài nộp muộn = điểm × (100 - % trừ) / 100")
    is_published = models.BooleanField("Hiện cho học sinh", default=True)
    created_at = models.DateTimeField(auto_now_add=True)

    class Meta:
        ordering = ["-due_at"]
        verbose_name = "Bài tập về nhà"
        verbose_name_plural = "Bài tập về nhà"

    def __str__(self):
        return f"{self.classroom.code} / {self.title}"

    def clean(self):
        if self.start_at and self.due_at and self.start_at >= self.due_at:
            raise ValidationError({"due_at": "Hạn nộp phải sau thời điểm mở."})
        if self.late_penalty > 100:
            raise ValidationError({"late_penalty": "Tối đa 100%."})

    # ---- Trạng thái theo thời gian ----
    def has_started(self, now=None):
        return (now or timezone.now()) >= self.start_at

    def is_past_due(self, now=None):
        return (now or timezone.now()) > self.due_at

    def accepts_submissions(self, now=None):
        now = now or timezone.now()
        return self.has_started(now) and (self.allow_late or not self.is_past_due(now))

    def is_visible_to_students(self, now=None):
        return self.is_published and self.has_started(now)

    def ordered_problems(self):
        return [ap.problem for ap in self.items.select_related("problem")]

    def total_points(self):
        return sum(ap.problem.points for ap in self.items.select_related("problem"))


class AssignmentProblem(models.Model):
    assignment = models.ForeignKey(Assignment, on_delete=models.CASCADE, related_name="items")
    problem = models.ForeignKey(Problem, on_delete=models.PROTECT)
    order = models.PositiveIntegerField(default=0)

    class Meta:
        ordering = ["order", "id"]
        constraints = [models.UniqueConstraint(fields=["assignment", "problem"],
                                               name="unique_assignment_problem")]

import string
from datetime import timedelta

from django.conf import settings
from django.core.exceptions import ValidationError
from django.db import models
from django.utils import timezone

from classrooms.models import Classroom
from problems.models import Problem


class Contest(models.Model):
    class Format(models.TextChoices):
        ICPC = "icpc", "ICPC (số bài đúng, rồi penalty)"
        IOI = "ioi", "IOI (tổng điểm theo test)"

    code = models.SlugField("Mã kỳ thi", max_length=64, unique=True)
    title = models.CharField("Tên kỳ thi", max_length=200)
    description = models.TextField("Mô tả / thể lệ", blank=True)
    format = models.CharField("Thể thức", max_length=10, choices=Format.choices,
                              default=Format.ICPC)
    start_at = models.DateTimeField("Bắt đầu")
    end_at = models.DateTimeField("Kết thúc")
    penalty_minutes = models.PositiveSmallIntegerField(
        "Phạt mỗi lần sai (phút)", default=20, help_text="Chỉ dùng cho ICPC.")
    freeze_minutes = models.PositiveSmallIntegerField(
        "Đóng băng bảng xếp hạng (phút cuối)", default=0,
        help_text="0 = không đóng băng. Ban tổ chức luôn thấy bảng thật.")
    is_unfrozen = models.BooleanField("Đã mở băng", default=False)
    classroom = models.ForeignKey(
        Classroom, on_delete=models.SET_NULL, null=True, blank=True, related_name="contests",
        verbose_name="Chỉ dành cho lớp",
        help_text="Để trống = kỳ thi công khai, ai cũng đăng ký được.")
    is_published = models.BooleanField("Hiện kỳ thi", default=True)
    problems = models.ManyToManyField(Problem, through="ContestProblem", related_name="contests")
    created_by = models.ForeignKey(settings.AUTH_USER_MODEL, on_delete=models.PROTECT,
                                   related_name="created_contests")
    created_at = models.DateTimeField(auto_now_add=True)

    class Meta:
        ordering = ["-start_at"]
        verbose_name = "Kỳ thi"
        verbose_name_plural = "Kỳ thi"

    def __str__(self):
        return self.title

    def clean(self):
        if self.start_at and self.end_at and self.start_at >= self.end_at:
            raise ValidationError({"end_at": "Thời điểm kết thúc phải sau thời điểm bắt đầu."})

    # ---- Thời gian ----
    @property
    def duration(self):
        return self.end_at - self.start_at

    @property
    def freeze_at(self):
        if not self.freeze_minutes:
            return None
        return self.end_at - timedelta(minutes=self.freeze_minutes)

    def status(self, now=None):
        now = now or timezone.now()
        if now < self.start_at:
            return "upcoming"
        if now <= self.end_at:
            return "running"
        return "ended"

    def is_running(self, now=None):
        return self.status(now) == "running"

    def has_started(self, now=None):
        return self.status(now) != "upcoming"

    def is_frozen(self, now=None):
        now = now or timezone.now()
        return bool(self.freeze_at) and not self.is_unfrozen and now >= self.freeze_at

    # ---- Quyền ----
    def is_organizer(self, user):
        if not user.is_authenticated:
            return False
        if user.is_superuser or user.id == self.created_by_id:
            return True
        return bool(self.classroom_id) and self.classroom.is_teacher(user)

    def can_view(self, user):
        if self.is_organizer(user):
            return True
        if not self.is_published:
            return False
        if self.classroom_id:
            return self.classroom.role_of(user) is not None
        return True

    def is_participant(self, user):
        return user.is_authenticated and self.participants.filter(user=user).exists()

    def can_register(self, user):
        return (user.is_authenticated and self.can_view(user)
                and self.status() != "ended" and not self.is_organizer(user))

    def can_see_problems(self, user):
        if self.is_organizer(user):
            return True
        if not self.can_view(user) or not self.has_started():
            return False
        # Đang thi: chỉ thí sinh đã đăng ký. Hết giờ: ai xem được kỳ thi cũng được luyện lại.
        return self.status() == "ended" or self.is_participant(user)

    def ordered_items(self):
        return list(self.items.select_related("problem"))


class ContestProblem(models.Model):
    contest = models.ForeignKey(Contest, on_delete=models.CASCADE, related_name="items")
    problem = models.ForeignKey(Problem, on_delete=models.PROTECT)
    label = models.CharField("Ký hiệu", max_length=4, blank=True,
                             help_text="Để trống để tự đặt A, B, C...")
    order = models.PositiveIntegerField("Thứ tự", default=0)

    class Meta:
        ordering = ["order", "id"]
        constraints = [
            models.UniqueConstraint(fields=["contest", "problem"], name="unique_contest_problem"),
        ]
        verbose_name = "Đề trong kỳ thi"
        verbose_name_plural = "Đề trong kỳ thi"

    def __str__(self):
        return f"{self.label}. {self.problem.title}"

    def save(self, *args, **kwargs):
        if not self.label:
            taken = set(self.contest.items.exclude(pk=self.pk).values_list("label", flat=True))
            self.label = next(c for c in string.ascii_uppercase if c not in taken)
        super().save(*args, **kwargs)


class Participant(models.Model):
    contest = models.ForeignKey(Contest, on_delete=models.CASCADE, related_name="participants")
    user = models.ForeignKey(settings.AUTH_USER_MODEL, on_delete=models.CASCADE,
                             related_name="contest_participations")
    registered_at = models.DateTimeField(auto_now_add=True)

    class Meta:
        constraints = [
            models.UniqueConstraint(fields=["contest", "user"], name="unique_participant"),
        ]
        verbose_name = "Thí sinh"
        verbose_name_plural = "Thí sinh"

    def __str__(self):
        return f"{self.user} @ {self.contest.code}"

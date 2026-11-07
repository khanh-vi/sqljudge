from django.conf import settings
from django.db import models

from judge import verdicts as V
from problems.models import Problem


class Submission(models.Model):
    class Mode(models.TextChoices):
        RUN = "run", "Chạy thử"      # chỉ chạy test mẫu, hiện bảng kết quả, không tính điểm
        SUBMIT = "submit", "Nộp bài"  # chạy mọi test, tính điểm

    user = models.ForeignKey(settings.AUTH_USER_MODEL, on_delete=models.CASCADE,
                             related_name="submissions")
    problem = models.ForeignKey(Problem, on_delete=models.CASCADE, related_name="submissions")
    # Nộp trong khuôn khổ một bài tập của lớp; null = luyện tập tự do.
    assignment = models.ForeignKey("classrooms.Assignment", on_delete=models.SET_NULL,
                                   null=True, blank=True, related_name="submissions")
    # Nộp trong một kỳ thi (chỉ tính điểm nếu nộp trong giờ thi).
    contest = models.ForeignKey("contests.Contest", on_delete=models.SET_NULL,
                                null=True, blank=True, related_name="submissions")
    code = models.TextField("Mã SQL")
    mode = models.CharField(max_length=10, choices=Mode.choices, default=Mode.SUBMIT)

    verdict = models.CharField(max_length=4, choices=list(V.LABELS.items()), default=V.PENDING)
    score = models.FloatField(default=0)
    time_ms = models.PositiveIntegerField(null=True, blank=True)
    detail = models.JSONField(default=dict, blank=True)

    created_at = models.DateTimeField(auto_now_add=True)
    judged_at = models.DateTimeField(null=True, blank=True)

    class Meta:
        ordering = ["-created_at"]
        indexes = [models.Index(fields=["user", "problem", "verdict"])]
        verbose_name = "Bài nộp"
        verbose_name_plural = "Bài nộp"

    def __str__(self):
        return f"#{self.pk} {self.user} – {self.problem.code} – {self.verdict}"

    @property
    def is_done(self):
        return self.verdict in V.FINAL

    @property
    def is_late(self):
        return bool(self.assignment_id) and self.created_at > self.assignment.due_at

    def can_view(self, user):
        if user.id == self.user_id or user.is_staff:
            return True
        if self.contest_id and self.contest.is_organizer(user):
            return True
        return bool(self.assignment_id) and self.assignment.classroom.is_teacher(user)

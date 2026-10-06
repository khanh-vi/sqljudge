from django.contrib import admin

from .models import Submission
from .tasks import judge_submission


@admin.register(Submission)
class SubmissionAdmin(admin.ModelAdmin):
    list_display = ["id", "user", "problem", "mode", "verdict", "score", "time_ms", "created_at"]
    list_filter = ["verdict", "mode", "problem"]
    search_fields = ["user__username", "problem__code"]
    readonly_fields = ["created_at", "judged_at"]
    actions = ["rejudge"]

    @admin.action(description="Chấm lại")
    def rejudge(self, request, queryset):
        for sub in queryset:
            judge_submission.delay(sub.pk)
        self.message_user(request, f"Đã đưa {queryset.count()} bài vào hàng đợi chấm lại.")

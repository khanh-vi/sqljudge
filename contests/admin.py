from django.contrib import admin, messages

from .models import Contest, ContestProblem, Participant


class ContestProblemInline(admin.TabularInline):
    model = ContestProblem
    extra = 3
    autocomplete_fields = ["problem"]


class ParticipantInline(admin.TabularInline):
    model = Participant
    extra = 0
    autocomplete_fields = ["user"]
    readonly_fields = ["registered_at"]


@admin.register(Contest)
class ContestAdmin(admin.ModelAdmin):
    list_display = ["code", "title", "format", "start_at", "end_at", "classroom",
                    "is_published", "participant_count"]
    list_filter = ["format", "is_published"]
    search_fields = ["code", "title"]
    exclude = ["created_by"]
    inlines = [ContestProblemInline, ParticipantInline]
    actions = ["unfreeze"]

    def get_queryset(self, request):
        qs = super().get_queryset(request)
        # Giáo viên chỉ thấy kỳ thi mình tạo.
        return qs if request.user.is_superuser else qs.filter(created_by=request.user)

    def save_model(self, request, obj, form, change):
        if not change:
            obj.created_by = request.user
        super().save_model(request, obj, form, change)

    @admin.display(description="Thí sinh")
    def participant_count(self, obj):
        return obj.participants.count()

    @admin.action(description="Mở băng bảng xếp hạng")
    def unfreeze(self, request, queryset):
        n = queryset.update(is_unfrozen=True)
        self.message_user(request, f"Đã mở băng {n} kỳ thi.", messages.SUCCESS)

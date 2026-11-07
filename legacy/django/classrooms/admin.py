from django.contrib import admin

from .models import Assignment, AssignmentProblem, Classroom, Membership


class MembershipInline(admin.TabularInline):
    model = Membership
    extra = 0
    autocomplete_fields = ["user"]


class AssignmentProblemInline(admin.TabularInline):
    model = AssignmentProblem
    extra = 1


@admin.register(Classroom)
class ClassroomAdmin(admin.ModelAdmin):
    list_display = ["code", "name", "join_code", "is_open", "created_by", "created_at"]
    search_fields = ["code", "name"]
    inlines = [MembershipInline]


@admin.register(Assignment)
class AssignmentAdmin(admin.ModelAdmin):
    list_display = ["title", "classroom", "start_at", "due_at", "is_published"]
    list_filter = ["classroom", "is_published"]
    inlines = [AssignmentProblemInline]

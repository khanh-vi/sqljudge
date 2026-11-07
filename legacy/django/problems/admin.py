from django.contrib import admin, messages

import judge
from judge import verdicts as V

from .models import Problem, Tag, TestCase


class TestCaseInline(admin.StackedInline):
    model = TestCase
    extra = 1


@admin.register(Problem)
class ProblemAdmin(admin.ModelAdmin):
    list_display = ["code", "title", "difficulty", "kind", "is_public", "testcase_count"]
    list_filter = ["difficulty", "kind", "is_public", "tags"]
    search_fields = ["code", "title"]
    filter_horizontal = ["tags"]
    inlines = [TestCaseInline]
    actions = ["validate_solution"]
    fieldsets = [
        (None, {"fields": ["code", "title", "statement", "difficulty", "tags", "is_public", "points"]}),
        ("Chấm bài", {"fields": ["kind", "dialect", "schema_sql", "solution_sql", "check_sql",
                                 "order_matters", "float_precision", "time_limit_ms", "max_rows"]}),
    ]

    @admin.display(description="Số test")
    def testcase_count(self, obj):
        return obj.testcases.count()

    @admin.action(description="Kiểm tra lời giải mẫu chạy được trên mọi test")
    def validate_solution(self, request, queryset):
        for problem in queryset:
            tests = [t.to_spec() for t in problem.testcases.all()]
            result = judge.grade(problem.to_spec(), tests, problem.solution_sql)
            if result.verdict == V.ACCEPTED:
                self.message_user(request, f"{problem.code}: OK ({result.total} test)")
            else:
                errors = "; ".join(t.message for t in result.tests if t.verdict != V.ACCEPTED)
                self.message_user(request, f"{problem.code}: {errors}", messages.ERROR)


admin.site.register(Tag)

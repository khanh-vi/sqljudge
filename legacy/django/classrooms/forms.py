from django import forms
from django.db import transaction

from problems.models import Problem

from .models import Assignment, AssignmentProblem, Classroom

DATETIME_WIDGET = forms.DateTimeInput(attrs={"type": "datetime-local"}, format="%Y-%m-%dT%H:%M")


class ClassroomForm(forms.ModelForm):
    class Meta:
        model = Classroom
        fields = ["name", "code", "description", "is_open"]
        widgets = {"description": forms.Textarea(attrs={"rows": 3})}


class JoinForm(forms.Form):
    join_code = forms.CharField(label="Mã tham gia", max_length=16)

    def clean_join_code(self):
        return self.cleaned_data["join_code"].strip().upper()


class AssignmentForm(forms.ModelForm):
    problem_list = forms.ModelMultipleChoiceField(
        label="Đề bài", queryset=Problem.objects.all(),
        widget=forms.CheckboxSelectMultiple,
        help_text="Đề không công khai vẫn chọn được – học sinh chỉ làm được qua bài tập này.")

    class Meta:
        model = Assignment
        fields = ["title", "description", "start_at", "due_at", "allow_late", "late_penalty",
                  "is_published"]
        widgets = {
            "description": forms.Textarea(attrs={"rows": 3}),
            "start_at": DATETIME_WIDGET,
            "due_at": DATETIME_WIDGET,
        }

    def __init__(self, *args, **kwargs):
        super().__init__(*args, **kwargs)
        if self.instance.pk:
            self.fields["problem_list"].initial = [
                ap.problem_id for ap in self.instance.items.all()]

    @transaction.atomic
    def save(self, commit=True):
        assignment = super().save(commit=commit)
        chosen = list(self.cleaned_data["problem_list"].order_by("id"))
        assignment.items.exclude(problem__in=chosen).delete()
        for order, problem in enumerate(chosen, start=1):
            AssignmentProblem.objects.update_or_create(
                assignment=assignment, problem=problem, defaults={"order": order})
        return assignment

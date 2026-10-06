from django.apps import AppConfig
from django.db.models.signals import post_migrate

TEACHER_GROUP = "Giáo viên"

# Quyền của nhóm "Giáo viên": tạo lớp, soạn đề (qua trang admin – cần bật is_staff).
TEACHER_PERMISSIONS = [
    ("classrooms", "add_classroom"),
    ("problems", "add_problem"), ("problems", "change_problem"), ("problems", "view_problem"),
    ("problems", "add_testcase"), ("problems", "change_testcase"),
    ("problems", "delete_testcase"), ("problems", "view_testcase"),
    ("problems", "add_tag"), ("problems", "view_tag"),
]


def ensure_teacher_group(sender, **kwargs):
    from django.contrib.auth.models import Group, Permission

    group, _ = Group.objects.get_or_create(name=TEACHER_GROUP)
    perms = [Permission.objects.filter(content_type__app_label=app, codename=codename).first()
             for app, codename in TEACHER_PERMISSIONS]
    group.permissions.add(*[p for p in perms if p])


class ClassroomsConfig(AppConfig):
    default_auto_field = "django.db.models.BigAutoField"
    name = "classrooms"
    verbose_name = "Lớp học"

    def ready(self):
        post_migrate.connect(ensure_teacher_group, sender=self)

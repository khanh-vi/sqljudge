from django.core.management.base import BaseCommand
from django.db import transaction

from problems.models import Problem, Tag, TestCase
from problems.sample_data import COMPANY_SCHEMA, COMPANY_TESTS, PROBLEMS


class Command(BaseCommand):
    help = "Nạp bộ đề mẫu (chạy lại nhiều lần không bị trùng)."

    @transaction.atomic
    def handle(self, *args, **options):
        for data in PROBLEMS:
            data = dict(data)
            tag_names = data.pop("tags")
            problem, created = Problem.objects.update_or_create(
                code=data.pop("code"),
                defaults={**data, "schema_sql": COMPANY_SCHEMA},
            )
            problem.tags.set([Tag.objects.get_or_create(name=n)[0] for n in tag_names])
            problem.testcases.all().delete()
            TestCase.objects.bulk_create(
                TestCase(problem=problem, order=i, data_sql=sql, is_sample=sample, note=note)
                for i, (sql, sample, note) in enumerate(COMPANY_TESTS, start=1)
            )
            action = "Tạo" if created else "Cập nhật"
            self.stdout.write(self.style.SUCCESS(f"{action}: {problem}"))

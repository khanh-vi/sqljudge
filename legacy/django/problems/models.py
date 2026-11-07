from django.core.exceptions import ValidationError
from django.db import models

import judge


class Tag(models.Model):
    name = models.CharField("Tên", max_length=50, unique=True)

    class Meta:
        ordering = ["name"]
        verbose_name = "Chủ đề"
        verbose_name_plural = "Chủ đề"

    def __str__(self):
        return self.name


class Problem(models.Model):
    class Kind(models.TextChoices):
        SELECT = judge.SELECT, "Truy vấn (SELECT)"
        MODIFY = judge.MODIFY, "Thay đổi dữ liệu (INSERT/UPDATE/DELETE)"

    class Difficulty(models.TextChoices):
        EASY = "easy", "Dễ"
        MEDIUM = "medium", "Trung bình"
        HARD = "hard", "Khó"

    class Dialect(models.TextChoices):
        SQLITE = "sqlite", "SQLite"

    code = models.SlugField("Mã bài", max_length=64, unique=True)
    title = models.CharField("Tên bài", max_length=200)
    statement = models.TextField("Đề bài (Markdown)")
    difficulty = models.CharField("Độ khó", max_length=10, choices=Difficulty.choices,
                                  default=Difficulty.EASY)
    tags = models.ManyToManyField(Tag, blank=True, verbose_name="Chủ đề")
    kind = models.CharField("Loại bài", max_length=10, choices=Kind.choices, default=Kind.SELECT)
    dialect = models.CharField("Hệ QTCSDL", max_length=10, choices=Dialect.choices,
                               default=Dialect.SQLITE)

    schema_sql = models.TextField("Schema (CREATE TABLE...)",
                                  help_text="Dùng chung cho mọi testcase.")
    solution_sql = models.TextField("Lời giải mẫu")
    check_sql = models.TextField(
        "Câu kiểm tra", blank=True,
        help_text="Chỉ cho bài thay đổi dữ liệu: câu SELECT lấy trạng thái cuối để so sánh.")
    order_matters = models.BooleanField("So sánh cả thứ tự dòng", default=False)
    float_precision = models.PositiveSmallIntegerField("Số chữ số thập phân khi so sánh", default=4)
    time_limit_ms = models.PositiveIntegerField("Giới hạn thời gian (ms)", default=2000)
    max_rows = models.PositiveIntegerField("Số dòng kết quả tối đa", default=10000)

    points = models.PositiveIntegerField("Điểm", default=100)
    is_public = models.BooleanField("Công khai", default=True)
    created_at = models.DateTimeField(auto_now_add=True)
    updated_at = models.DateTimeField(auto_now=True)

    class Meta:
        ordering = ["id"]
        verbose_name = "Bài tập"
        verbose_name_plural = "Bài tập"

    def __str__(self):
        return f"{self.code} – {self.title}"

    def clean(self):
        if self.kind == self.Kind.MODIFY and not self.check_sql.strip():
            raise ValidationError({"check_sql": "Bài thay đổi dữ liệu cần có câu kiểm tra."})

    def to_spec(self) -> judge.ProblemSpec:
        return judge.ProblemSpec(
            schema_sql=self.schema_sql,
            solution_sql=self.solution_sql,
            kind=self.kind,
            check_sql=self.check_sql,
            order_matters=self.order_matters,
            float_precision=self.float_precision,
            time_limit_ms=self.time_limit_ms,
            max_rows=self.max_rows,
        )


class TestCase(models.Model):
    problem = models.ForeignKey(Problem, on_delete=models.CASCADE, related_name="testcases")
    order = models.PositiveIntegerField("Thứ tự", default=0)
    data_sql = models.TextField("Dữ liệu (INSERT...)")
    is_sample = models.BooleanField("Test mẫu (hiện cho thí sinh)", default=False)
    note = models.CharField("Ghi chú cho người ra đề", max_length=200, blank=True)

    class Meta:
        ordering = ["order", "id"]
        verbose_name = "Testcase"
        verbose_name_plural = "Testcase"

    def __str__(self):
        return f"Test #{self.order} của {self.problem.code}"

    def to_spec(self) -> judge.TestSpec:
        return judge.TestSpec(id=self.pk, data_sql=self.data_sql, is_sample=self.is_sample)

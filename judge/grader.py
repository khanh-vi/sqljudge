"""Chấm một bài nộp trên toàn bộ testcase của một đề.

Module này không phụ thuộc Django: nhận vào ProblemSpec/TestSpec thuần Python,
nên có thể test độc lập và tách thành service riêng về sau.
"""

from dataclasses import asdict, dataclass, field

from . import verdicts as V
from .compare import compare
from .runner import (JudgeError, OutputLimitExceeded, QueryError, ResultSet,
                     Sandbox, TimeLimitExceeded)

SELECT = "select"
MODIFY = "modify"

MAX_DISPLAY_ROWS = 100
REFERENCE_TIME_LIMIT_MS = 10_000


@dataclass
class ProblemSpec:
    schema_sql: str
    solution_sql: str
    kind: str = SELECT
    check_sql: str = ""          # bài MODIFY: câu SELECT lấy trạng thái cuối để so sánh
    order_matters: bool = False
    float_precision: int = 4
    time_limit_ms: int = 2000
    max_rows: int = 10000


@dataclass
class TestSpec:
    id: int
    data_sql: str
    is_sample: bool = False


@dataclass
class TestResult:
    test_id: int
    is_sample: bool
    verdict: str
    time_ms: int = 0
    message: str = ""
    # Chỉ điền cho test mẫu (không lộ dữ liệu test ẩn):
    missing: list = field(default_factory=list)
    extra: list = field(default_factory=list)
    expected: dict | None = None
    actual: dict | None = None


@dataclass
class GradeResult:
    verdict: str
    passed: int
    total: int
    time_ms: int
    tests: list[TestResult]

    def to_dict(self) -> dict:
        return _json_safe(asdict(self))


def _json_safe(obj):
    if isinstance(obj, dict):
        return {k: _json_safe(v) for k, v in obj.items()}
    if isinstance(obj, (list, tuple)):
        return [_json_safe(v) for v in obj]
    if isinstance(obj, bytes):
        return obj.hex()
    return obj


def _table(rs: ResultSet) -> dict:
    return {"columns": rs.columns, "rows": rs.rows[:MAX_DISPLAY_ROWS],
            "total_rows": len(rs.rows)}


def _produce(sandbox: Sandbox, problem: ProblemSpec, sql: str) -> tuple[ResultSet, int]:
    if problem.kind == SELECT:
        return sandbox.query(sql)
    elapsed = sandbox.run_script(sql)
    try:
        result, _ = sandbox.query(problem.check_sql)
    except QueryError as e:
        # Ví dụ: bài nộp DROP mất bảng cần kiểm tra.
        raise QueryError(f"CSDL sau khi chạy bài nộp không hợp lệ: {e}") from None
    return result, elapsed


def grade_test(problem: ProblemSpec, test: TestSpec, code: str,
               include_tables: bool = False) -> TestResult:
    setup = f"{problem.schema_sql}\n{test.data_sql}"
    show = test.is_sample
    res = TestResult(test_id=test.id, is_sample=test.is_sample, verdict=V.ACCEPTED)

    try:
        with Sandbox(setup, REFERENCE_TIME_LIMIT_MS, problem.max_rows) as ref:
            expected, _ = _produce(ref, problem, problem.solution_sql)
    except Exception as e:  # lỗi ở đề bài / lời giải mẫu, không phải lỗi thí sinh
        res.verdict, res.message = V.INTERNAL_ERROR, f"Lời giải mẫu lỗi: {e}"
        return res

    try:
        with Sandbox(setup, problem.time_limit_ms, problem.max_rows) as user:
            actual, res.time_ms = _produce(user, problem, code)
    except TimeLimitExceeded as e:
        res.verdict, res.message, res.time_ms = V.TIME_LIMIT, str(e), problem.time_limit_ms
        return res
    except OutputLimitExceeded as e:
        res.verdict, res.message = V.OUTPUT_LIMIT, str(e)
        return res
    except JudgeError as e:
        res.verdict, res.message = V.RUNTIME_ERROR, str(e)
        return res

    cmp = compare(expected, actual, order_matters=problem.order_matters,
                  precision=problem.float_precision)
    if not cmp.ok:
        res.verdict = V.WRONG_ANSWER
        res.message = cmp.message if show else "Sai kết quả ở test ẩn"
        if show:
            res.missing, res.extra = cmp.missing, cmp.extra
    if include_tables and show:
        res.expected, res.actual = _table(expected), _table(actual)
    return res


def grade(problem: ProblemSpec, tests: list[TestSpec], code: str,
          include_tables: bool = False) -> GradeResult:
    if not tests:
        return GradeResult(V.INTERNAL_ERROR, 0, 0, 0, [
            TestResult(0, False, V.INTERNAL_ERROR, message="Đề chưa có testcase")])

    results = [grade_test(problem, t, code, include_tables) for t in tests]
    first_fail = next((r for r in results if r.verdict != V.ACCEPTED), None)
    return GradeResult(
        verdict=first_fail.verdict if first_fail else V.ACCEPTED,
        passed=sum(r.verdict == V.ACCEPTED for r in results),
        total=len(results),
        time_ms=max(r.time_ms for r in results),
        tests=results,
    )

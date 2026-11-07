"""So sánh bảng kết quả của bài nộp với bảng kết quả của lời giải mẫu."""

from collections import Counter
from dataclasses import dataclass, field

from .runner import ResultSet

MAX_DIFF_ROWS = 20


def normalize_value(v, precision: int):
    if v is None:
        return None
    if isinstance(v, bool):
        return int(v)
    if isinstance(v, float):
        r = round(v, precision)
        return int(r) if r.is_integer() else r  # 3.0 == 3, và -0.0 thành 0
    if isinstance(v, int):
        return v
    if isinstance(v, bytes):
        return v.hex()
    return str(v)


def normalize_rows(rows, precision: int) -> list[tuple]:
    return [tuple(normalize_value(v, precision) for v in row) for row in rows]


def _sort_key(row):
    # NULL < số < chuỗi; tránh lỗi so sánh None với int khi sắp xếp.
    key = []
    for v in row:
        if v is None:
            key.append((0, 0))
        elif isinstance(v, (int, float)):
            key.append((1, v))
        else:
            key.append((2, v))
    return key


@dataclass
class CompareResult:
    ok: bool
    message: str = ""
    missing: list = field(default_factory=list)  # dòng có trong đáp án nhưng bài nộp thiếu
    extra: list = field(default_factory=list)    # dòng bài nộp thừa ra


def compare(expected: ResultSet, actual: ResultSet, *, order_matters: bool,
            precision: int = 4, check_column_names: bool = False) -> CompareResult:
    if len(expected.columns) != len(actual.columns):
        return CompareResult(False, f"Sai số cột: cần {len(expected.columns)}, "
                                    f"bài nộp có {len(actual.columns)}")
    if check_column_names:
        exp_names = [c.lower() for c in expected.columns]
        act_names = [c.lower() for c in actual.columns]
        if exp_names != act_names:
            return CompareResult(False, f"Sai tên cột: cần {expected.columns}")

    exp = normalize_rows(expected.rows, precision)
    act = normalize_rows(actual.rows, precision)

    if order_matters and exp == act:
        return CompareResult(True)

    exp_count, act_count = Counter(exp), Counter(act)
    missing = sorted((exp_count - act_count).elements(), key=_sort_key)[:MAX_DIFF_ROWS]
    extra = sorted((act_count - exp_count).elements(), key=_sort_key)[:MAX_DIFF_ROWS]

    if exp_count == act_count:
        if not order_matters:
            return CompareResult(True)
        return CompareResult(False, "Đúng dữ liệu nhưng sai thứ tự dòng (kiểm tra ORDER BY)")

    msg = f"Sai kết quả: cần {len(exp)} dòng, bài nộp có {len(act)} dòng"
    return CompareResult(False, msg, missing, extra)

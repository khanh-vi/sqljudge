"""Chạy SQL trong một CSDL SQLite in-memory, cô lập cho từng testcase.

Mỗi Sandbox là một CSDL mới tinh, nên bài nộp không thể làm hỏng dữ liệu của
người khác. Các lớp bảo vệ:
  - authorizer chặn ATTACH/DETACH/PRAGMA và load_extension (không đọc/ghi file),
  - progress handler ngắt câu truy vấn khi quá thời gian,
  - giới hạn số dòng trả về.
Giới hạn RAM do container của judge worker đảm nhiệm (xem docker-compose.yml).
"""

import sqlite3
import time
from dataclasses import dataclass


class JudgeError(Exception):
    """Lỗi do bài nộp gây ra."""


class TimeLimitExceeded(JudgeError):
    pass


class OutputLimitExceeded(JudgeError):
    pass


class QueryError(JudgeError):
    pass


@dataclass
class ResultSet:
    columns: list[str]
    rows: list[tuple]


_SQLITE_FUNCTION = getattr(sqlite3, "SQLITE_FUNCTION", 31)
_DENIED_ACTIONS = {sqlite3.SQLITE_ATTACH, sqlite3.SQLITE_DETACH, sqlite3.SQLITE_PRAGMA}
_DENIED_FUNCTIONS = {"load_extension"}


def _authorizer(action, arg1, arg2, db_name, trigger):
    if action in _DENIED_ACTIONS:
        return sqlite3.SQLITE_DENY
    if action == _SQLITE_FUNCTION and arg2 and arg2.lower() in _DENIED_FUNCTIONS:
        return sqlite3.SQLITE_DENY
    return sqlite3.SQLITE_OK


class Sandbox:
    """Một CSDL SQLite in-memory đã nạp sẵn schema + dữ liệu của một testcase."""

    def __init__(self, setup_sql: str, time_limit_ms: int = 2000, max_rows: int = 10000):
        self.time_limit_ms = time_limit_ms
        self.max_rows = max_rows
        self.conn = sqlite3.connect(":memory:", isolation_level=None)
        self.conn.execute("PRAGMA foreign_keys = ON")
        # setup_sql do người ra đề viết (tin cậy) nên chạy trước khi bật authorizer.
        self.conn.executescript(setup_sql)
        self.conn.set_authorizer(_authorizer)
        self._timed_out = False

    def close(self):
        self.conn.close()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()

    def _arm_timer(self) -> float:
        start = time.perf_counter()
        deadline = start + self.time_limit_ms / 1000
        self._timed_out = False

        def handler():
            if time.perf_counter() > deadline:
                self._timed_out = True
                return 1  # khác 0 => SQLite ngắt câu lệnh
            return 0

        self.conn.set_progress_handler(handler, 1000)
        return start

    def _translate(self, exc: Exception) -> JudgeError:
        if self._timed_out:
            return TimeLimitExceeded(f"Vượt quá {self.time_limit_ms} ms")
        return QueryError(str(exc))

    def query(self, sql: str) -> tuple[ResultSet, int]:
        """Chạy MỘT câu SELECT. Trả về (bảng kết quả, thời gian ms)."""
        sql = sql.strip()
        if not sql:
            raise QueryError("Bài nộp trống")
        start = self._arm_timer()
        try:
            cur = self.conn.execute(sql)
            if cur.description is None:
                raise QueryError("Câu lệnh không trả về bảng kết quả (cần một câu SELECT)")
            rows = cur.fetchmany(self.max_rows + 1)
        except (sqlite3.Error, sqlite3.Warning) as e:
            raise self._translate(e) from None
        finally:
            self.conn.set_progress_handler(None, 0)
        if len(rows) > self.max_rows:
            raise OutputLimitExceeded(f"Kết quả có hơn {self.max_rows} dòng")
        columns = [d[0] for d in cur.description]
        return ResultSet(columns, rows), _elapsed_ms(start)

    def run_script(self, sql: str) -> int:
        """Chạy nhiều câu lệnh (INSERT/UPDATE/DELETE...). Trả về thời gian ms."""
        if not sql.strip():
            raise QueryError("Bài nộp trống")
        start = self._arm_timer()
        try:
            self.conn.executescript(sql)
        except (sqlite3.Error, sqlite3.Warning) as e:
            raise self._translate(e) from None
        finally:
            self.conn.set_progress_handler(None, 0)
        return _elapsed_ms(start)


def _elapsed_ms(start: float) -> int:
    return round((time.perf_counter() - start) * 1000)


def dump_tables(setup_sql: str, limit: int = 50) -> list[tuple[str, ResultSet]]:
    """Lấy nội dung các bảng (dùng để hiển thị dữ liệu mẫu trên trang đề)."""
    with Sandbox(setup_sql) as sb:
        names = [r[0] for r in sb.conn.execute(
            "SELECT name FROM sqlite_master WHERE type = 'table' "
            "AND name NOT LIKE 'sqlite_%' ORDER BY rowid"
        )]
        tables = []
        for name in names:
            cur = sb.conn.execute(f'SELECT * FROM "{name}" LIMIT {int(limit)}')
            tables.append((name, ResultSet([d[0] for d in cur.description], cur.fetchall())))
        return tables


@dataclass
class Column:
    name: str
    type: str
    pk: bool
    not_null: bool
    fk: str | None  # "bang.cot" nếu là khoá ngoại


def describe_schema(schema_sql: str) -> list[tuple[str, list[Column]]]:
    """Cấu trúc các bảng (tên, cột, kiểu, PK, FK) để vẽ sơ đồ trên trang đề.

    Chỉ chạy schema do người ra đề viết (tin cậy) nên dùng kết nối thường, không qua Sandbox
    (Sandbox chặn PRAGMA).
    """
    conn = sqlite3.connect(":memory:")
    try:
        conn.executescript(schema_sql)
        names = [r[0] for r in conn.execute(
            "SELECT name FROM sqlite_master WHERE type = 'table' "
            "AND name NOT LIKE 'sqlite_%' ORDER BY rowid")]
        result = []
        for name in names:
            fks = {row[3]: f"{row[2]}.{row[4] or 'id'}"
                   for row in conn.execute(f'PRAGMA foreign_key_list("{name}")')}
            cols = [Column(name=r[1], type=(r[2] or "").upper(), pk=bool(r[5]),
                           not_null=bool(r[3]) or bool(r[5]), fk=fks.get(r[1]))
                    for r in conn.execute(f'PRAGMA table_info("{name}")')]
            result.append((name, cols))
        return result
    finally:
        conn.close()

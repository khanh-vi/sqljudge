"""Kiểm tra ngân hàng đề trong problem-bank/ trên SQL Server của docker compose.

Với mỗi môi trường và mỗi bộ dữ liệu (công khai + từng bản vá trong hidden/), script dựng một
database tạm, chạy lời giải mẫu của mọi đề rồi chạy từng bài sai trong wrong/. Đề đạt khi:

* problem.toml hợp lệ và đủ file;
* lời giải mẫu chạy được trên mọi bộ dữ liệu;
* mỗi bài sai bị chấm sai trên ít nhất một bộ dữ liệu.

Luật so khớp giống bộ chấm (xem docs/dinh-dang-de.md): so theo vị trí cột, không phân biệt thứ
tự dòng trừ khi order = "exact", bỏ khoảng trắng cuối chuỗi, so số với sai số float_epsilon.

Cách chạy (cần stack đang chạy: docker compose -f deploy/docker-compose.yml up -d):

    python scripts/check_problem_bank.py                 # mọi đề
    python scripts/check_problem_bank.py qlbh-01-...     # một vài đề
"""

from __future__ import annotations

import subprocess
import sys
import tomllib
from dataclasses import dataclass, field
from decimal import Decimal, InvalidOperation
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
BANK = ROOT / "problem-bank"
COMPOSE = ["docker", "compose", "-f", str(ROOT / "deploy" / "docker-compose.yml")]
CHECK_DB = "pb_check"
SEP = "\x1f"
SESSION_PREFIX = "SET NOCOUNT ON;\nSET DATEFORMAT dmy;\n"

DIFFICULTIES = {"easy", "medium", "hard"}
MODES = {"query", "dml"}
ORDERS = {"any", "exact"}
COLUMN_NAMES = {"ignore", "match"}
PROBLEM_KEYS = {"code", "title", "environment", "difficulty", "mode", "tags", "source", "judge"}
JUDGE_KEYS = {"order", "column_names", "float_epsilon", "time_limit_ms", "check_query", "forbidden"}


@dataclass
class Environment:
    slug: str
    path: Path
    datasets: list[tuple[str, Path | None]]  # (tên, bản vá); bộ công khai có bản vá None


@dataclass
class Problem:
    slug: str
    path: Path
    meta: dict
    judge: dict
    solution: str
    wrong: dict[str, str]
    errors: list[str] = field(default_factory=list)


class SqlError(Exception):
    pass


def run_sql(database: str, script: str) -> str:
    cmd = COMPOSE + [
        "exec", "-T", "mssql", "bash", "-c",
        '/opt/mssql-tools18/bin/sqlcmd -C -S localhost -U sa -P "$MSSQL_SA_PASSWORD" '
        '-d "$1" -b -I -W -w 65535 -s "$2"',
        "_", database, SEP,
    ]
    proc = subprocess.run(cmd, input=script.encode("utf-8"), capture_output=True)
    out = proc.stdout.decode("utf-8", "replace")
    if proc.returncode != 0:
        err = (out + proc.stderr.decode("utf-8", "replace")).strip()
        raise SqlError(err.splitlines()[-1] if err else f"sqlcmd exit {proc.returncode}")
    return out


def last_result_set(output: str) -> tuple[list[str], list[tuple[str, ...]]]:
    """Lấy result set cuối trong output của sqlcmd (dòng tên cột, dòng gạch, các dòng dữ liệu)."""
    lines = output.replace("\r", "").split("\n")
    header_index = None
    for i in range(len(lines) - 1):
        dashes = lines[i + 1].split(SEP)
        if dashes and all(part and set(part) == {"-"} for part in dashes):
            if len(lines[i].split(SEP)) == len(dashes):
                header_index = i
    if header_index is None:
        raise SqlError("Câu lệnh không trả về bảng kết quả")
    columns = lines[header_index].split(SEP)
    rows = []
    for line in lines[header_index + 2:]:
        if line == "":
            break
        rows.append(tuple(line.split(SEP)))
    return columns, rows


def normalize_cell(value: str, epsilon: float) -> str:
    value = value.rstrip()
    try:
        number = Decimal(value)
    except InvalidOperation:
        return value
    if not number.is_finite():
        return value
    steps = (number / Decimal(str(epsilon))).to_integral_value()
    return f"num:{steps}"


def canonical(result, judge: dict):
    columns, rows = result
    epsilon = judge["float_epsilon"]
    norm_rows = [tuple(normalize_cell(cell, epsilon) for cell in row) for row in rows]
    if judge["order"] == "any":
        norm_rows.sort()
    names = [c.lower() for c in columns] if judge["column_names"] == "match" else len(columns)
    return names, norm_rows


def execute(problem: Problem, sql: str):
    body = sql.strip().rstrip(";")
    if problem.meta["mode"] == "dml":
        script = (
            SESSION_PREFIX + "BEGIN TRANSACTION;\n" + body + "\n;\n"
            + problem.judge["check_query"] + "\n;\nROLLBACK TRANSACTION;\n"
        )
    else:
        script = SESSION_PREFIX + body + "\n"
    return last_result_set(run_sql(CHECK_DB, script))


def load_environments() -> dict[str, Environment]:
    envs = {}
    for path in sorted((BANK / "environments").iterdir()):
        if not path.is_dir():
            continue
        for name in ("environment.toml", "schema.sql", "data.sql"):
            if not (path / name).is_file():
                sys.exit(f"Môi trường {path.name} thiếu {name}")
        hidden = sorted((path / "hidden").glob("*.sql")) if (path / "hidden").is_dir() else []
        datasets = [("cong-khai", None)] + [(p.stem, p) for p in hidden]
        envs[path.name] = Environment(path.name, path, datasets)
    return envs


def load_problem(path: Path, envs: dict[str, Environment]) -> Problem:
    errors = []
    meta, judge = {}, {}
    toml_path = path / "problem.toml"
    if not toml_path.is_file():
        errors.append("thiếu problem.toml")
    else:
        try:
            meta = tomllib.loads(toml_path.read_text(encoding="utf-8"))
        except tomllib.TOMLDecodeError as exc:
            errors.append(f"problem.toml sai cú pháp: {exc}")
    for key in sorted(set(meta) - PROBLEM_KEYS):
        errors.append(f"khóa lạ trong problem.toml: {key}")
    for key in ("code", "title", "environment", "difficulty", "mode"):
        if key not in meta:
            errors.append(f"thiếu khóa {key}")
    if meta.get("difficulty") not in DIFFICULTIES | {None}:
        errors.append(f"difficulty phải là một trong {sorted(DIFFICULTIES)}")
    if meta.get("mode") not in MODES | {None}:
        errors.append(f"mode phải là một trong {sorted(MODES)}")
    if "environment" in meta and meta["environment"] not in envs:
        errors.append(f"không có môi trường {meta['environment']}")

    judge = {"order": "any", "column_names": "ignore", "float_epsilon": 1e-6, "time_limit_ms": 2000}
    judge.update(meta.get("judge", {}))
    for key in sorted(set(judge) - JUDGE_KEYS):
        errors.append(f"khóa lạ trong [judge]: {key}")
    if judge["order"] not in ORDERS:
        errors.append(f"judge.order phải là một trong {sorted(ORDERS)}")
    if judge["column_names"] not in COLUMN_NAMES:
        errors.append(f"judge.column_names phải là một trong {sorted(COLUMN_NAMES)}")
    if meta.get("mode") == "dml" and not judge.get("check_query"):
        errors.append('mode = "dml" cần judge.check_query')
    if meta.get("mode") == "query" and "check_query" in judge:
        errors.append('check_query chỉ dùng cho mode = "dml"')

    for name in ("statement.md", "solution.sql"):
        if not (path / name).is_file():
            errors.append(f"thiếu {name}")
    solution = (path / "solution.sql").read_text(encoding="utf-8") if (path / "solution.sql").is_file() else ""
    if any(line.strip().upper() == "GO" for line in solution.splitlines()):
        errors.append("solution.sql chỉ được có một câu lệnh, không dùng GO")
    wrong = {p.name: p.read_text(encoding="utf-8") for p in sorted((path / "wrong").glob("*.sql"))} if (path / "wrong").is_dir() else {}
    if not wrong:
        errors.append("cần ít nhất một bài sai trong wrong/")
    return Problem(path.name, path, meta, judge, solution, wrong, errors)


def setup_dataset(env: Environment, patch: Path | None) -> None:
    run_sql("master", (
        f"IF DB_ID('{CHECK_DB}') IS NOT NULL BEGIN "
        f"ALTER DATABASE [{CHECK_DB}] SET SINGLE_USER WITH ROLLBACK IMMEDIATE; "
        f"DROP DATABASE [{CHECK_DB}]; END;\nCREATE DATABASE [{CHECK_DB}];\n"
    ))
    parts = [env.path / "schema.sql", env.path / "data.sql"]
    if patch is not None:
        parts.append(patch)
    if (env.path / "constraints.sql").is_file():
        parts.append(env.path / "constraints.sql")
    for part in parts:
        try:
            run_sql(CHECK_DB, SESSION_PREFIX + "GO\n" + part.read_text(encoding="utf-8") + "\nGO\n")
        except SqlError as exc:
            raise SqlError(f"{part.relative_to(BANK)}: {exc}") from exc


def main(selected: list[str]) -> int:
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    envs = load_environments()
    paths = sorted(p for p in (BANK / "problems").iterdir() if p.is_dir())
    if selected:
        paths = [p for p in paths if p.name in selected]
        missing = set(selected) - {p.name for p in paths}
        if missing:
            sys.exit(f"Không có đề: {', '.join(sorted(missing))}")
    problems = [load_problem(p, envs) for p in paths]

    codes: dict[str, str] = {}
    for problem in problems:
        code = problem.meta.get("code")
        if code in codes:
            problem.errors.append(f"code {code} trùng với {codes[code]}")
        codes.setdefault(code, problem.slug)

    # kết quả[slug][bộ dữ liệu] = (lời giải, {bài sai: kết quả hoặc lỗi})
    results: dict[str, dict[str, tuple]] = {p.slug: {} for p in problems}
    for env in envs.values():
        env_problems = [p for p in problems if not p.errors and p.meta["environment"] == env.slug]
        if not env_problems:
            continue
        for dataset, patch in env.datasets:
            print(f"Dựng {env.slug}/{dataset}...", flush=True)
            try:
                setup_dataset(env, patch)
            except SqlError as exc:
                print(f"  LỖI dựng dữ liệu: {exc}")
                return 1
            for problem in env_problems:
                try:
                    expected = execute(problem, problem.solution)
                except SqlError as exc:
                    expected = exc
                outcomes = {}
                for name, sql in problem.wrong.items():
                    try:
                        outcomes[name] = execute(problem, sql)
                    except SqlError as exc:
                        outcomes[name] = exc
                results[problem.slug][dataset] = (expected, outcomes)

    failed = False
    print()
    for problem in problems:
        print(f"{problem.slug}  [{problem.meta.get('code', '?')}]")
        if problem.errors:
            failed = True
            for error in problem.errors:
                print(f"  LỖI  {error}")
            continue
        per_dataset = results[problem.slug]
        summary = []
        broken = False
        for dataset, (expected, _) in per_dataset.items():
            if isinstance(expected, SqlError):
                broken = True
                print(f"  LỖI  lời giải mẫu chạy lỗi trên {dataset}: {expected}")
            else:
                summary.append(f"{dataset}: {len(expected[1])} dòng")
        if broken:
            failed = True
            continue
        print(f"  lời giải  {' | '.join(summary)}")

        canon = {d: canonical(r[0], problem.judge) for d, r in per_dataset.items()}
        public = canon["cong-khai"]
        if not public[1]:
            print("  CẢNH BÁO  lời giải ra 0 dòng trên dữ liệu công khai")
        hidden = [d for d in canon if d != "cong-khai"]
        if hidden and all(canon[d] == public for d in hidden):
            print("  CẢNH BÁO  mọi bộ ẩn cho cùng kết quả với bộ công khai: bộ ẩn chưa kiểm tra được đề này")

        for name in problem.wrong:
            caught = []
            for dataset, (_, outcomes) in per_dataset.items():
                outcome = outcomes[name]
                if isinstance(outcome, SqlError) or canonical(outcome, problem.judge) != canon[dataset]:
                    caught.append(dataset)
            if caught:
                print(f"  ok   wrong/{name}: bị bắt ở {', '.join(caught)}")
            else:
                failed = True
                print(f"  LỖI  wrong/{name}: được chấm ĐÚNG trên mọi bộ dữ liệu (bẫy chưa bắt được)")

    print()
    print("Có đề chưa đạt." if failed else f"Tất cả {len(problems)} đề đạt.")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

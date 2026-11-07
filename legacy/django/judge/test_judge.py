"""Test cho judge core. Chạy: python -m unittest judge.test_judge"""

import unittest

from . import verdicts as V
from .grader import MODIFY, ProblemSpec, TestSpec, grade
from .runner import describe_schema, dump_tables

SCHEMA = """
CREATE TABLE departments (id INTEGER PRIMARY KEY, name TEXT NOT NULL);
CREATE TABLE employees (
    id INTEGER PRIMARY KEY, name TEXT NOT NULL,
    department_id INTEGER REFERENCES departments(id), salary REAL NOT NULL
);
"""

SAMPLE = TestSpec(1, """
INSERT INTO departments VALUES (1, 'IT'), (2, 'HR');
INSERT INTO employees VALUES (1, 'An', 1, 12), (2, 'Binh', 1, 8), (3, 'Chi', 2, 15);
""", is_sample=True)

# Test ẩn: có phòng ban không có nhân viên, có nhân viên chưa có phòng (NULL).
HIDDEN = TestSpec(2, """
INSERT INTO departments VALUES (1, 'IT'), (2, 'HR'), (3, 'Sales');
INSERT INTO employees VALUES (1, 'Dung', 1, 20), (2, 'Em', NULL, 9), (3, 'Giang', 1, 11);
""")

TESTS = [SAMPLE, HIDDEN]


def spec(solution, **kw):
    return ProblemSpec(schema_sql=SCHEMA, solution_sql=solution, **kw)


class SelectProblemTests(unittest.TestCase):
    def test_correct_answer_is_accepted(self):
        p = spec("SELECT name FROM employees WHERE salary > 10")
        r = grade(p, TESTS, "select NAME from employees where salary >= 10.5;")
        self.assertEqual(r.verdict, V.ACCEPTED)
        self.assertEqual((r.passed, r.total), (2, 2))

    def test_hardcoded_answer_fails_hidden_test(self):
        p = spec("SELECT name FROM employees WHERE salary > 10")
        r = grade(p, TESTS, "SELECT 'An' UNION ALL SELECT 'Chi'")
        self.assertEqual(r.verdict, V.WRONG_ANSWER)
        self.assertEqual([t.verdict for t in r.tests], [V.ACCEPTED, V.WRONG_ANSWER])
        self.assertEqual(r.tests[1].missing, [])  # không lộ dữ liệu test ẩn

    def test_inner_join_instead_of_left_join_is_wrong(self):
        p = spec("SELECT d.name, COUNT(e.id) FROM departments d "
                 "LEFT JOIN employees e ON e.department_id = d.id GROUP BY d.id")
        r = grade(p, TESTS, "SELECT d.name, COUNT(*) FROM departments d "
                            "JOIN employees e ON e.department_id = d.id GROUP BY d.id")
        self.assertEqual(r.verdict, V.WRONG_ANSWER)

    def test_order_matters(self):
        p = spec("SELECT name FROM employees ORDER BY salary DESC", order_matters=True)
        r = grade(p, [SAMPLE], "SELECT name FROM employees ORDER BY salary")
        self.assertEqual(r.verdict, V.WRONG_ANSWER)
        self.assertIn("thứ tự", r.tests[0].message)

    def test_order_ignored_by_default(self):
        p = spec("SELECT name FROM employees ORDER BY salary DESC")
        r = grade(p, TESTS, "SELECT name FROM employees ORDER BY salary")
        self.assertEqual(r.verdict, V.ACCEPTED)

    def test_float_tolerance(self):
        p = spec("SELECT AVG(salary) FROM employees")
        r = grade(p, TESTS, "SELECT SUM(salary) * 1.0 / COUNT(*) + 0.000001 FROM employees")
        self.assertEqual(r.verdict, V.ACCEPTED)

    def test_wrong_column_count(self):
        p = spec("SELECT name FROM employees")
        r = grade(p, [SAMPLE], "SELECT id, name FROM employees")
        self.assertEqual(r.verdict, V.WRONG_ANSWER)
        self.assertIn("số cột", r.tests[0].message)

    def test_diff_on_sample(self):
        p = spec("SELECT name FROM employees")
        r = grade(p, [SAMPLE], "SELECT name FROM employees WHERE id < 3 UNION ALL SELECT 'X'")
        self.assertEqual(r.tests[0].missing, [("Chi",)])
        self.assertEqual(r.tests[0].extra, [("X",)])

    def test_nulls_compare_correctly(self):
        p = spec("SELECT department_id FROM employees")
        r = grade(p, [HIDDEN], "SELECT department_id FROM employees ORDER BY id DESC")
        self.assertEqual(r.verdict, V.ACCEPTED)

    def test_syntax_error(self):
        r = grade(spec("SELECT 1"), [SAMPLE], "SELEC name FROM employees")
        self.assertEqual(r.verdict, V.RUNTIME_ERROR)

    def test_multiple_statements_rejected(self):
        r = grade(spec("SELECT 1"), [SAMPLE], "DELETE FROM employees; SELECT 1")
        self.assertEqual(r.verdict, V.RUNTIME_ERROR)

    def test_empty_submission(self):
        r = grade(spec("SELECT 1"), [SAMPLE], "   ")
        self.assertEqual(r.verdict, V.RUNTIME_ERROR)

    def test_time_limit(self):
        p = spec("SELECT 1", time_limit_ms=200)
        r = grade(p, [SAMPLE], "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) "
                               "SELECT COUNT(*) FROM c")
        self.assertEqual(r.verdict, V.TIME_LIMIT)

    def test_output_limit(self):
        p = spec("SELECT 1", max_rows=100)
        r = grade(p, [SAMPLE], "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 "
                               "FROM c WHERE x < 1000) SELECT x FROM c")
        self.assertEqual(r.verdict, V.OUTPUT_LIMIT)

    def test_attach_and_pragma_are_blocked(self):
        for sql in ["ATTACH DATABASE 'x.db' AS x", "PRAGMA table_info(employees)",
                    "SELECT load_extension('evil')"]:
            r = grade(spec("SELECT 1"), [SAMPLE], sql)
            self.assertEqual(r.verdict, V.RUNTIME_ERROR, sql)

    def test_broken_reference_solution_is_internal_error(self):
        r = grade(spec("SELECT nope FROM employees"), [SAMPLE], "SELECT 1")
        self.assertEqual(r.verdict, V.INTERNAL_ERROR)

    def test_no_tests(self):
        self.assertEqual(grade(spec("SELECT 1"), [], "SELECT 1").verdict, V.INTERNAL_ERROR)

    def test_tables_included_for_run(self):
        p = spec("SELECT name FROM employees")
        r = grade(p, [SAMPLE], "SELECT name FROM employees", include_tables=True)
        self.assertEqual(r.tests[0].actual["columns"], ["name"])
        self.assertEqual(r.to_dict()["tests"][0]["expected"]["total_rows"], 3)


class ModifyProblemTests(unittest.TestCase):
    def setUp(self):
        self.p = spec(
            "UPDATE employees SET salary = salary * 1.1 WHERE department_id = 1",
            kind=MODIFY, check_sql="SELECT id, salary FROM employees ORDER BY id",
            order_matters=True,
        )

    def test_correct_update(self):
        code = ("UPDATE employees SET salary = salary + salary * 0.1 "
                "WHERE department_id IN (SELECT id FROM departments WHERE name = 'IT');")
        self.assertEqual(grade(self.p, TESTS, code).verdict, V.ACCEPTED)

    def test_wrong_update(self):
        code = "UPDATE employees SET salary = salary * 1.1"
        self.assertEqual(grade(self.p, TESTS, code).verdict, V.WRONG_ANSWER)

    def test_dropping_table_is_runtime_error(self):
        self.assertEqual(grade(self.p, TESTS, "DROP TABLE employees").verdict, V.RUNTIME_ERROR)


class DescribeSchemaTests(unittest.TestCase):
    def test_columns_keys_and_foreign_keys(self):
        tables = dict(describe_schema(SCHEMA))
        self.assertEqual(list(tables), ["departments", "employees"])
        emp = {c.name: c for c in tables["employees"]}
        self.assertTrue(emp["id"].pk)
        self.assertEqual(emp["department_id"].fk, "departments.id")
        self.assertEqual(emp["salary"].type, "REAL")
        self.assertTrue(emp["name"].not_null)


class DumpTablesTests(unittest.TestCase):
    def test_dump(self):
        tables = dump_tables(SCHEMA + SAMPLE.data_sql)
        self.assertEqual([name for name, _ in tables], ["departments", "employees"])
        self.assertEqual(len(tables[1][1].rows), 3)


if __name__ == "__main__":
    unittest.main()

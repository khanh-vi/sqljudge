"""Bộ đề mẫu, nạp bằng: python manage.py seed_problems"""

COMPANY_SCHEMA = """\
CREATE TABLE departments (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL
);
CREATE TABLE employees (
    id            INTEGER PRIMARY KEY,
    name          TEXT NOT NULL,
    department_id INTEGER REFERENCES departments(id),
    salary        INTEGER NOT NULL  -- đơn vị: nghìn đồng
);
"""

COMPANY_TESTS = [
    # (data_sql, is_sample, ghi chú)
    ("""\
INSERT INTO departments VALUES (1, 'IT'), (2, 'Kế toán'), (3, 'Nhân sự');
INSERT INTO employees VALUES
    (1, 'Nguyễn Văn An',  1, 15000),
    (2, 'Trần Thị Bình',  1,  9000),
    (3, 'Lê Văn Cường',   2, 12000),
    (4, 'Phạm Thị Dung',  3,  8000);
""", True, "Test mẫu"),
    ("""\
INSERT INTO departments VALUES (1, 'IT'), (2, 'Kế toán'), (3, 'Marketing'), (4, 'Pháp chế');
INSERT INTO employees VALUES
    (1, 'Hoàng Văn Em',   1, 10000),
    (2, 'Vũ Thị Giang',   1, 25000),
    (3, 'Đỗ Văn Hùng',    NULL, 11000),
    (4, 'Bùi Thị Lan',    2, 10001),
    (5, 'Ngô Văn Minh',   2, 25000);
""", False, "Lương đúng bằng 10000, lương trùng nhau, nhân viên chưa có phòng, phòng rỗng"),
    ("""\
INSERT INTO departments VALUES (1, 'IT'), (2, 'Kho');
""", False, "Không có nhân viên nào"),
    ("""\
INSERT INTO departments VALUES (1, 'Kho'), (2, 'Kế toán'), (7, 'IT');
INSERT INTO employees VALUES
    (1, 'Trịnh Văn Nam',  1, 10500),
    (2, 'Lý Thị Oanh',    7, 30000),
    (3, 'Mai Văn Phúc',   7, 10000),
    (4, 'Cao Thị Quỳnh',  2,  9500);
""", False, "Phòng IT không có id = 1 (chặn lời giải viết cứng id)"),
]

PROBLEMS = [
    {
        "code": "nhan-vien-luong-cao",
        "title": "Nhân viên lương cao",
        "difficulty": "easy",
        "kind": "select",
        "tags": ["SELECT", "WHERE", "ORDER BY"],
        "order_matters": True,
        "statement": """\
Cho bảng `employees` lưu thông tin nhân viên của một công ty.

Hãy liệt kê **tên** và **lương** của những nhân viên có lương **lớn hơn 10000**,
sắp xếp theo lương **giảm dần**. Nếu lương bằng nhau, sắp xếp theo tên tăng dần.

| Cột | Ý nghĩa |
|---|---|
| `name` | Tên nhân viên |
| `salary` | Lương |
""",
        "solution_sql": "SELECT name, salary FROM employees WHERE salary > 10000 "
                        "ORDER BY salary DESC, name ASC",
    },
    {
        "code": "so-nhan-vien-moi-phong",
        "title": "Số nhân viên mỗi phòng ban",
        "difficulty": "medium",
        "kind": "select",
        "tags": ["JOIN", "GROUP BY"],
        "order_matters": False,
        "statement": """\
Với **mỗi phòng ban**, hãy cho biết tên phòng ban và số nhân viên thuộc phòng đó.

Phòng ban không có nhân viên nào vẫn phải xuất hiện với số nhân viên là `0`.

Kết quả gồm 2 cột: tên phòng ban, số nhân viên. Thứ tự dòng không quan trọng.
""",
        "solution_sql": "SELECT d.name, COUNT(e.id) FROM departments d "
                        "LEFT JOIN employees e ON e.department_id = d.id GROUP BY d.id",
    },
    {
        "code": "tang-luong-phong-it",
        "title": "Tăng lương phòng IT",
        "difficulty": "easy",
        "kind": "modify",
        "tags": ["UPDATE", "Subquery"],
        "order_matters": True,
        "statement": """\
Công ty quyết định **tăng 10% lương** cho tất cả nhân viên thuộc phòng ban có tên `'IT'`.

Hãy viết câu lệnh `UPDATE` thực hiện việc này. Lưu ý: không được giả định `id` của phòng IT.
""",
        "solution_sql": "UPDATE employees SET salary = salary * 1.1 WHERE department_id = "
                        "(SELECT id FROM departments WHERE name = 'IT')",
        "check_sql": "SELECT id, name, department_id, salary FROM employees ORDER BY id",
    },
]

/**
 * Fulgor (輝煌) Problems Fixture
 * Comprehensive multi-dialect SQL problems covering all skill tags:
 * JOIN, GROUP BY / HAVING, Window Functions, CTE, Relational Division, DML Mutation
 */

import { Problem } from '../types/fulgor';

export const mockTags = [
  { id: 1, slug: 'basic-select', name: 'Basic SELECT', color_hex: '#3B82F6' },
  { id: 2, slug: 'join', name: 'Multi-Table JOIN', color_hex: '#10B981' },
  { id: 3, slug: 'aggregate', name: 'GROUP BY & HAVING', color_hex: '#F59E0B' },
  { id: 4, slug: 'window-fn', name: 'Window Functions', color_hex: '#8B5CF6' },
  { id: 5, slug: 'cte', name: 'Common Table Expressions', color_hex: '#EC4899' },
  { id: 6, slug: 'division', name: 'Relational Division', color_hex: '#EF4444' },
  { id: 7, slug: 'subquery', name: 'Correlated Subquery', color_hex: '#6366F1' },
  { id: 8, slug: 'dml-mutation', name: 'DML Mutation', color_hex: '#14B8A6' },
];

export const mockProblems: Problem[] = [
  {
    id: 1,
    code: 'QLGV01',
    slug: 'student-highest-gpa-by-class',
    title: 'Top Student by GPA in Each Class',
    environment_slug: 'quan-ly-giao-vu',
    difficulty: 'medium',
    mode: 'query_only',
    strict_order: true,
    case_sensitive_cols: false,
    time_limit_ms: 2000,
    allowed_tables: ['HOCVIEN', 'LOP', 'KETQUATHI'],
    forbidden_ast_keywords: ['TOP', 'LIMIT'],
    tags: [mockTags[1], mockTags[2], mockTags[3]],
    accepted_count: 1420,
    submission_count: 2890,
    is_solved: true,
    statement_md: `### Problem Description
Find the student with the highest average score (DIEM) across all exams in each class (\`MALOP\`).

### Requirements:
1. Output columns: \`MALOP\`, \`MAHV\`, \`HOTEN\`, \`DIEM_TB\`.
2. Format \`DIEM_TB\` rounded to 2 decimal places.
3. If multiple students tie for the highest average score in a class, return all of them.
4. **Ordering:** Sort results ascending by \`MALOP\`, then ascending by \`MAHV\`.

### Constraints:
- Use only \`HOCVIEN\`, \`LOP\`, and \`KETQUATHI\` tables.
- Window functions (\`RANK()\` or \`DENSE_RANK()\`) are recommended.
- \`TOP\` and \`LIMIT\` are strictly prohibited.`,
    hint_md: 'Calculate average exam scores grouped by student, then use `DENSE_RANK() OVER (PARTITION BY MALOP ORDER BY AVG(DIEM) DESC)` to pick rank 1.',
    editorial_md: `Use a CTE to pre-aggregate averages and assign ranks:
\`\`\`sql
WITH RankedStudents AS (
    SELECT 
        hv.MALOP,
        hv.MAHV,
        CONCAT(hv.HO, ' ', hv.TEN) AS HOTEN,
        ROUND(AVG(kq.DIEM), 2) AS DIEM_TB,
        DENSE_RANK() OVER (PARTITION BY hv.MALOP ORDER BY AVG(kq.DIEM) DESC) as rnk
    FROM HOCVIEN hv
    JOIN KETQUATHI kq ON hv.MAHV = kq.MAHV
    GROUP BY hv.MALOP, hv.MAHV, hv.HO, hv.TEN
)
SELECT MALOP, MAHV, HOTEN, DIEM_TB
FROM RankedStudents
WHERE rnk = 1
ORDER BY MALOP ASC, MAHV ASC;
\`\`\``,
    starter_queries: {
      mssql: `-- T-SQL Solution for QLGV01
SELECT 
    -- Write your query here
FROM HOCVIEN hv
ORDER BY MALOP ASC, MAHV ASC;`,
      postgres: `-- PostgreSQL Solution for QLGV01
SELECT 
    -- Write your query here
ORDER BY MALOP ASC, MAHV ASC;`,
      mysql: `-- MySQL Solution for QLGV01
SELECT 
    -- Write your query here
ORDER BY MALOP ASC, MAHV ASC;`,
      sqlite: `-- SQLite Solution for QLGV01
SELECT 
    -- Write your query here
ORDER BY MALOP ASC, MAHV ASC;`,
    },
  },
  {
    id: 2,
    code: 'QLGV02',
    slug: 'teachers-all-subjects-division',
    title: 'Instructors Teaching Every Subject in Department',
    environment_slug: 'quan-ly-giao-vu',
    difficulty: 'hard',
    mode: 'query_only',
    strict_order: true,
    case_sensitive_cols: false,
    time_limit_ms: 2500,
    allowed_tables: ['GIAOVIEN', 'MONHOC', 'GIANGDAY'],
    forbidden_ast_keywords: [],
    tags: [mockTags[5], mockTags[1]],
    accepted_count: 520,
    submission_count: 1780,
    is_solved: false,
    statement_md: `### Problem Description
Find all instructors (\`MAGV\`, \`HOTEN\`) who have taught **every single subject** (\`MAMH\`) managed by the 'HTTT' (Information Systems) department.

### Requirements:
1. Columns: \`MAGV\`, \`HOTEN\`.
2. This is a classic **Relational Division** problem ($R \\div S$).
3. **Ordering:** Sort ascending by \`MAGV\`.`,
    hint_md: 'Use `NOT EXISTS` twice (double negative: There is no subject of HTTT that this instructor has NOT taught), or use `GROUP BY MAGV HAVING COUNT(DISTINCT MAMH) = (SELECT COUNT(*) FROM MONHOC WHERE MAKHOA = \'HTTT\')`.',
    editorial_md: `Using GROUP BY & HAVING:
\`\`\`sql
SELECT gv.MAGV, gv.HOTEN
FROM GIAOVIEN gv
JOIN GIANGDAY gd ON gv.MAGV = gd.MAGV
JOIN MONHOC mh ON gd.MAMH = mh.MAMH
WHERE mh.MAKHOA = 'HTTT'
GROUP BY gv.MAGV, gv.HOTEN
HAVING COUNT(DISTINCT gd.MAMH) = (
    SELECT COUNT(*) FROM MONHOC WHERE MAKHOA = 'HTTT'
)
ORDER BY gv.MAGV ASC;
\`\`\``,
    starter_queries: {
      mssql: `SELECT gv.MAGV, gv.HOTEN
FROM GIAOVIEN gv
-- Complete query
ORDER BY gv.MAGV ASC;`,
      postgres: `SELECT gv.MAGV, gv.HOTEN
FROM GIAOVIEN gv
ORDER BY gv.MAGV ASC;`,
      mysql: `SELECT gv.MAGV, gv.HOTEN
FROM GIAOVIEN gv
ORDER BY gv.MAGV ASC;`,
      sqlite: `SELECT gv.MAGV, gv.HOTEN
FROM GIAOVIEN gv
ORDER BY gv.MAGV ASC;`,
    },
  },
  {
    id: 3,
    code: 'NW01',
    slug: 'top-10-spending-customers-cte',
    title: 'Top 10 High-Value Customers (Northwind)',
    environment_slug: 'northwind',
    difficulty: 'easy',
    mode: 'query_only',
    strict_order: true,
    case_sensitive_cols: false,
    time_limit_ms: 1500,
    allowed_tables: ['Customers', 'Orders', 'OrderDetails'],
    forbidden_ast_keywords: [],
    tags: [mockTags[1], mockTags[2], mockTags[0]],
    accepted_count: 3100,
    submission_count: 4200,
    is_solved: true,
    statement_md: `### Problem Description
Calculate the total spending amount for each customer across all orders (taking item quantity, unit price, and discount into account: $\\text{Total} = \\sum (UnitPrice \\times Quantity \\times (1 - Discount))$).

### Requirements:
1. Columns: \`CustomerID\`, \`CompanyName\`, \`TotalSpent\`.
2. Round \`TotalSpent\` to 2 decimal places.
3. Return only the top 10 customers with the highest spending.
4. **Ordering:** Sort descending by \`TotalSpent\`, then ascending by \`CustomerID\`.`,
    hint_md: 'Join Customers -> Orders -> OrderDetails, aggregate with `SUM(UnitPrice * Quantity * (1 - Discount))` and limit to 10.',
    editorial_md: `\`\`\`sql
SELECT 
    c.CustomerID,
    c.CompanyName,
    ROUND(SUM(od.UnitPrice * od.Quantity * (1.0 - od.Discount)), 2) AS TotalSpent
FROM Customers c
JOIN Orders o ON c.CustomerID = o.CustomerID
JOIN OrderDetails od ON o.OrderID = od.OrderID
GROUP BY c.CustomerID, c.CompanyName
ORDER BY TotalSpent DESC, c.CustomerID ASC
LIMIT 10;
\`\`\``,
    starter_queries: {
      mssql: `SELECT TOP 10
    c.CustomerID,
    c.CompanyName,
    ROUND(SUM(od.UnitPrice * od.Quantity * (1.0 - od.Discount)), 2) AS TotalSpent
FROM Customers c
JOIN Orders o ON c.CustomerID = o.CustomerID
JOIN OrderDetails od ON o.OrderID = od.OrderID
GROUP BY c.CustomerID, c.CompanyName
ORDER BY TotalSpent DESC, c.CustomerID ASC;`,
      postgres: `SELECT 
    c.CustomerID,
    c.CompanyName,
    ROUND(SUM(od.UnitPrice * od.Quantity * (1.0 - od.Discount))::numeric, 2) AS TotalSpent
FROM Customers c
JOIN Orders o ON c.CustomerID = o.CustomerID
JOIN OrderDetails od ON o.OrderID = od.OrderID
GROUP BY c.CustomerID, c.CompanyName
ORDER BY TotalSpent DESC, c.CustomerID ASC
LIMIT 10;`,
      mysql: `SELECT 
    c.CustomerID,
    c.CompanyName,
    ROUND(SUM(od.UnitPrice * od.Quantity * (1.0 - od.Discount)), 2) AS TotalSpent
FROM Customers c
JOIN Orders o ON c.CustomerID = o.CustomerID
JOIN OrderDetails od ON o.OrderID = od.OrderID
GROUP BY c.CustomerID, c.CompanyName
ORDER BY TotalSpent DESC, c.CustomerID ASC
LIMIT 10;`,
      sqlite: `SELECT 
    c.CustomerID,
    c.CompanyName,
    ROUND(SUM(od.UnitPrice * od.Quantity * (1.0 - od.Discount)), 2) AS TotalSpent
FROM Customers c
JOIN Orders o ON c.CustomerID = o.CustomerID
JOIN OrderDetails od ON o.OrderID = od.OrderID
GROUP BY c.CustomerID, c.CompanyName
ORDER BY TotalSpent DESC, c.CustomerID ASC
LIMIT 10;`,
    },
  },
  {
    id: 4,
    code: 'NW02',
    slug: 'employee-hierarchical-management-cte',
    title: 'Organizational Reporting Chain (Recursive CTE)',
    environment_slug: 'northwind',
    difficulty: 'hard',
    mode: 'query_only',
    strict_order: true,
    case_sensitive_cols: false,
    time_limit_ms: 2000,
    allowed_tables: ['Employees'],
    forbidden_ast_keywords: [],
    tags: [mockTags[4], mockTags[6]],
    accepted_count: 670,
    submission_count: 1540,
    is_solved: false,
    statement_md: `### Problem Description
Generate the full hierarchical management reporting chain for all employees in Northwind using a Recursive Common Table Expression (CTE).

### Requirements:
1. Columns: \`EmployeeID\`, \`FullName\`, \`ReportsTo\`, \`Level\`, \`ManagerName\`.
2. Top-level executive (\`ReportsTo IS NULL\`) is Level 1.
3. \`FullName\` and \`ManagerName\` are formatted as \`FirstName LastName\`. For the top-level executive, \`ManagerName\` should be \`'None'\`.
4. **Ordering:** Sort ascending by \`Level\`, then ascending by \`EmployeeID\`.`,
    hint_md: 'Use `WITH RECURSIVE Hierarchy AS (...)` starting with `WHERE ReportsTo IS NULL`, then UNION ALL joining back to Employees on `e.ReportsTo = h.EmployeeID`.',
    editorial_md: `\`\`\`sql
WITH RECURSIVE EmpHierarchy AS (
    SELECT 
        EmployeeID,
        CONCAT(FirstName, ' ', LastName) AS FullName,
        ReportsTo,
        1 AS Level,
        CAST('None' AS VARCHAR(50)) AS ManagerName
    FROM Employees
    WHERE ReportsTo IS NULL

    UNION ALL

    SELECT 
        e.EmployeeID,
        CONCAT(e.FirstName, ' ', e.LastName) AS FullName,
        e.ReportsTo,
        h.Level + 1 AS Level,
        h.FullName AS ManagerName
    FROM Employees e
    JOIN EmpHierarchy h ON e.ReportsTo = h.EmployeeID
)
SELECT EmployeeID, FullName, ReportsTo, Level, ManagerName
FROM EmpHierarchy
ORDER BY Level ASC, EmployeeID ASC;
\`\`\``,
    starter_queries: {
      mssql: `WITH EmpHierarchy AS (
    SELECT 
        EmployeeID,
        CONCAT(FirstName, ' ', LastName) AS FullName,
        ReportsTo,
        1 AS Level,
        CAST('None' AS NVARCHAR(50)) AS ManagerName
    FROM Employees
    WHERE ReportsTo IS NULL
    UNION ALL
    SELECT 
        e.EmployeeID,
        CONCAT(e.FirstName, ' ', e.LastName) AS FullName,
        e.ReportsTo,
        h.Level + 1 AS Level,
        h.FullName AS ManagerName
    FROM Employees e
    JOIN EmpHierarchy h ON e.ReportsTo = h.EmployeeID
)
SELECT * FROM EmpHierarchy
ORDER BY Level ASC, EmployeeID ASC;`,
      postgres: `WITH RECURSIVE EmpHierarchy AS (
    SELECT 
        EmployeeID,
        FirstName || ' ' || LastName AS FullName,
        ReportsTo,
        1 AS Level,
        'None'::text AS ManagerName
    FROM Employees
    WHERE ReportsTo IS NULL
    UNION ALL
    SELECT 
        e.EmployeeID,
        e.FirstName || ' ' || e.LastName AS FullName,
        e.ReportsTo,
        h.Level + 1 AS Level,
        h.FullName AS ManagerName
    FROM Employees e
    JOIN EmpHierarchy h ON e.ReportsTo = h.EmployeeID
)
SELECT * FROM EmpHierarchy
ORDER BY Level ASC, EmployeeID ASC;`,
      mysql: `WITH RECURSIVE EmpHierarchy AS (
    SELECT 
        EmployeeID,
        CONCAT(FirstName, ' ', LastName) AS FullName,
        ReportsTo,
        1 AS Level,
        CAST('None' AS CHAR(50)) AS ManagerName
    FROM Employees
    WHERE ReportsTo IS NULL
    UNION ALL
    SELECT 
        e.EmployeeID,
        CONCAT(e.FirstName, ' ', e.LastName) AS FullName,
        e.ReportsTo,
        h.Level + 1 AS Level,
        h.FullName AS ManagerName
    FROM Employees e
    JOIN EmpHierarchy h ON e.ReportsTo = h.EmployeeID
)
SELECT * FROM EmpHierarchy
ORDER BY Level ASC, EmployeeID ASC;`,
      sqlite: `WITH RECURSIVE EmpHierarchy AS (
    SELECT 
        EmployeeID,
        FirstName || ' ' || LastName AS FullName,
        ReportsTo,
        1 AS Level,
        'None' AS ManagerName
    FROM Employees
    WHERE ReportsTo IS NULL
    UNION ALL
    SELECT 
        e.EmployeeID,
        e.FirstName || ' ' || e.LastName AS FullName,
        e.ReportsTo,
        h.Level + 1 AS Level,
        h.FullName AS ManagerName
    FROM Employees e
    JOIN EmpHierarchy h ON e.ReportsTo = h.EmployeeID
)
SELECT * FROM EmpHierarchy
ORDER BY Level ASC, EmployeeID ASC;`,
    },
  },
  {
    id: 5,
    code: 'QLGV03',
    slug: 'update-student-scholarships-dml',
    title: 'Update Scholarship Fund (DML Mutation)',
    environment_slug: 'quan-ly-giao-vu',
    difficulty: 'medium',
    mode: 'dml_mutation',
    strict_order: false,
    case_sensitive_cols: false,
    time_limit_ms: 2000,
    allowed_tables: ['HOCVIEN', 'KETQUATHI'],
    forbidden_ast_keywords: ['DROP', 'TRUNCATE'],
    tags: [mockTags[7], mockTags[1]],
    accepted_count: 830,
    submission_count: 1450,
    is_solved: false,
    statement_md: `### Problem Description
Execute an \`UPDATE\` statement to increase the bonus score of students who passed all exams on their first attempt (\`LANTHI = 1\` and \`KQUA = 'Dat'\`).

### Requirements:
1. Target table: \`HOCVIEN\`.
2. Add a point bump or update status for qualifying students.
3. This is evaluated in **DML Mutation Mode** on an isolated temporary sandbox table.`,
    hint_md: 'Write a single `UPDATE HOCVIEN` query with a correlated `WHERE NOT EXISTS` or `WHERE MAHV IN (...)`.',
    editorial_md: `\`\`\`sql
UPDATE HOCVIEN
SET NOISINH = CONCAT(NOISINH, ' [Honor]')
WHERE MAHV IN (
    SELECT MAHV 
    FROM KETQUATHI 
    WHERE LANTHI = 1 AND KQUA = 'Dat'
    GROUP BY MAHV
    HAVING MIN(DIEM) >= 8.0
);
\`\`\``,
    starter_queries: {
      mssql: `UPDATE HOCVIEN
SET NOISINH = NOISINH + ' [Honor]'
WHERE MAHV IN (
    SELECT MAHV FROM KETQUATHI WHERE LANTHI = 1 AND KQUA = 'Dat'
);`,
      postgres: `UPDATE HOCVIEN
SET NOISINH = NOISINH || ' [Honor]'
WHERE MAHV IN (
    SELECT MAHV FROM KETQUATHI WHERE LANTHI = 1 AND KQUA = 'Dat'
);`,
      mysql: `UPDATE HOCVIEN
SET NOISINH = CONCAT(NOISINH, ' [Honor]')
WHERE MAHV IN (
    SELECT MAHV FROM KETQUATHI WHERE LANTHI = 1 AND KQUA = 'Dat'
);`,
      sqlite: `UPDATE HOCVIEN
SET NOISINH = NOISINH || ' [Honor]'
WHERE MAHV IN (
    SELECT MAHV FROM KETQUATHI WHERE LANTHI = 1 AND KQUA = 'Dat'
);`,
    },
  },
  {
    id: 6,
    code: 'QLGV04',
    slug: 'consecutive-high-scores-window',
    title: 'Students with Increasing Scores Across Exam Attempts',
    environment_slug: 'quan-ly-giao-vu',
    difficulty: 'medium',
    mode: 'query_only',
    strict_order: true,
    case_sensitive_cols: false,
    time_limit_ms: 2000,
    allowed_tables: ['KETQUATHI', 'HOCVIEN'],
    forbidden_ast_keywords: [],
    tags: [mockTags[3], mockTags[1]],
    accepted_count: 410,
    submission_count: 980,
    is_solved: false,
    statement_md: `### Problem Description
Find all students who took the same subject at least twice (\`LANTHI >= 2\`) and scored strictly higher on attempt 2 than attempt 1 (\`DIEM_LAN_2 > DIEM_LAN_1\`).

### Requirements:
1. Columns: \`MAHV\`, \`MAMH\`, \`DIEM_LAN_1\`, \`DIEM_LAN_2\`, \`IMPROVEMENT\`.
2. Compute \`IMPROVEMENT = DIEM_LAN_2 - DIEM_LAN_1\`.
3. **Ordering:** Sort descending by \`IMPROVEMENT\`, then ascending by \`MAHV\`.`,
    hint_md: 'Self join `KETQUATHI` where `k1.LANTHI = 1 AND k2.LANTHI = 2` on `MAHV` and `MAMH`, or use `LAG()` / `LEAD()` window functions.',
    editorial_md: `\`\`\`sql
SELECT 
    k1.MAHV,
    k1.MAMH,
    k1.DIEM AS DIEM_LAN_1,
    k2.DIEM AS DIEM_LAN_2,
    (k2.DIEM - k1.DIEM) AS IMPROVEMENT
FROM KETQUATHI k1
JOIN KETQUATHI k2 ON k1.MAHV = k2.MAHV AND k1.MAMH = k2.MAMH
WHERE k1.LANTHI = 1 AND k2.LANTHI = 2 AND k2.DIEM > k1.DIEM
ORDER BY IMPROVEMENT DESC, k1.MAHV ASC;
\`\`\``,
    starter_queries: {
      mssql: `SELECT 
    k1.MAHV,
    k1.MAMH,
    k1.DIEM AS DIEM_LAN_1,
    k2.DIEM AS DIEM_LAN_2,
    (k2.DIEM - k1.DIEM) AS IMPROVEMENT
FROM KETQUATHI k1
JOIN KETQUATHI k2 ON k1.MAHV = k2.MAHV AND k1.MAMH = k2.MAMH
WHERE k1.LANTHI = 1 AND k2.LANTHI = 2 AND k2.DIEM > k1.DIEM
ORDER BY IMPROVEMENT DESC, k1.MAHV ASC;`,
      postgres: `SELECT 
    k1.MAHV,
    k1.MAMH,
    k1.DIEM AS DIEM_LAN_1,
    k2.DIEM AS DIEM_LAN_2,
    (k2.DIEM - k1.DIEM) AS IMPROVEMENT
FROM KETQUATHI k1
JOIN KETQUATHI k2 ON k1.MAHV = k2.MAHV AND k1.MAMH = k2.MAMH
WHERE k1.LANTHI = 1 AND k2.LANTHI = 2 AND k2.DIEM > k1.DIEM
ORDER BY IMPROVEMENT DESC, k1.MAHV ASC;`,
      mysql: `SELECT 
    k1.MAHV,
    k1.MAMH,
    k1.DIEM AS DIEM_LAN_1,
    k2.DIEM AS DIEM_LAN_2,
    (k2.DIEM - k1.DIEM) AS IMPROVEMENT
FROM KETQUATHI k1
JOIN KETQUATHI k2 ON k1.MAHV = k2.MAHV AND k1.MAMH = k2.MAMH
WHERE k1.LANTHI = 1 AND k2.LANTHI = 2 AND k2.DIEM > k1.DIEM
ORDER BY IMPROVEMENT DESC, k1.MAHV ASC;`,
      sqlite: `SELECT 
    k1.MAHV,
    k1.MAMH,
    k1.DIEM AS DIEM_LAN_1,
    k2.DIEM AS DIEM_LAN_2,
    (k2.DIEM - k1.DIEM) AS IMPROVEMENT
FROM KETQUATHI k1
JOIN KETQUATHI k2 ON k1.MAHV = k2.MAHV AND k1.MAMH = k2.MAMH
WHERE k1.LANTHI = 1 AND k2.LANTHI = 2 AND k2.DIEM > k1.DIEM
ORDER BY IMPROVEMENT DESC, k1.MAHV ASC;`,
    },
  },
];

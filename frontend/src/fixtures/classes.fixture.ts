/**
 * Fulgor (輝煌) Academic Classes & Grades Fixture
 * Models university course sections and student grade matrix with MSSV for export
 */

import { Classroom, StudentGrade } from '../types/fulgor';

export const mockClassrooms: Classroom[] = [
  {
    id: 1,
    code: 'IT004.O21.1',
    name: 'Cơ sở dữ liệu (Database Systems)',
    semester: 'HK1-2026',
    instructor_name: 'TS. Nguyễn Văn Hùng',
    is_instructor: true,
    invite_code: 'IT004INV',
    student_count: 45,
    problem_count: 12,
    assignments: [
      { id: 1, title: 'Lab 1: SELECT & Single Table Filtering', deadline: '2026-11-15T23:59:00Z', problem_count: 3 },
      { id: 2, title: 'Lab 2: Multi-Table JOINs & Nested Subqueries', deadline: '2026-11-22T23:59:00Z', problem_count: 4 },
      { id: 3, title: 'Lab 3: Aggregate Functions & GROUP BY / HAVING', deadline: '2026-11-29T23:59:00Z', problem_count: 3 },
      { id: 4, title: 'Lab 4: Advanced SQL (Window Functions & Relational Division)', deadline: '2026-12-06T23:59:00Z', problem_count: 2 },
    ],
  },
  {
    id: 2,
    code: 'IS201.P11',
    name: 'Hệ quản trị Cơ sở dữ liệu (DBMS Administration & T-SQL)',
    semester: 'HK1-2026',
    instructor_name: 'ThS. Trần Thị Mai',
    is_instructor: false,
    invite_code: 'IS201INV',
    student_count: 38,
    problem_count: 10,
    assignments: [
      { id: 5, title: 'Lab 1: T-SQL Stored Procedures & Triggers', deadline: '2026-11-20T23:59:00Z', problem_count: 5 },
      { id: 6, title: 'Lab 2: Indexing & Query Plan Optimization', deadline: '2026-12-01T23:59:00Z', problem_count: 5 },
    ],
  },
];

export const mockStudentGrades: StudentGrade[] = [
  {
    user_id: 201,
    student_code: '21520001',
    full_name: 'Trần Đại Nghĩa',
    class_code: 'IT004.O21.1',
    solved_problems: 12,
    total_problems: 12,
    grade_10: 10.0,
    submissions_count: 28,
    last_submission_at: '2026-11-06T15:20:00Z',
  },
  {
    user_id: 202,
    student_code: '21520002',
    full_name: 'Nguyễn Thị Minh Khai',
    class_code: 'IT004.O21.1',
    solved_problems: 11,
    total_problems: 12,
    grade_10: 9.17,
    submissions_count: 34,
    last_submission_at: '2026-11-06T14:45:00Z',
  },
  {
    user_id: 203,
    student_code: '21520003',
    full_name: 'Lê Tuấn Anh',
    class_code: 'IT004.O21.1',
    solved_problems: 9,
    total_problems: 12,
    grade_10: 7.5,
    submissions_count: 22,
    last_submission_at: '2026-11-05T19:30:00Z',
  },
  {
    user_id: 204,
    student_code: '21520004',
    full_name: 'Võ Hoàng Yến',
    class_code: 'IT004.O21.1',
    solved_problems: 8,
    total_problems: 12,
    grade_10: 6.67,
    submissions_count: 19,
    last_submission_at: '2026-11-04T10:15:00Z',
  },
  {
    user_id: 205,
    student_code: '21520005',
    full_name: 'Phạm Đức Long',
    class_code: 'IT004.O21.1',
    solved_problems: 10,
    total_problems: 12,
    grade_10: 8.33,
    submissions_count: 26,
    last_submission_at: '2026-11-06T11:00:00Z',
  },
  {
    user_id: 206,
    student_code: '21520006',
    full_name: 'Đặng Thùy Trâm',
    class_code: 'IT004.O21.1',
    solved_problems: 12,
    total_problems: 12,
    grade_10: 10.0,
    submissions_count: 20,
    last_submission_at: '2026-11-06T16:10:00Z',
  },
];

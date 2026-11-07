"""Judge core: chấm bài SQL. Không phụ thuộc Django."""

from .grader import MODIFY, SELECT, GradeResult, ProblemSpec, TestSpec, grade
from .runner import ResultSet, Sandbox, describe_schema, dump_tables

__all__ = ["grade", "ProblemSpec", "TestSpec", "GradeResult", "SELECT", "MODIFY",
           "Sandbox", "ResultSet", "dump_tables", "describe_schema"]

import logging

from celery import shared_task
from django.utils import timezone

import judge
from judge import verdicts as V

from .models import Submission

logger = logging.getLogger(__name__)


@shared_task
def judge_submission(submission_id: int):
    sub = Submission.objects.select_related("problem").get(pk=submission_id)
    sub.verdict = V.JUDGING
    sub.save(update_fields=["verdict"])

    problem = sub.problem
    tests = problem.testcases.all()
    is_run = sub.mode == Submission.Mode.RUN
    if is_run:
        tests = tests.filter(is_sample=True)

    try:
        result = judge.grade(problem.to_spec(), [t.to_spec() for t in tests], sub.code,
                             include_tables=is_run)
        sub.verdict = result.verdict
        sub.time_ms = result.time_ms
        sub.detail = result.to_dict()
        if not is_run and result.total:
            sub.score = round(problem.points * result.passed / result.total, 2)
    except Exception:
        logger.exception("Lỗi khi chấm bài nộp #%s", submission_id)
        sub.verdict = V.INTERNAL_ERROR
        sub.detail = {"tests": [], "error": "Lỗi hệ thống khi chấm bài"}

    sub.judged_at = timezone.now()
    sub.save(update_fields=["verdict", "time_ms", "detail", "score", "judged_at"])

import type { Contest } from '@/types/fulgor';

type RetryLink = { href: string | null; label: string };

export function submissionRetry(
  problemSlug: string,
  contestId: number | null | undefined,
  contest: Pick<Contest, 'id' | 'slug' | 'start_time' | 'end_time'> | null,
  now: number,
): RetryLink {
  const problemUrl = `/problems/${encodeURIComponent(problemSlug)}`;
  if (contestId == null) return { href: problemUrl, label: 'Làm lại đề này' };

  const start = contest ? Date.parse(contest.start_time) : NaN;
  const end = contest ? Date.parse(contest.end_time) : NaN;
  if (!contest || contest.id !== contestId || !contest.slug || !Number.isFinite(start) || !Number.isFinite(end) || end <= start) {
    return { href: null, label: 'Không thể xác định kỳ thi; chưa thể làm lại đề này.' };
  }
  if (now >= end) {
    return { href: problemUrl, label: 'Làm lại để luyện tập (không tính điểm thi)' };
  }
  return { href: `${problemUrl}?contest=${encodeURIComponent(contest.slug)}`, label: 'Làm lại đề này' };
}

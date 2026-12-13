const VIETNAM_OFFSET_MS = 7 * 60 * 60 * 1000;

/** The end of the Vietnam calendar day seven days from now. */
export function defaultAssignmentDeadline(now: Date): string {
  const vietnamDate = new Date(now.getTime() + VIETNAM_OFFSET_MS + 7 * 24 * 60 * 60 * 1000);
  return `${vietnamDate.toISOString().slice(0, 10)}T23:59`;
}

/** Interpret a datetime-local value as Vietnam time, regardless of browser timezone. */
export function parseVietnamDateTimeLocal(value: string): number {
  return Date.parse(`${value}+07:00`);
}

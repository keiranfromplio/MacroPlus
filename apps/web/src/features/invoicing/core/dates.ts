/**
 * Calendar dates are `YYYY-MM-DD` text, the form the service and the date
 * picker use. They carry no time zone: what "today" is comes from the team's
 * time zone through `todayInTimeZone`, and every other calculation here is
 * plain calendar arithmetic, so it cannot shift with the viewer's clock.
 */

export type IsoDate = string;

type DateParts = { year: number; month: number; day: number };

const ISO_DATE = /^(\d{4})-(\d{2})-(\d{2})$/;

function daysInMonth(year: number, month: number): number {
  return new Date(Date.UTC(year, month, 0)).getUTCDate();
}

function parts(date: IsoDate): DateParts | undefined {
  const match = ISO_DATE.exec(date);
  if (!match) return undefined;
  const year = Number(match[1]);
  const month = Number(match[2]);
  const day = Number(match[3]);
  if (month < 1 || month > 12) return undefined;
  if (day < 1 || day > daysInMonth(year, month)) return undefined;
  return { year, month, day };
}

function format({ year, month, day }: DateParts): IsoDate {
  const pad = (value: number, width: number) =>
    String(value).padStart(width, '0');
  return `${pad(year, 4)}-${pad(month, 2)}-${pad(day, 2)}`;
}

/** Whether `value` is a real calendar date written `YYYY-MM-DD`. */
export function isIsoDate(value: string): boolean {
  return parts(value) !== undefined;
}

/** Negative before, zero equal, positive after. Valid dates sort as text. */
export function compareIsoDates(a: IsoDate, b: IsoDate): number {
  if (a < b) return -1;
  return a > b ? 1 : 0;
}

/** The first day of the month `months` after the month of `date`. */
export function firstOfMonthAfter(date: IsoDate, months: number): IsoDate {
  const found = parts(date);
  if (!found) throw new Error(`Not a date: ${date}`);
  const index = found.year * 12 + (found.month - 1) + months;
  return format({
    year: Math.floor(index / 12),
    month: (index % 12) + 1,
    day: 1,
  });
}

/** `date` itself when it is a first of the month, else the next first. */
export function firstOfMonthOnOrAfter(date: IsoDate): IsoDate {
  const found = parts(date);
  if (!found) throw new Error(`Not a date: ${date}`);
  return found.day === 1 ? date : firstOfMonthAfter(date, 1);
}

/** The same day of month in `date`'s month, clamped to the month's length. */
export function withDayOfMonth(date: IsoDate, day: number): IsoDate {
  const found = parts(date);
  if (!found) throw new Error(`Not a date: ${date}`);
  return format({
    ...found,
    day: Math.min(day, daysInMonth(found.year, found.month)),
  });
}

/** Today's date in `timeZone`, from the instant `now`. */
export function todayInTimeZone(timeZone: string, now: Date): IsoDate {
  const formatted = new Intl.DateTimeFormat('en-US', {
    timeZone,
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
  }).formatToParts(now);
  const part = (type: string) =>
    Number(formatted.find((item) => item.type === type)?.value);
  return format({ year: part('year'), month: part('month'), day: part('day') });
}

/** A date for display in the person's locale; the date itself has no zone. */
export function formatIsoDate(date: IsoDate, locale?: string): string {
  const found = parts(date);
  if (!found) return date;
  return new Intl.DateTimeFormat(locale, {
    dateStyle: 'medium',
    timeZone: 'UTC',
  }).format(new Date(Date.UTC(found.year, found.month - 1, found.day)));
}

import { err, ok, type Result } from 'neverthrow';
import type { DecimalParseError } from './money';

/** Why a form field cannot be saved; the view words each one. */
export type FieldError =
  | 'required'
  | 'invalid'
  | 'negative'
  | 'too-many-decimals'
  | 'too-large'
  | 'invalid-email'
  | 'invalid-day'
  | 'invalid-currency'
  | 'invalid-time-zone'
  | 'invalid-date'
  | 'end-before-start'
  | 'not-positive';

export type FieldErrors<Field extends string> = Partial<
  Record<Field, FieldError>
>;

/** The field error for text that did not parse as a decimal amount. */
export function decimalFieldError(error: DecimalParseError): FieldError {
  return error === 'empty' ? 'required' : error;
}

const EMAIL = /^[^\s@,;]+@[^\s@,;]+\.[^\s@,;]+$/;

/**
 * Billing addresses typed as a list separated by commas, semicolons, spaces or
 * new lines. Case-insensitive duplicates are dropped; any malformed entry
 * fails the whole list so a typo cannot silently lose a recipient.
 */
export function parseEmailList(text: string): Result<string[], FieldError> {
  const entries = text.split(/[\s,;]+/).filter((entry) => entry !== '');
  if (entries.some((entry) => !EMAIL.test(entry))) return err('invalid-email');

  const seen = new Set<string>();
  const unique = entries.filter((entry) => {
    const key = entry.toLowerCase();
    if (seen.has(key)) return false;
    seen.add(key);
    return true;
  });
  return ok(unique);
}

export function isEmailAddress(text: string): boolean {
  return EMAIL.test(text);
}

export const MIN_DUE_DAY = 1;
/** Capped below 29 so the day exists in every month. */
export const MAX_DUE_DAY = 28;

/** A due day of the month as typed: a whole number from 1 to 28. */
export function parseDueDay(text: string): Result<number, FieldError> {
  const trimmed = text.trim();
  if (trimmed === '') return err('required');
  if (!/^\d{1,2}$/.test(trimmed)) return err('invalid-day');
  const day = Number(trimmed);
  return day >= MIN_DUE_DAY && day <= MAX_DUE_DAY
    ? ok(day)
    : err('invalid-day');
}

/** Billing can be turned on once a currency and a time zone are saved. */
export function canTurnBillingOn(settings: {
  currency: string | null;
  timeZone: string | null;
}): boolean {
  return settings.currency !== null && settings.timeZone !== null;
}

export function isTimeZone(zone: string): boolean {
  try {
    new Intl.DateTimeFormat('en', { timeZone: zone });
    return true;
  } catch {
    return false;
  }
}

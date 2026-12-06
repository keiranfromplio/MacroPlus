import { err, ok, type Result } from 'neverthrow';

/**
 * Money is an integer count of minor units; this module is the one place that
 * turns text into it and it into text.
 *
 * `features/settings/core/format-billing-amount.ts` is not reused: it formats
 * the subscription provider's wire amounts, including that provider's own
 * exceptions to the currency's decimals. Invoice amounts use the currency's
 * real exponent. `parseMonetaryInput` in the database feature is not reused
 * either: it returns a float, and an invoice price must not round-trip
 * through one.
 */

export type DecimalParseError =
  | 'empty'
  | 'invalid'
  | 'negative'
  | 'too-many-decimals'
  | 'too-large';

/** The currency's minor-unit exponent: 2 for USD, 0 for JPY, 3 for KWD. */
export function currencyDigits(currency: string): number {
  return (
    new Intl.NumberFormat('en', {
      style: 'currency',
      currency,
    }).resolvedOptions().maximumFractionDigits ?? 2
  );
}

/** Whether Intl knows the three-letter currency code. */
export function isCurrencyCode(code: string): boolean {
  if (!/^[A-Z]{3}$/.test(code)) return false;
  try {
    new Intl.NumberFormat('en', { style: 'currency', currency: code });
    return true;
  } catch {
    return false;
  }
}

/** An amount in minor units, for display: `1250` USD is "$12.50". */
export function formatMoney(
  minor: number,
  currency: string,
  locale?: string
): string {
  return new Intl.NumberFormat(locale, { style: 'currency', currency }).format(
    minor / 10 ** currencyDigits(currency)
  );
}

/** An amount as editable text, without a symbol or grouping: `1250` is "12.50". */
export function formatMoneyInput(
  minor: number,
  currency: string,
  locale?: string
): string {
  const digits = currencyDigits(currency);
  return new Intl.NumberFormat(locale, {
    minimumFractionDigits: digits,
    maximumFractionDigits: digits,
    useGrouping: false,
  }).format(minor / 10 ** digits);
}

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

/**
 * Parses a non-negative decimal into a count of 10^-`digits` units without
 * floating point: "12.5" with 2 digits is 1250. Separators follow `locale`.
 * More decimals than `digits` are refused rather than rounded, except zeros.
 */
export function parseScaledDecimal(
  text: string,
  digits: number,
  locale?: string
): Result<number, DecimalParseError> {
  const parts = new Intl.NumberFormat(locale, {
    style: 'currency',
    currency: 'USD',
    useGrouping: 'always',
  }).formatToParts(-12345.6);
  const decimal = parts.find((part) => part.type === 'decimal')?.value ?? '.';
  const group = parts.find((part) => part.type === 'group')?.value;
  const currencySymbols = parts
    .filter((part) => part.type === 'currency')
    .map((part) => part.value);

  let value = text;
  for (const symbol of currencySymbols) value = value.replaceAll(symbol, '');
  // A percent sign or any space, including the non-breaking ones, is decoration.
  value = value.replaceAll('%', '').replace(/\s/g, '');
  if (value === '') return err('empty');
  if (/^[-−]/.test(value)) return err('negative');
  value = value.replace(/^\+/, '');

  // The group separator is only valid between thousands: "1,5" must not
  // silently read as 15.
  const [whole = '', fraction, ...extra] = value.split(decimal);
  if (extra.length > 0) return err('invalid');
  let integer = whole;
  if (group && whole.includes(group)) {
    const grouped = new RegExp(`^\\d{1,3}(?:${escapeRegExp(group)}\\d{3})+$`);
    if (!grouped.test(whole)) return err('invalid');
    integer = whole.replaceAll(group, '');
  }
  if (!/^\d*$/.test(integer) || !/^\d*$/.test(fraction ?? '')) {
    return err('invalid');
  }
  if (integer === '' && (fraction ?? '') === '') return err('invalid');

  const decimals = fraction ?? '';
  const kept = decimals.slice(0, digits);
  if (/[1-9]/.test(decimals.slice(digits))) return err('too-many-decimals');

  const units = Number(`${integer || '0'}${kept.padEnd(digits, '0')}`);
  if (!Number.isSafeInteger(units)) return err('too-large');
  return ok(units);
}

/** Price or cost text to minor units of `currency`. */
export function parseMoneyInput(
  text: string,
  currency: string,
  locale?: string
): Result<number, DecimalParseError> {
  return parseScaledDecimal(text, currencyDigits(currency), locale);
}

const MAX_TAX_RATE_BPS = 10_000;

/** Tax rate text such as "20" or "7.25%" to basis points. */
export function parseTaxRateInput(
  text: string,
  locale?: string
): Result<number, DecimalParseError> {
  const parsed = parseScaledDecimal(text, 2, locale);
  if (parsed.isOk() && parsed.value > MAX_TAX_RATE_BPS) return err('too-large');
  return parsed;
}

/** A rate in basis points as editable percent text: 725 is "7.25". */
export function formatTaxRateInput(rateBps: number, locale?: string): string {
  return new Intl.NumberFormat(locale, {
    maximumFractionDigits: 2,
    useGrouping: false,
  }).format(rateBps / 100);
}

/** A rate in basis points for display: 2000 is "20%". */
export function formatTaxRate(rateBps: number, locale?: string): string {
  return new Intl.NumberFormat(locale, {
    style: 'percent',
    maximumFractionDigits: 2,
  }).format(rateBps / MAX_TAX_RATE_BPS);
}

/**
 * `minor` times `numerator` over `denominator`, rounded to a whole minor unit
 * with halves away from zero, in exact integer arithmetic. The one rounding
 * rule for line totals (quantity in thousandths over 1000) and tax (basis
 * points over 10000); a float product would drift on large amounts.
 */
export function scaleMinor(
  minor: number,
  numerator: number,
  denominator: number
): number {
  const product = BigInt(minor) * BigInt(numerator);
  const divisor = BigInt(denominator);
  const negative = product < 0n;
  const magnitude = negative ? -product : product;
  const rounded = (magnitude * 2n + divisor) / (divisor * 2n);
  return Number(negative ? -rounded : rounded);
}

/** Quantities are counted in thousandths, matching the service's three decimals. */
export const QUANTITY_DIGITS = 3;
const QUANTITY_SCALE = 10 ** QUANTITY_DIGITS;

/** Quantity text such as "1.5" to thousandths: 1500. */
export function parseQuantityInput(
  text: string,
  locale?: string
): Result<number, DecimalParseError> {
  return parseScaledDecimal(text, QUANTITY_DIGITS, locale);
}

/** A quantity as editable text, without grouping: 1500 is "1.5". */
export function formatQuantityInput(
  quantityMilli: number,
  locale?: string
): string {
  return new Intl.NumberFormat(locale, {
    maximumFractionDigits: QUANTITY_DIGITS,
    useGrouping: false,
  }).format(quantityMilli / QUANTITY_SCALE);
}

/** A quantity for display: 1500 is "1.5", 1000 is "1". */
export function formatQuantity(quantityMilli: number, locale?: string): string {
  return new Intl.NumberFormat(locale, {
    maximumFractionDigits: QUANTITY_DIGITS,
  }).format(quantityMilli / QUANTITY_SCALE);
}

/** The thousandths in one whole unit. */
export const ONE_UNIT_MILLI = QUANTITY_SCALE;

import {
  compareIsoDates,
  firstOfMonthAfter,
  firstOfMonthOnOrAfter,
  type IsoDate,
} from './dates';
import type { PriceSource } from './price';
import type { Product } from './types';

/**
 * Recurring services: what a customer pays for on a schedule. The invoice
 * dates are derived here from the service's own fields and are never stored
 * ("nothing is stored as next run", see the design), so an invoice date can
 * neither drift nor be advanced twice.
 */

export const RECURRING_INTERVALS = ['monthly', 'quarterly', 'annual'] as const;
export type RecurringInterval = (typeof RECURRING_INTERVALS)[number];

export const INTERVAL_MONTHS: Record<RecurringInterval, number> = {
  monthly: 1,
  quarterly: 3,
  annual: 12,
};

export type RecurringService = {
  id: string;
  companyId: string;
  /** The customer's site the service is for; null for the customer as a whole. */
  siteId: string | null;
  /** The product billed; its name and prices come from the catalogue. */
  product: Product;
  /** What the invoice line says; empty uses the product's name. */
  description: string;
  /** Quantity in thousandths. */
  quantityMilli: number;
  /** A price set on this service; null uses the customer's or the product's. */
  priceOverrideMinor: number | null;
  interval: RecurringInterval;
  /** Invoiced at the start of each period instead of its end. */
  billInAdvance: boolean;
  /** The first billing date, as typed; a mid-month start counts from the next 1st. */
  startDate: IsoDate;
  /** The last day the service runs; null while it continues. */
  endDate: IsoDate | null;
};

export type RecurringServiceInput = {
  siteId: string | null;
  productId: string;
  description: string;
  quantityMilli: number;
  priceOverrideMinor: number | null;
  interval: RecurringInterval;
  billInAdvance: boolean;
  startDate: IsoDate;
  endDate: IsoDate | null;
};

/** The fields the invoice dates depend on. */
export type RecurringSchedule = Pick<
  RecurringService,
  'interval' | 'billInAdvance' | 'startDate' | 'endDate'
>;

/** Periods count from the 1st: a service starting mid-month starts next month. */
function firstPeriodStart(startDate: IsoDate): IsoDate {
  return firstOfMonthOnOrAfter(startDate);
}

/** The first of the month after `date`; a service's last period bills then. */
function followingFirst(date: IsoDate): IsoDate {
  return firstOfMonthAfter(date, 1);
}

/**
 * The earliest invoice date on or after `onOrAfter` that carries a line for
 * the service, or null when it has no more.
 *
 * - Arrears (the default): the line for a period lands on the invoice dated
 *   the day the period ends, so the first is one interval after the start.
 * - Bill in advance: the line lands on the invoice dated the day the period
 *   starts, so the first is the start itself.
 * - A service that ends bills the period it ends in on the 1st after its end
 *   date, then drops off; an advance service bills no period that starts
 *   after its end date.
 */
export function nextInvoiceDate(
  schedule: RecurringSchedule,
  onOrAfter: IsoDate
): IsoDate | null {
  const months = INTERVAL_MONTHS[schedule.interval];
  const firstStart = firstPeriodStart(schedule.startDate);
  const { endDate } = schedule;

  // The last invoice date the service can still produce.
  let last: IsoDate | null = null;
  if (endDate !== null) {
    if (compareIsoDates(endDate, firstStart) < 0) return null;
    last = schedule.billInAdvance ? null : followingFirst(endDate);
  }

  // Walk the schedule from its first period until a date on or after the
  // asked one: at most a few hundred steps for a service years old.
  let date = schedule.billInAdvance
    ? firstStart
    : firstOfMonthAfter(firstStart, months);
  while (compareIsoDates(date, onOrAfter) < 0) {
    date = firstOfMonthAfter(date, months);
  }

  if (endDate === null) return date;
  if (schedule.billInAdvance) {
    // Each date is a period start; past the end date there are none.
    return compareIsoDates(date, endDate) <= 0 ? date : null;
  }
  // Arrears: the regular dates stop at the one before the final period; the
  // final period bills on the 1st after the end date.
  if (last === null) return null;
  const regular = compareIsoDates(date, last) < 0 ? date : last;
  return compareIsoDates(regular, onOrAfter) >= 0 ? regular : null;
}

export type RecurringServiceRow = {
  service: RecurringService;
  siteName: string | null;
  /** What one unit charges, and where that price comes from. */
  unitPrice: { priceMinor: number; source: PriceSource };
  /** The next invoice carrying a line for it; null once it has none left. */
  nextInvoice: IsoDate | null;
};

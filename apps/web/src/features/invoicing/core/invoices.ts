import { match } from 'ts-pattern';
import { firstOfMonthOnOrAfter, type IsoDate, withDayOfMonth } from './dates';
import { scaleMinor } from './money';
import type { TaxRate } from './types';

/**
 * Invoice vocabulary. Draft is the only state a person can create in this
 * release, but every state of the design is named so the list and the editor
 * render status generically and approve, send and void fit later.
 */

export const INVOICE_STATUSES = [
  'draft',
  'approved',
  'sent',
  'part-paid',
  'paid',
  'void',
] as const;
export type InvoiceStatus = (typeof INVOICE_STATUSES)[number];

/** Only a draft has editable lines and prices. */
export function isEditableStatus(status: InvoiceStatus): boolean {
  return match(status)
    .with('draft', () => true)
    .with('approved', 'sent', 'part-paid', 'paid', 'void', () => false)
    .exhaustive();
}

export type InvoiceSummary = {
  id: string;
  companyId: string;
  companyName: string;
  /** The site a per-site customer's invoice is for. */
  siteId: string | null;
  siteName: string | null;
  status: InvoiceStatus;
  /** Assigned at approval; null for a draft. */
  number: string | null;
  issueDate: IsoDate;
  dueDate: IsoDate;
  /** Three-letter ISO 4217 code the amounts are in. */
  currency: string;
  /** Tax-inclusive total in minor units. */
  totalMinor: number;
};

export const INVOICE_LINE_KINDS = [
  'recurring',
  'product',
  'labour',
  'text',
] as const;
export type InvoiceLineKind = (typeof INVOICE_LINE_KINDS)[number];

/** Where a recurring line came from, and whether a person has taken it over. */
export type RecurringLineOrigin = {
  serviceId: string;
  /** The first day the line covers. */
  periodStart: IsoDate;
  /** The last day the line covers. */
  periodEnd: IsoDate;
  /** A person edited the line, so it no longer follows its service. */
  handEdited: boolean;
  /** What the service would charge now: "reset to service price" sets this. */
  servicePriceMinor: number;
};

export type InvoiceLine = {
  id: string;
  kind: InvoiceLineKind;
  siteId: string | null;
  description: string;
  productId: string | null;
  /** Quantity in thousandths; 0 on a text line. */
  quantityMilli: number;
  /** Tax-exclusive; 0 on a text line. */
  unitPriceMinor: number;
  /** Null for no tax. A text line has none. */
  taxRateId: string | null;
  /** Set on a recurring line, null on the others. */
  recurring: RecurringLineOrigin | null;
};

export type Invoice = InvoiceSummary & {
  /**
   * The row version. Every edit names the version it was made against; the
   * service refuses a stale one (`CONFLICT`) instead of overwriting.
   */
  version: number;
  /**
   * Drafted by a person with its own dates. The month's open draft is not:
   * only its due date changes, its issue date and site stay.
   */
  oneOff: boolean;
  lines: InvoiceLine[];
};

export const INVOICE_EVENT_KINDS = [
  'drafted',
  'recurring-synced',
  'header-edited',
  'line-added',
  'line-edited',
  'line-removed',
  'lines-reordered',
  'line-reset',
  'approved',
  'sent',
  'voided',
] as const;
export type InvoiceEventKind = (typeof INVOICE_EVENT_KINDS)[number];

/** One entry of an invoice's audit trail. */
export type InvoiceEvent = {
  id: string;
  kind: InvoiceEventKind;
  /** When it happened, an ISO 8601 instant. */
  at: string;
  /** The user id of who did it; null when the daily job did. */
  actorId: string | null;
  /** A short note, such as a line's description; empty when there is none. */
  detail: string;
};

/** A new invoice, which is always a draft. */
export type NewInvoiceInput = {
  companyId: string;
  siteId: string | null;
  issueDate: IsoDate;
  dueDate: IsoDate;
};

export type InvoiceHeaderInput = {
  siteId: string | null;
  issueDate: IsoDate;
  dueDate: IsoDate;
};

/** What a person can put on a draft: a priced line, or a line of text. */
export type InvoiceLineInput =
  | { kind: 'text'; description: string }
  | {
      kind: 'product' | 'labour';
      productId: string | null;
      description: string;
      quantityMilli: number;
      unitPriceMinor: number;
      taxRateId: string | null;
    };

/** The part of an invoice a list row shows. */
export function summaryOf(invoice: Invoice): InvoiceSummary {
  return {
    id: invoice.id,
    companyId: invoice.companyId,
    companyName: invoice.companyName,
    siteId: invoice.siteId,
    siteName: invoice.siteName,
    status: invoice.status,
    number: invoice.number,
    issueDate: invoice.issueDate,
    dueDate: invoice.dueDate,
    currency: invoice.currency,
    totalMinor: invoice.totalMinor,
  };
}

/** The narrowing of the Invoices list; null leaves a field open. */
export type InvoiceFilter = {
  status: InvoiceStatus | null;
  /** Issue dates from this one, inclusive. */
  issuedFrom: IsoDate | null;
  /** Issue dates up to this one, inclusive. */
  issuedTo: IsoDate | null;
  companyId: string | null;
};

export const NO_INVOICE_FILTER: InvoiceFilter = {
  status: null,
  issuedFrom: null,
  issuedTo: null,
  companyId: null,
};

/**
 * The next issue date: the first of the month on or after today. Drafts open
 * a month ahead, so the drafts dated this are the ones to review and approve
 * next; on the 1st itself they are due today.
 */
export function nextIssueDate(today: IsoDate): IsoDate {
  return firstOfMonthOnOrAfter(today);
}

/** The drafts waiting for the next issue date. */
export function nextIssueDrafts(today: IsoDate): InvoiceFilter {
  const date = nextIssueDate(today);
  return {
    ...NO_INVOICE_FILTER,
    status: 'draft',
    issuedFrom: date,
    issuedTo: date,
  };
}

/**
 * When an invoice issued on `issueDate` falls due: the due day of the month
 * it is issued in, the customer's own day when it has one, else the team's.
 * A day past a short month's end falls on its last day.
 */
export function defaultDueDate(
  issueDate: IsoDate,
  teamDueDay: number,
  customerDueDay: number | null
): IsoDate {
  return withDayOfMonth(issueDate, customerDueDay ?? teamDueDay);
}

/**
 * The due date after the issue date moves to `nextIssueDate`. A due date that
 * is still the one the old issue date gave follows the new one; a due date a
 * person chose stays where they put it.
 */
export function followedDueDate(
  current: { issueDate: IsoDate; dueDate: IsoDate },
  nextIssueDate: IsoDate,
  teamDueDay: number,
  customerDueDay: number | null
): IsoDate {
  const wasDefault =
    current.dueDate ===
    defaultDueDate(current.issueDate, teamDueDay, customerDueDay);
  return wasDefault
    ? defaultDueDate(nextIssueDate, teamDueDay, customerDueDay)
    : current.dueDate;
}

/* -------------------------------- Totals -------------------------------- */

export type LineAmounts = {
  /** Quantity times unit price, tax-exclusive. */
  netMinor: number;
  /** Tax on this line alone, rounded here and not on the invoice. */
  taxMinor: number;
  totalMinor: number;
};

export type InvoiceTotals = {
  subtotalMinor: number;
  taxMinor: number;
  totalMinor: number;
  /** In the order of the lines given. */
  lines: LineAmounts[];
};

const NO_AMOUNTS: LineAmounts = { netMinor: 0, taxMinor: 0, totalMinor: 0 };

type PricedLine = Pick<
  InvoiceLine,
  'kind' | 'quantityMilli' | 'unitPriceMinor' | 'taxRateId'
>;

/**
 * One line's amounts. The net is quantity times price rounded to a minor
 * unit; the tax is the line's own rate on that net, rounded to a minor unit.
 * Rounding each line, rather than the invoice, is what an approved invoice
 * freezes, so a printed line always adds up to its printed tax. A text line
 * has no amounts, and a line whose rate is not in `rates` has no tax.
 */
export function lineAmounts(
  line: PricedLine,
  rates: readonly TaxRate[]
): LineAmounts {
  if (line.kind === 'text') return NO_AMOUNTS;
  const netMinor = scaleMinor(line.unitPriceMinor, line.quantityMilli, 1000);
  const rateBps =
    rates.find((rate) => rate.id === line.taxRateId)?.rateBps ?? 0;
  const taxMinor = scaleMinor(netMinor, rateBps, 10_000);
  return { netMinor, taxMinor, totalMinor: netMinor + taxMinor };
}

/** The invoice's subtotal, tax and total: the sums of its lines' amounts. */
export function invoiceTotals(
  lines: readonly PricedLine[],
  rates: readonly TaxRate[]
): InvoiceTotals {
  const amounts = lines.map((line) => lineAmounts(line, rates));
  const subtotalMinor = amounts.reduce((sum, line) => sum + line.netMinor, 0);
  const taxMinor = amounts.reduce((sum, line) => sum + line.taxMinor, 0);
  return {
    subtotalMinor,
    taxMinor,
    totalMinor: subtotalMinor + taxMinor,
    lines: amounts,
  };
}

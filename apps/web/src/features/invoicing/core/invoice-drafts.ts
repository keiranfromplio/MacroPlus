import { err, ok, type Result } from 'neverthrow';
import { compareIsoDates, isIsoDate } from './dates';
import type {
  InvoiceHeaderInput,
  InvoiceLine,
  InvoiceLineInput,
  NewInvoiceInput,
} from './invoices';
import {
  formatMoneyInput,
  formatQuantityInput,
  ONE_UNIT_MILLI,
  parseMoneyInput,
  parseQuantityInput,
} from './money';
import type {
  RecurringInterval,
  RecurringService,
  RecurringServiceInput,
} from './recurring';
import type { Product } from './types';
import { decimalFieldError, type FieldErrors } from './validation';

/*
 * Drafts for the invoicing forms of step 2. As in `drafts.ts`, amounts and
 * dates stay text until they validate, and `validate*` turns a draft into the
 * input the API takes or says which fields are wrong.
 */

function collect<Field extends string>() {
  const errors: FieldErrors<Field> = {};
  return { errors, failed: () => Object.keys(errors).length > 0 };
}

/* --------------------------- Recurring services --------------------------- */

export type RecurringServiceDraft = {
  productId: string | null;
  /** Empty means the customer as a whole. */
  siteId: string;
  description: string;
  quantity: string;
  /** Empty means no override: the customer's or product's price applies. */
  priceOverride: string;
  interval: RecurringInterval;
  billInAdvance: boolean;
  startDate: string;
  /** Empty means the service continues. */
  endDate: string;
};

export type RecurringServiceField =
  | 'productId'
  | 'quantity'
  | 'priceOverride'
  | 'startDate'
  | 'endDate';

export function emptyRecurringServiceDraft(
  startDate: string
): RecurringServiceDraft {
  return {
    productId: null,
    siteId: '',
    description: '',
    quantity: '1',
    priceOverride: '',
    interval: 'monthly',
    billInAdvance: false,
    startDate,
    endDate: '',
  };
}

export function recurringServiceToDraft(
  service: RecurringService,
  currency: string,
  locale?: string
): RecurringServiceDraft {
  return {
    productId: service.product.id,
    siteId: service.siteId ?? '',
    description: service.description,
    quantity: formatQuantityInput(service.quantityMilli, locale),
    priceOverride:
      service.priceOverrideMinor === null
        ? ''
        : formatMoneyInput(service.priceOverrideMinor, currency, locale),
    interval: service.interval,
    billInAdvance: service.billInAdvance,
    startDate: service.startDate,
    endDate: service.endDate ?? '',
  };
}

/**
 * The schedule a product suggests for a service on it, when it recurs at all.
 * Picking the product fills these in; the person can still change them.
 */
export function scheduleDefaultsFromProduct(
  product: Pick<Product, 'defaultInterval' | 'billInAdvance'>
): { interval: RecurringInterval; billInAdvance: boolean } | null {
  if (product.defaultInterval === 'none') return null;
  return {
    interval: product.defaultInterval,
    billInAdvance: product.billInAdvance,
  };
}

export function validateRecurringServiceDraft(
  draft: RecurringServiceDraft,
  currency: string,
  locale?: string
): Result<RecurringServiceInput, FieldErrors<RecurringServiceField>> {
  const found = collect<RecurringServiceField>();
  if (draft.productId === null) found.errors.productId = 'required';

  const quantity = parseQuantityInput(draft.quantity, locale);
  if (quantity.isErr())
    found.errors.quantity = decimalFieldError(quantity.error);
  else if (quantity.value === 0) found.errors.quantity = 'not-positive';

  let priceOverrideMinor: number | null = null;
  if (draft.priceOverride.trim() !== '') {
    const price = parseMoneyInput(draft.priceOverride, currency, locale);
    if (price.isErr())
      found.errors.priceOverride = decimalFieldError(price.error);
    else priceOverrideMinor = price.value;
  }

  if (!isIsoDate(draft.startDate)) found.errors.startDate = 'invalid-date';
  let endDate: string | null = null;
  if (draft.endDate.trim() !== '') {
    if (!isIsoDate(draft.endDate)) found.errors.endDate = 'invalid-date';
    else if (
      isIsoDate(draft.startDate) &&
      compareIsoDates(draft.endDate, draft.startDate) < 0
    ) {
      found.errors.endDate = 'end-before-start';
    } else endDate = draft.endDate;
  }

  if (found.failed() || draft.productId === null || quantity.isErr()) {
    return err(found.errors);
  }
  return ok({
    siteId: draft.siteId === '' ? null : draft.siteId,
    productId: draft.productId,
    description: draft.description.trim(),
    quantityMilli: quantity.value,
    priceOverrideMinor,
    interval: draft.interval,
    billInAdvance: draft.billInAdvance,
    startDate: draft.startDate,
    endDate,
  });
}

/** The day a service ends, as typed: a real date, not before it started. */
export function validateEndDate(
  text: string,
  startDate: string
): Result<string, FieldErrors<'endDate'>> {
  if (!isIsoDate(text)) return err({ endDate: 'invalid-date' });
  if (compareIsoDates(text, startDate) < 0) {
    return err({ endDate: 'end-before-start' });
  }
  return ok(text);
}

/* ------------------------------ Invoice lines ----------------------------- */

export type InvoiceLineDraft = {
  kind: InvoiceLineInput['kind'];
  productId: string | null;
  description: string;
  quantity: string;
  unitPrice: string;
  /** Empty means no tax. */
  taxRateId: string;
};

export type InvoiceLineField = 'description' | 'quantity' | 'unitPrice';

export function emptyLineDraft(
  kind: InvoiceLineInput['kind'],
  taxRateId: string | null
): InvoiceLineDraft {
  return {
    kind,
    productId: null,
    description: '',
    quantity: formatQuantityInput(ONE_UNIT_MILLI),
    unitPrice: '',
    taxRateId: taxRateId ?? '',
  };
}

export function lineToDraft(
  line: InvoiceLine,
  currency: string,
  locale?: string
): InvoiceLineDraft {
  return {
    kind: line.kind === 'recurring' ? 'product' : line.kind,
    productId: line.productId,
    description: line.description,
    quantity: formatQuantityInput(line.quantityMilli, locale),
    unitPrice: formatMoneyInput(line.unitPriceMinor, currency, locale),
    taxRateId: line.taxRateId ?? '',
  };
}

/**
 * A line as the API takes it. A text line is only its words; the others need
 * words, a positive quantity and a price, which may be zero (free).
 */
export function validateLineDraft(
  draft: InvoiceLineDraft,
  currency: string,
  locale?: string
): Result<InvoiceLineInput, FieldErrors<InvoiceLineField>> {
  const found = collect<InvoiceLineField>();
  const description = draft.description.trim();
  if (description === '') found.errors.description = 'required';
  if (draft.kind === 'text') {
    if (found.failed()) return err(found.errors);
    return ok({ kind: 'text', description });
  }

  const quantity = parseQuantityInput(draft.quantity, locale);
  if (quantity.isErr())
    found.errors.quantity = decimalFieldError(quantity.error);
  else if (quantity.value === 0) found.errors.quantity = 'not-positive';
  const price = parseMoneyInput(draft.unitPrice, currency, locale);
  if (price.isErr()) found.errors.unitPrice = decimalFieldError(price.error);
  if (found.failed() || quantity.isErr() || price.isErr()) {
    return err(found.errors);
  }
  return ok({
    kind: draft.kind,
    productId: draft.productId,
    description,
    quantityMilli: quantity.value,
    unitPriceMinor: price.value,
    taxRateId: draft.taxRateId === '' ? null : draft.taxRateId,
  });
}

/* ------------------------------ Invoice header ---------------------------- */

export type InvoiceHeaderDraft = {
  /** Empty means no site. */
  siteId: string;
  issueDate: string;
  dueDate: string;
};

export type InvoiceHeaderField = 'issueDate' | 'dueDate';

export function emptyInvoiceHeaderDraft(
  issueDate: string,
  dueDate: string
): InvoiceHeaderDraft {
  return { siteId: '', issueDate, dueDate };
}

export function validateHeaderDraft(
  draft: InvoiceHeaderDraft
): Result<InvoiceHeaderInput, FieldErrors<InvoiceHeaderField>> {
  const found = collect<InvoiceHeaderField>();
  if (!isIsoDate(draft.issueDate)) found.errors.issueDate = 'invalid-date';
  if (!isIsoDate(draft.dueDate)) found.errors.dueDate = 'invalid-date';
  if (found.failed()) return err(found.errors);
  return ok({
    siteId: draft.siteId === '' ? null : draft.siteId,
    issueDate: draft.issueDate,
    dueDate: draft.dueDate,
  });
}

export function validateNewInvoiceDraft(
  companyId: string,
  draft: InvoiceHeaderDraft
): Result<NewInvoiceInput, FieldErrors<InvoiceHeaderField>> {
  return validateHeaderDraft(draft).map((header) => ({ companyId, ...header }));
}

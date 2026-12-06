import { err, ok, type Result } from 'neverthrow';
import {
  formatMoneyInput,
  formatTaxRateInput,
  isCurrencyCode,
  parseMoneyInput,
  parseTaxRateInput,
} from './money';
import type {
  BillingInterval,
  Customer,
  CustomerInput,
  CustomerSite,
  CustomerSiteInput,
  CustomerStatus,
  InvoicingSettings,
  Product,
  ProductInput,
  ProductKind,
  SettingsInput,
  TaxRate,
  TaxRateInput,
} from './types';
import {
  decimalFieldError,
  type FieldErrors,
  isTimeZone,
  parseDueDay,
  parseEmailList,
} from './validation';

/*
 * A draft holds what the person has typed: amounts and lists stay text until
 * they validate, so half-typed input is never rewritten under the cursor.
 * `validate*` turns a draft into the input the API takes, or says which
 * fields are wrong.
 */

type Rules<Field extends string> = {
  errors: FieldErrors<Field>;
  fail(): boolean;
};

function rules<Field extends string>(): Rules<Field> {
  const errors: FieldErrors<Field> = {};
  return { errors, fail: () => Object.keys(errors).length > 0 };
}

/* ------------------------------ Products ------------------------------ */

export type ProductDraft = {
  kind: ProductKind;
  sku: string;
  name: string;
  unit: string;
  defaultPrice: string;
  cost: string;
  taxRateId: string | null;
  defaultInterval: BillingInterval;
  billInAdvance: boolean;
  stockTracked: boolean;
  serialised: boolean;
};

export type ProductField = 'name' | 'defaultPrice' | 'cost';

export function emptyProductDraft(
  defaultTaxRateId: string | null
): ProductDraft {
  return {
    kind: 'service',
    sku: '',
    name: '',
    unit: '',
    defaultPrice: '',
    cost: '',
    taxRateId: defaultTaxRateId,
    defaultInterval: 'none',
    billInAdvance: false,
    stockTracked: false,
    serialised: false,
  };
}

export function productToDraft(
  product: Product,
  currency: string,
  locale?: string
): ProductDraft {
  return {
    kind: product.kind,
    sku: product.sku,
    name: product.name,
    unit: product.unit,
    defaultPrice: formatMoneyInput(product.defaultPriceMinor, currency, locale),
    cost:
      product.costMinor === null
        ? ''
        : formatMoneyInput(product.costMinor, currency, locale),
    taxRateId: product.taxRateId,
    defaultInterval: product.defaultInterval,
    billInAdvance: product.billInAdvance,
    stockTracked: product.stockTracked,
    serialised: product.serialised,
  };
}

/** Only a service recurs and only a physical product is counted in stock. */
export function productKindAllows(kind: ProductKind) {
  return {
    interval: kind === 'service',
    stock: kind === 'physical',
  };
}

/**
 * Switches (interval, advance billing, stock tracking, serial numbers) that
 * the kind or another switch makes meaningless are saved off, so the API
 * never receives a combination it must refuse.
 */
export function validateProductDraft(
  draft: ProductDraft,
  currency: string,
  locale?: string
): Result<ProductInput, FieldErrors<ProductField>> {
  const found = rules<ProductField>();
  const name = draft.name.trim();
  if (name === '') found.errors.name = 'required';

  const price = parseMoneyInput(draft.defaultPrice, currency, locale);
  if (price.isErr()) found.errors.defaultPrice = decimalFieldError(price.error);

  let costMinor: number | null = null;
  if (draft.cost.trim() !== '') {
    const cost = parseMoneyInput(draft.cost, currency, locale);
    if (cost.isErr()) found.errors.cost = decimalFieldError(cost.error);
    else costMinor = cost.value;
  }
  if (found.fail() || price.isErr()) return err(found.errors);

  const allows = productKindAllows(draft.kind);
  const defaultInterval = allows.interval ? draft.defaultInterval : 'none';
  const stockTracked = allows.stock && draft.stockTracked;
  return ok({
    kind: draft.kind,
    sku: draft.sku.trim(),
    name,
    unit: draft.unit.trim(),
    defaultPriceMinor: price.value,
    costMinor,
    taxRateId: draft.taxRateId,
    defaultInterval,
    billInAdvance: defaultInterval !== 'none' && draft.billInAdvance,
    stockTracked,
    serialised: stockTracked && draft.serialised,
  });
}

/* ------------------------------ Tax rates ----------------------------- */

export type TaxRateDraft = { name: string; rate: string };
export type TaxRateField = 'name' | 'rate';

export function taxRateToDraft(rate: TaxRate, locale?: string): TaxRateDraft {
  return { name: rate.name, rate: formatTaxRateInput(rate.rateBps, locale) };
}

export function validateTaxRateDraft(
  draft: TaxRateDraft,
  locale?: string
): Result<TaxRateInput, FieldErrors<TaxRateField>> {
  const found = rules<TaxRateField>();
  const name = draft.name.trim();
  if (name === '') found.errors.name = 'required';
  const rate = parseTaxRateInput(draft.rate, locale);
  if (rate.isErr()) found.errors.rate = decimalFieldError(rate.error);
  if (found.fail() || rate.isErr()) return err(found.errors);
  return ok({ name, rateBps: rate.value });
}

/* ------------------------------ Settings ------------------------------ */

export type SettingsDraft = Omit<
  InvoicingSettings,
  'enabled' | 'currency' | 'timeZone' | 'dueDayOfMonth'
> & {
  currency: string;
  timeZone: string;
  dueDayOfMonth: string;
};
export type SettingsField =
  | 'currency'
  | 'timeZone'
  | 'dueDayOfMonth'
  | 'senderName'
  | 'senderEmail'
  | 'replyToEmail';

export function settingsToDraft(settings: InvoicingSettings): SettingsDraft {
  const { enabled: _enabled, ...rest } = settings;
  return {
    ...rest,
    currency: settings.currency ?? '',
    timeZone: settings.timeZone ?? '',
    dueDayOfMonth: String(settings.dueDayOfMonth),
  };
}

/** Invoices need a currency and a time zone, so a save names both. */
export function validateSettingsDraft(
  draft: SettingsDraft
): Result<SettingsInput, FieldErrors<SettingsField>> {
  const found = rules<SettingsField>();
  const currency = draft.currency.trim().toUpperCase();
  if (currency === '') found.errors.currency = 'required';
  else if (!isCurrencyCode(currency))
    found.errors.currency = 'invalid-currency';
  if (draft.timeZone === '') found.errors.timeZone = 'required';
  else if (!isTimeZone(draft.timeZone)) {
    found.errors.timeZone = 'invalid-time-zone';
  }

  const dueDay = parseDueDay(draft.dueDayOfMonth);
  if (dueDay.isErr()) found.errors.dueDayOfMonth = dueDay.error;

  // Sender name and address are optional until invoices are sent, and each
  // address is a single one.
  const senderEmail = parseEmailList(draft.senderEmail);
  if (senderEmail.isErr() || senderEmail.value.length > 1) {
    found.errors.senderEmail = 'invalid-email';
  }
  const replyTo = parseEmailList(draft.replyToEmail);
  if (replyTo.isErr() || replyTo.value.length > 1) {
    found.errors.replyToEmail = 'invalid-email';
  }
  if (
    found.fail() ||
    dueDay.isErr() ||
    senderEmail.isErr() ||
    replyTo.isErr()
  ) {
    return err(found.errors);
  }

  return ok({
    currency,
    timeZone: draft.timeZone,
    defaultTaxRateId: draft.defaultTaxRateId,
    numberPrefix: draft.numberPrefix.trim(),
    dueDayOfMonth: dueDay.value,
    senderName: draft.senderName.trim(),
    senderEmail: senderEmail.value[0] ?? '',
    replyToEmail: replyTo.value[0] ?? '',
    introText: draft.introText.trim(),
    footerText: draft.footerText.trim(),
    paymentDetails: draft.paymentDetails.trim(),
  });
}

/* ------------------------------ Customers ----------------------------- */

export type CustomerDraft = {
  billingEmailsTo: string;
  billingEmailsCc: string;
  address: string;
  taxNumber: string;
  dueDayOverride: string;
  invoicePerSite: boolean;
  status: CustomerStatus;
};
export type CustomerField =
  | 'billingEmailsTo'
  | 'billingEmailsCc'
  | 'dueDayOverride';

export function emptyCustomerDraft(): CustomerDraft {
  return {
    billingEmailsTo: '',
    billingEmailsCc: '',
    address: '',
    taxNumber: '',
    dueDayOverride: '',
    invoicePerSite: false,
    status: 'active',
  };
}

export function customerToDraft(customer: Customer): CustomerDraft {
  return {
    billingEmailsTo: customer.billingEmailsTo.join(', '),
    billingEmailsCc: customer.billingEmailsCc.join(', '),
    address: customer.address,
    taxNumber: customer.taxNumber,
    dueDayOverride:
      customer.dueDayOverride === null ? '' : String(customer.dueDayOverride),
    invoicePerSite: customer.invoicePerSite,
    status: customer.status,
  };
}

export function validateCustomerDraft(
  draft: CustomerDraft
): Result<CustomerInput, FieldErrors<CustomerField>> {
  const found = rules<CustomerField>();
  const to = parseEmailList(draft.billingEmailsTo);
  if (to.isErr()) found.errors.billingEmailsTo = to.error;
  const cc = parseEmailList(draft.billingEmailsCc);
  if (cc.isErr()) found.errors.billingEmailsCc = cc.error;

  let dueDayOverride: number | null = null;
  if (draft.dueDayOverride.trim() !== '') {
    const day = parseDueDay(draft.dueDayOverride);
    if (day.isErr()) found.errors.dueDayOverride = day.error;
    else dueDayOverride = day.value;
  }
  if (found.fail() || to.isErr() || cc.isErr()) return err(found.errors);

  return ok({
    billingEmailsTo: to.value,
    billingEmailsCc: cc.value,
    address: draft.address.trim(),
    taxNumber: draft.taxNumber.trim(),
    dueDayOverride,
    invoicePerSite: draft.invoicePerSite,
    status: draft.status,
  });
}

/* -------------------------------- Sites ------------------------------- */

export type SiteDraft = {
  name: string;
  address: string;
  billingEmailsTo: string;
  billingEmailsCc: string;
};
export type SiteField = 'name' | 'billingEmailsTo' | 'billingEmailsCc';

export function emptySiteDraft(): SiteDraft {
  return { name: '', address: '', billingEmailsTo: '', billingEmailsCc: '' };
}

export function siteToDraft(site: CustomerSite): SiteDraft {
  return {
    name: site.name,
    address: site.address,
    billingEmailsTo: site.billingEmailsTo.join(', '),
    billingEmailsCc: site.billingEmailsCc.join(', '),
  };
}

export function validateSiteDraft(
  draft: SiteDraft
): Result<CustomerSiteInput, FieldErrors<SiteField>> {
  const found = rules<SiteField>();
  const name = draft.name.trim();
  if (name === '') found.errors.name = 'required';
  const to = parseEmailList(draft.billingEmailsTo);
  if (to.isErr()) found.errors.billingEmailsTo = to.error;
  const cc = parseEmailList(draft.billingEmailsCc);
  if (cc.isErr()) found.errors.billingEmailsCc = cc.error;
  if (found.fail() || to.isErr() || cc.isErr()) return err(found.errors);
  return ok({
    name,
    address: draft.address.trim(),
    billingEmailsTo: to.value,
    billingEmailsCc: cc.value,
  });
}

/** A new billing profile starts empty and active; the page edits it next. */
export function newCustomerInput(): CustomerInput {
  return {
    billingEmailsTo: [],
    billingEmailsCc: [],
    address: '',
    taxNumber: '',
    dueDayOverride: null,
    invoicePerSite: false,
    status: 'active',
  };
}

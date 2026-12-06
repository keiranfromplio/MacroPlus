import { t } from '@app/lib/i18n';
import { match } from 'ts-pattern';
import {
  INVOICE_STATUSES,
  type InvoiceEventKind,
  type InvoiceLineKind,
  type InvoiceStatus,
} from '../core/invoices';
import type { CustomerSection, InvoicingTab } from '../core/navigation';
import type { PriceSource } from '../core/price';
import { RECURRING_INTERVALS, type RecurringInterval } from '../core/recurring';
import {
  BILLING_INTERVALS,
  type BillingInterval,
  CUSTOMER_STATUSES,
  type CustomerStatus,
  PRODUCT_KINDS,
  type ProductKind,
} from '../core/types';

export function tabLabel(tab: InvoicingTab): string {
  return match(tab)
    .with('customers', () => t('invoicing.tabCustomers'))
    .with('invoices', () => t('invoicing.tabInvoices'))
    .with('products', () => t('invoicing.tabProducts'))
    .with('settings', () => t('invoicing.tabSettings'))
    .exhaustive();
}

export function sectionLabel(section: CustomerSection): string {
  return match(section)
    .with('overview', () => t('invoicing.sectionOverview'))
    .with('sites', () => t('invoicing.sectionSites'))
    .with('recurring', () => t('invoicing.sectionRecurring'))
    .with('invoices', () => t('invoicing.sectionInvoices'))
    .with('prices', () => t('invoicing.sectionPrices'))
    .exhaustive();
}

export function kindLabel(kind: ProductKind): string {
  return match(kind)
    .with('service', () => t('invoicing.kindService'))
    .with('physical', () => t('invoicing.kindPhysical'))
    .with('labour', () => t('invoicing.kindLabour'))
    .exhaustive();
}

export function intervalLabel(interval: BillingInterval): string {
  return match(interval)
    .with('none', () => t('invoicing.intervalNone'))
    .with('monthly', () => t('invoicing.intervalMonthly'))
    .with('quarterly', () => t('invoicing.intervalQuarterly'))
    .with('annual', () => t('invoicing.intervalAnnual'))
    .exhaustive();
}

export function statusLabel(status: CustomerStatus): string {
  return match(status)
    .with('active', () => t('invoicing.statusActive'))
    .with('inactive', () => t('invoicing.statusInactive'))
    .exhaustive();
}

export const kindOptions = () =>
  PRODUCT_KINDS.map((value) => ({ value, label: kindLabel(value) }));
export const intervalOptions = () =>
  BILLING_INTERVALS.map((value) => ({ value, label: intervalLabel(value) }));
export const statusOptions = () =>
  CUSTOMER_STATUSES.map((value) => ({ value, label: statusLabel(value) }));

export function invoiceStatusLabel(status: InvoiceStatus): string {
  return match(status)
    .with('draft', () => t('invoicing.invoiceDraft'))
    .with('approved', () => t('invoicing.invoiceApproved'))
    .with('sent', () => t('invoicing.invoiceSent'))
    .with('part-paid', () => t('invoicing.invoicePartPaid'))
    .with('paid', () => t('invoicing.invoicePaid'))
    .with('void', () => t('invoicing.invoiceVoid'))
    .exhaustive();
}

export function recurringIntervalLabel(interval: RecurringInterval): string {
  return match(interval)
    .with('monthly', () => t('invoicing.intervalMonthly'))
    .with('quarterly', () => t('invoicing.intervalQuarterly'))
    .with('annual', () => t('invoicing.intervalAnnual'))
    .exhaustive();
}

export function lineKindLabel(kind: InvoiceLineKind): string {
  return match(kind)
    .with('recurring', () => t('invoicing.lineRecurring'))
    .with('product', () => t('invoicing.lineProduct'))
    .with('labour', () => t('invoicing.lineLabour'))
    .with('text', () => t('invoicing.lineText'))
    .exhaustive();
}

export function priceSourceLabel(source: PriceSource): string {
  return match(source)
    .with('line', () => t('invoicing.sourceLine'))
    .with('recurring-service', () => t('invoicing.sourceService'))
    .with('customer', () => t('invoicing.sourceCustomer'))
    .with('product-default', () => t('invoicing.sourceDefault'))
    .exhaustive();
}

export function eventKindLabel(kind: InvoiceEventKind): string {
  return match(kind)
    .with('drafted', () => t('invoicing.eventDrafted'))
    .with('header-edited', () => t('invoicing.eventHeaderEdited'))
    .with('line-added', () => t('invoicing.eventLineAdded'))
    .with('line-edited', () => t('invoicing.eventLineEdited'))
    .with('line-removed', () => t('invoicing.eventLineRemoved'))
    .with('lines-reordered', () => t('invoicing.eventLinesReordered'))
    .with('line-reset', () => t('invoicing.eventLineReset'))
    .with('approved', () => t('invoicing.eventApproved'))
    .with('sent', () => t('invoicing.eventSent'))
    .with('voided', () => t('invoicing.eventVoided'))
    .with('recurring-synced', () => t('invoicing.eventRecurringSynced'))
    .exhaustive();
}

export const recurringIntervalOptions = () =>
  RECURRING_INTERVALS.map((value) => ({
    value,
    label: recurringIntervalLabel(value),
  }));
export const invoiceStatusOptions = () =>
  INVOICE_STATUSES.map((value) => ({
    value,
    label: invoiceStatusLabel(value),
  }));

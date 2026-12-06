import { t } from '@app/lib/i18n';
import { match } from 'ts-pattern';
import type { CustomerSection, InvoicingTab } from '../core/navigation';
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
    .with('products', () => t('invoicing.tabProducts'))
    .with('settings', () => t('invoicing.tabSettings'))
    .exhaustive();
}

export function sectionLabel(section: CustomerSection): string {
  return match(section)
    .with('overview', () => t('invoicing.sectionOverview'))
    .with('sites', () => t('invoicing.sectionSites'))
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

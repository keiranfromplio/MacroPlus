import { t } from '@app/lib/i18n';
import { PillTabs } from '@components/app/mobile/PillTabs';
import { Tabs } from '@ui';
import {
  CUSTOMER_SECTIONS,
  type CustomerSection,
  INVOICING_TABS,
  type InvoicingTab,
} from '../core/navigation';
import { sectionLabel, tabLabel } from './labels';

const tabOptions = () =>
  INVOICING_TABS.map((value) => ({ value, label: tabLabel(value) }));
const sectionOptions = () =>
  CUSTOMER_SECTIONS.map((value) => ({ value, label: sectionLabel(value) }));

/** Customers / Invoices / Products / Settings, as view tabs in the split header. */
export function BillingTabs(props: {
  value: InvoicingTab;
  onChange(tab: InvoicingTab): void;
  ref?: (element: HTMLElement) => void;
}) {
  return (
    <Tabs
      ref={props.ref}
      aria-label={t('invoicing.tabsLabel')}
      options={tabOptions()}
      value={props.value}
      onChange={props.onChange}
    />
  );
}

/** The same switch as the touch pill strip. */
export function BillingPills(props: {
  value: InvoicingTab;
  onChange(tab: InvoicingTab): void;
}) {
  return (
    <PillTabs
      items={tabOptions()}
      value={props.value}
      onChange={props.onChange}
    />
  );
}

/** A customer page's Overview / Sites / Recurring / Invoices / Prices tabs. */
export function CustomerSectionTabs(props: {
  value: CustomerSection;
  onChange(section: CustomerSection): void;
}) {
  return (
    <Tabs
      aria-label={t('invoicing.sectionsLabel')}
      options={sectionOptions()}
      value={props.value}
      onChange={props.onChange}
    />
  );
}

export function CustomerSectionPills(props: {
  value: CustomerSection;
  onChange(section: CustomerSection): void;
}) {
  return (
    <PillTabs
      items={sectionOptions()}
      value={props.value}
      onChange={props.onChange}
    />
  );
}

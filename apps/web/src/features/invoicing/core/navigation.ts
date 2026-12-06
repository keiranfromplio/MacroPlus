/** The Billing section's tabs. Stock arrives with its step. */
export const INVOICING_TABS = [
  'customers',
  'invoices',
  'products',
  'settings',
] as const;
export type InvoicingTab = (typeof INVOICING_TABS)[number];

export const DEFAULT_INVOICING_TAB: InvoicingTab = 'customers';

export function isInvoicingTab(value: string): value is InvoicingTab {
  return (INVOICING_TABS as readonly string[]).includes(value);
}

/** A customer page's sub-tabs. */
export const CUSTOMER_SECTIONS = [
  'overview',
  'sites',
  'recurring',
  'invoices',
  'prices',
] as const;
export type CustomerSection = (typeof CUSTOMER_SECTIONS)[number];

export const DEFAULT_CUSTOMER_SECTION: CustomerSection = 'overview';

export function isCustomerSection(value: string): value is CustomerSection {
  return (CUSTOMER_SECTIONS as readonly string[]).includes(value);
}

/** Where Billing is showing and how to move; the host owns the route. */
export type BillingNavigation = {
  tab: InvoicingTab;
  /** The customer page open under the Customers tab, if any. */
  customerId: string | undefined;
  section: CustomerSection;
  /**
   * The invoice open, if any: under the Invoices tab, or under the customer
   * page it was opened from, which closing it returns to.
   */
  invoiceId: string | undefined;
  openTab(tab: InvoicingTab): void;
  openCustomer(companyId: string): void;
  openSection(section: CustomerSection): void;
  closeCustomer(): void;
  openInvoice(invoiceId: string): void;
  closeInvoice(): void;
};

/**
 * Customer invoicing vocabulary for the Billing section. "Billing" is the UI
 * label only: `invoicing` is the code name, because "billing" already means
 * the app's own subscription billing.
 *
 * Money is an integer count of the currency's minor units (cents), never a
 * float; prices are tax-exclusive. See `money.ts` for parsing and display.
 */

export const PRODUCT_KINDS = ['service', 'physical', 'labour'] as const;
export type ProductKind = (typeof PRODUCT_KINDS)[number];

export const BILLING_INTERVALS = [
  'none',
  'monthly',
  'quarterly',
  'annual',
] as const;
export type BillingInterval = (typeof BILLING_INTERVALS)[number];

export const CUSTOMER_STATUSES = ['active', 'inactive'] as const;
export type CustomerStatus = (typeof CUSTOMER_STATUSES)[number];

/** A tax rate in basis points (2000 is 20%). */
export type TaxRate = {
  id: string;
  name: string;
  rateBps: number;
};
export type TaxRateInput = Omit<TaxRate, 'id'>;

/** The team's invoicing settings: one currency, time zone and default tax rate. */
export type InvoicingSettings = {
  /**
   * Whether the team has turned Billing on. Turning it on needs a currency
   * and a time zone; the service refuses otherwise.
   */
  enabled: boolean;
  /** Three-letter ISO 4217 code; null until an admin chooses one. */
  currency: string | null;
  /** IANA time zone invoice dates follow; null until an admin chooses one. */
  timeZone: string | null;
  /** The rate a product without its own uses. */
  defaultTaxRateId: string | null;
  numberPrefix: string;
  /** Day of the issue month an invoice falls due, 1 to 28. */
  dueDayOfMonth: number;
  /** The name invoice emails are sent as; empty when unset. */
  senderName: string;
  /** The address invoice emails are sent from; empty when unset. */
  senderEmail: string;
  /** The address customers reply to; empty when unset. */
  replyToEmail: string;
  introText: string;
  footerText: string;
  paymentDetails: string;
};

/**
 * What a settings save sends: a saved team has a currency and a time zone.
 * Turning Billing on or off is its own write, so a save leaves it as it is.
 */
export type SettingsInput = Omit<
  InvoicingSettings,
  'currency' | 'timeZone' | 'enabled'
> & {
  currency: string;
  timeZone: string;
};

export type Product = {
  id: string;
  kind: ProductKind;
  /** Unique per team; empty when the product has none. */
  sku: string;
  name: string;
  /** What a quantity counts, such as "hour" or "licence"; empty when unset. */
  unit: string;
  defaultPriceMinor: number;
  costMinor: number | null;
  taxRateId: string | null;
  defaultInterval: BillingInterval;
  billInAdvance: boolean;
  stockTracked: boolean;
  serialised: boolean;
  archived: boolean;
};
export type ProductInput = Omit<Product, 'id' | 'archived'>;

/** A CRM company with a billing profile. The company id is the customer id. */
export type Customer = {
  companyId: string;
  companyName: string;
  billingEmailsTo: string[];
  billingEmailsCc: string[];
  /** Postal address, one line per row. */
  address: string;
  taxNumber: string;
  /** Day of the issue month an invoice falls due; null follows the team. */
  dueDayOverride: number | null;
  invoicePerSite: boolean;
  status: CustomerStatus;
};
export type CustomerInput = Omit<Customer, 'companyId' | 'companyName'>;

export type CustomerSite = {
  id: string;
  companyId: string;
  name: string;
  address: string;
  /** Empty means the customer's billing emails. */
  billingEmailsTo: string[];
  billingEmailsCc: string[];
};
export type CustomerSiteInput = Omit<CustomerSite, 'id' | 'companyId'>;

/** A customer's own price for one product. */
export type CustomerPrice = {
  companyId: string;
  productId: string;
  priceMinor: number;
};

/** A CRM company offered when setting up billing. */
export type CompanyRef = {
  id: string;
  name: string;
  domain?: string;
};

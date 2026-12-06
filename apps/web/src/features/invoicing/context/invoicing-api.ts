import type { ResultError } from '@core/util/result';
import type { Result } from 'neverthrow';
import type {
  Customer,
  CustomerInput,
  CustomerPrice,
  CustomerSite,
  CustomerSiteInput,
  InvoicingSettings,
  Product,
  ProductInput,
  SettingsInput,
  TaxRate,
  TaxRateInput,
} from '../core/types';

/**
 * What the Billing section asks of the invoicing service, in the feature's own
 * vocabulary. The production adapter (`invoicing-adapter.ts`) implements this
 * over GraphQL; the feature's queries, primitives and views depend only on
 * this shape, so a schema rename is confined to the adapter.
 *
 * Every call is team-scoped by the caller's session. Amounts are integer minor
 * units. The service is the authority on access and on admin-only writes; the
 * UI mirrors it, it does not enforce it.
 */

export type InvoicingErrorCode =
  | 'FORBIDDEN'
  | 'NOT_FOUND'
  | 'CONFLICT'
  | 'INVALID'
  | 'UNAVAILABLE';

export type InvoicingCall<T> = Promise<
  Result<T, ResultError<InvoicingErrorCode>[]>
>;

export type InvoicingReadOptions = { signal?: AbortSignal };

/** What the signed-in member may do in the team's Billing section. */
export type InvoicingAccess = {
  /** Billing access: team admins always, other members by the per-member switch. */
  allowed: boolean;
  /** Team admins write settings and, later, approve, send and void. */
  isAdmin: boolean;
};

export type InvoicingApi = {
  getAccess(options?: InvoicingReadOptions): InvoicingCall<InvoicingAccess>;

  getSettings(options?: InvoicingReadOptions): InvoicingCall<InvoicingSettings>;
  /** Admin only. */
  saveSettings(input: SettingsInput): InvoicingCall<InvoicingSettings>;

  listTaxRates(options?: InvoicingReadOptions): InvoicingCall<TaxRate[]>;
  /** Admin only. */
  createTaxRate(input: TaxRateInput): InvoicingCall<TaxRate>;
  /** Admin only. */
  updateTaxRate(id: string, input: TaxRateInput): InvoicingCall<TaxRate>;
  /** Admin only. `CONFLICT` while a product or the settings use the rate. */
  deleteTaxRate(id: string): InvoicingCall<void>;

  /** Every product, archived ones included. */
  listProducts(options?: InvoicingReadOptions): InvoicingCall<Product[]>;
  /** `CONFLICT` when the SKU is taken. */
  createProduct(input: ProductInput): InvoicingCall<Product>;
  updateProduct(id: string, input: ProductInput): InvoicingCall<Product>;
  setProductArchived(id: string, archived: boolean): InvoicingCall<Product>;

  /** Companies with a billing profile, with their CRM names. */
  listCustomers(options?: InvoicingReadOptions): InvoicingCall<Customer[]>;
  /** Null when the company has no billing profile. */
  getCustomer(
    companyId: string,
    options?: InvoicingReadOptions
  ): InvoicingCall<Customer | null>;
  /** Sets up billing for a CRM company. `CONFLICT` when it already has a profile. */
  createCustomer(
    companyId: string,
    input: CustomerInput
  ): InvoicingCall<Customer>;
  updateCustomer(
    companyId: string,
    input: CustomerInput
  ): InvoicingCall<Customer>;

  listSites(
    companyId: string,
    options?: InvoicingReadOptions
  ): InvoicingCall<CustomerSite[]>;
  createSite(
    companyId: string,
    input: CustomerSiteInput
  ): InvoicingCall<CustomerSite>;
  updateSite(
    companyId: string,
    siteId: string,
    input: CustomerSiteInput
  ): InvoicingCall<CustomerSite>;
  deleteSite(companyId: string, siteId: string): InvoicingCall<void>;

  listCustomerPrices(
    companyId: string,
    options?: InvoicingReadOptions
  ): InvoicingCall<CustomerPrice[]>;
  setCustomerPrice(
    companyId: string,
    productId: string,
    priceMinor: number
  ): InvoicingCall<CustomerPrice>;
  clearCustomerPrice(companyId: string, productId: string): InvoicingCall<void>;
};

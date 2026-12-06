import type { Result } from 'neverthrow';
import type { Accessor } from 'solid-js';
import type { IsoDate } from '../core/dates';
import type {
  Invoice,
  InvoiceEvent,
  InvoiceHeaderInput,
  InvoiceLineInput,
  InvoiceSummary,
  NewInvoiceInput,
} from '../core/invoices';
import type {
  RecurringService,
  RecurringServiceInput,
} from '../core/recurring';
import type {
  CompanyRef,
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
import type { InvoicingAccess } from './invoicing-api';

/**
 * Narrow, reactive sources the primitives consume. They hide the query
 * library and the transport: `data` is undefined until a value is available
 * (and may coexist with `isError` after a background failure), and a write
 * resolves with a feature-level failure instead of a transport error.
 */

export type InvoicingRead<T> = {
  data: Accessor<T | undefined>;
  /** True until the first value for the current inputs arrives. */
  isPending: Accessor<boolean>;
  isError: Accessor<boolean>;
  refetch(): Promise<unknown>;
};

/** A paged list: the pages loaded so far, and the next one on request. */
export type InvoicingList<T> = InvoicingRead<T[]> & {
  more: InvoicingMore;
};

/** Loading a list's next page. */
export type InvoicingMore = {
  /** The server has another page. */
  hasMore: Accessor<boolean>;
  isLoading: Accessor<boolean>;
  load(): Promise<unknown>;
};

export type InvoicingFailureKind =
  | 'forbidden'
  | 'not-found'
  | 'conflict'
  | 'invalid'
  | 'unavailable';

export type InvoicingFailure = { kind: InvoicingFailureKind };

export type InvoicingWrite<Input, Output = void> = {
  isPending: Accessor<boolean>;
  run(input: Input): Promise<Result<Output, InvoicingFailure>>;
};

export type AccessSource = InvoicingRead<InvoicingAccess>;

export type SettingsSource = {
  settings: InvoicingRead<InvoicingSettings>;
  save: InvoicingWrite<SettingsInput, InvoicingSettings>;
  /** Turns Billing on or off; the reply is the saved settings. */
  setEnabled: InvoicingWrite<boolean, InvoicingSettings>;
};

export type TaxRatesSource = {
  rates: InvoicingRead<TaxRate[]>;
  create: InvoicingWrite<TaxRateInput, TaxRate>;
  update: InvoicingWrite<{ id: string; input: TaxRateInput }, TaxRate>;
  remove: InvoicingWrite<string>;
};

export type ProductsSource = {
  /**
   * The catalogue, or the part of it matching the search the source was made
   * with, a page at a time. Archived products included; the list filters.
   */
  products: InvoicingList<Product>;
  create: InvoicingWrite<ProductInput, Product>;
  update: InvoicingWrite<{ id: string; input: ProductInput }, Product>;
  setArchived: InvoicingWrite<{ id: string; archived: boolean }, Product>;
};

export type CustomersSource = {
  customers: InvoicingList<Customer>;
  /** Sets up billing for a CRM company. */
  create: InvoicingWrite<{ companyId: string; input: CustomerInput }, Customer>;
};

export type CustomerSource = {
  /** Null once loaded when the company has no billing profile. */
  customer: InvoicingRead<Customer | null>;
  save: InvoicingWrite<CustomerInput, Customer>;
};

export type SitesSource = {
  sites: InvoicingRead<CustomerSite[]>;
  create: InvoicingWrite<CustomerSiteInput, CustomerSite>;
  update: InvoicingWrite<
    { id: string; input: CustomerSiteInput },
    CustomerSite
  >;
  remove: InvoicingWrite<string>;
};

export type CustomerPricesSource = {
  prices: InvoicingRead<CustomerPrice[]>;
  set: InvoicingWrite<{ productId: string; priceMinor: number }, CustomerPrice>;
  clear: InvoicingWrite<string>;
};

export type CompanyPickerSource = {
  companies: Accessor<CompanyRef[]>;
  isLoading: Accessor<boolean>;
  isError: Accessor<boolean>;
};

export type RecurringServicesSource = {
  /** Ended services included, by start date. */
  services: InvoicingRead<RecurringService[]>;
  create: InvoicingWrite<RecurringServiceInput, RecurringService>;
  update: InvoicingWrite<
    { id: string; input: RecurringServiceInput },
    RecurringService
  >;
  /** Sets the last day the service runs. */
  end: InvoicingWrite<{ id: string; endDate: IsoDate }, RecurringService>;
};

export type InvoicesSource = {
  /** The invoices matching the filter the source was made with, a page at a time. */
  invoices: InvoicingList<InvoiceSummary>;
  /** A new draft; the reply is the invoice to open. */
  create: InvoicingWrite<NewInvoiceInput, Invoice>;
};

/**
 * One invoice and its edits. Every edit names the `version` it was made
 * against and resolves with the invoice as it is now; a stale version fails
 * with `conflict` and changes nothing.
 */
export type InvoiceSource = {
  invoice: InvoicingRead<Invoice>;
  events: InvoicingRead<InvoiceEvent[]>;
  updateHeader: InvoicingWrite<
    { version: number; input: InvoiceHeaderInput },
    Invoice
  >;
  addLine: InvoicingWrite<
    { version: number; input: InvoiceLineInput; index?: number },
    Invoice
  >;
  updateLine: InvoicingWrite<
    { version: number; lineId: string; input: InvoiceLineInput },
    Invoice
  >;
  removeLine: InvoicingWrite<{ version: number; lineId: string }, Invoice>;
  moveLine: InvoicingWrite<
    { version: number; lineId: string; toIndex: number },
    Invoice
  >;
  resetLine: InvoicingWrite<{ version: number; lineId: string }, Invoice>;
  /** Deletes the draft. */
  remove: InvoicingWrite<{ version: number }, void>;
};

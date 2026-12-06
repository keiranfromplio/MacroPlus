import { type Accessor, createContext, useContext } from 'solid-js';
import type { InvoiceFilter } from '../core/invoices';
import type {
  AccessSource,
  CompanyPickerSource,
  CustomerPricesSource,
  CustomerSource,
  CustomersSource,
  InvoiceSource,
  InvoicesSource,
  ProductsSource,
  RecurringServicesSource,
  SettingsSource,
  SitesSource,
  TaxRatesSource,
} from './sources';

/**
 * The Billing section's capability contract. Each `create*` is called under
 * the consuming owner, so its subscriptions end with the view that asked.
 * The context imports nothing from production: `invoicing-adapter.ts` builds
 * the real one and `tests/in-memory-invoicing-api.ts` the test one.
 */
export type InvoicingContext = {
  /** The team whose billing is shown; undefined until it is known. */
  teamId: Accessor<string | undefined>;
  createAccess(): AccessSource;
  createSettings(): SettingsSource;
  createTaxRates(): TaxRatesSource;
  /**
   * The catalogue, narrowed on the server to `search` (name or SKU) when it
   * is not empty. Callers that only write omit it.
   */
  createProducts(search?: Accessor<string>): ProductsSource;
  /**
   * Companies with a billing profile, narrowed on the server to `search`
   * (the CRM company's name or domain) when it is not empty.
   */
  createCustomers(search?: Accessor<string>): CustomersSource;
  createCustomer(companyId: Accessor<string>): CustomerSource;
  createSites(companyId: Accessor<string>): SitesSource;
  createCustomerPrices(companyId: Accessor<string>): CustomerPricesSource;
  createRecurringServices(companyId: Accessor<string>): RecurringServicesSource;
  /** The invoices matching `filter`; a new filter starts the list again. */
  createInvoices(filter: Accessor<InvoiceFilter>): InvoicesSource;
  createInvoice(invoiceId: Accessor<string>): InvoiceSource;
  /** CRM companies matching what a picker's field holds. */
  createCompanyPicker(search: Accessor<string>): CompanyPickerSource;
};

const Context = createContext<InvoicingContext>();
export const InvoicingProvider = Context.Provider;

export function useInvoicingContext(): InvoicingContext {
  const context = useContext(Context);
  if (!context) throw new Error('Billing views require an InvoicingProvider');
  return context;
}

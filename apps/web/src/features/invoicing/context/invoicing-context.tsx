import { type Accessor, createContext, useContext } from 'solid-js';
import type {
  AccessSource,
  CompanyPickerSource,
  CustomerPricesSource,
  CustomerSource,
  CustomersSource,
  ProductsSource,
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
  createProducts(): ProductsSource;
  createCustomers(): CustomersSource;
  createCustomer(companyId: Accessor<string>): CustomerSource;
  createSites(companyId: Accessor<string>): SitesSource;
  createCustomerPrices(companyId: Accessor<string>): CustomerPricesSource;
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

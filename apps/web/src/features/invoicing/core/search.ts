import type { CompanyRef, Customer, Product } from './types';

/**
 * Archived products only when asked for. Text search is the server's: it
 * covers the whole catalogue, not just the pages loaded.
 */
export function filterArchivedProducts(
  products: readonly Product[],
  showArchived: boolean
): Product[] {
  return showArchived
    ? [...products]
    : products.filter((product) => !product.archived);
}

/** Companies that can still be set up: those without a billing profile. */
export function companiesWithoutBilling(
  companies: readonly CompanyRef[],
  customers: readonly Customer[]
): CompanyRef[] {
  const billed = new Set(customers.map((customer) => customer.companyId));
  return companies.filter((company) => !billed.has(company.id));
}

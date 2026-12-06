import type { CompanyRef, Customer, Product } from './types';

/** Every whitespace-separated term must appear in some field, ignoring case. */
function matchesTerms(query: string, fields: readonly string[]): boolean {
  const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
  if (terms.length === 0) return true;
  const haystack = fields.join('\n').toLowerCase();
  return terms.every((term) => haystack.includes(term));
}

export function filterCustomers(
  customers: readonly Customer[],
  query: string
): Customer[] {
  return customers.filter((customer) =>
    matchesTerms(query, [
      customer.companyName,
      customer.taxNumber,
      ...customer.billingEmailsTo,
      ...customer.billingEmailsCc,
    ])
  );
}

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

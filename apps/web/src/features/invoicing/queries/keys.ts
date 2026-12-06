import { createQueryKeys } from '@lukemorales/query-key-factory';
import type { InvoiceFilter } from '../core/invoices';

// Every key starts with the team, so a team switch never shows another team's
// billing data.
export const invoicingKeys = createQueryKeys('invoicing', {
  access: (teamId: string | undefined) => [teamId],
  settings: (teamId: string | undefined) => [teamId],
  taxRates: (teamId: string | undefined) => [teamId],
  // The team's key is the prefix of every search of its catalogue, so a
  // write can reach all of them.
  products: (teamId: string | undefined) => ({
    queryKey: [teamId],
    contextQueries: { search: (search: string) => [search] },
  }),
  // The team's key is the prefix of every search of its customers.
  customers: (teamId: string | undefined) => ({
    queryKey: [teamId],
    contextQueries: { search: (search: string) => [search] },
  }),
  customer: (teamId: string | undefined, companyId: string) => [
    teamId,
    companyId,
  ],
  sites: (teamId: string | undefined, companyId: string) => [teamId, companyId],
  customerPrices: (teamId: string | undefined, companyId: string) => [
    teamId,
    companyId,
  ],
  recurringServices: (teamId: string | undefined, companyId: string) => [
    teamId,
    companyId,
  ],
  // The team's key is the prefix of every filter of its invoice lists.
  invoices: (teamId: string | undefined) => ({
    queryKey: [teamId],
    contextQueries: { list: (filter: InvoiceFilter) => [filter] },
  }),
  invoice: (teamId: string | undefined, invoiceId: string) => ({
    queryKey: [teamId, invoiceId],
    contextQueries: { events: null },
  }),
});

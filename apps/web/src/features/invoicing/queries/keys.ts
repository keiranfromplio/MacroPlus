import { createQueryKeys } from '@lukemorales/query-key-factory';

// Every key starts with the team, so a team switch never shows another team's
// billing data.
export const invoicingKeys = createQueryKeys('invoicing', {
  access: (teamId: string | undefined) => [teamId],
  settings: (teamId: string | undefined) => [teamId],
  taxRates: (teamId: string | undefined) => [teamId],
  products: (teamId: string | undefined) => [teamId],
  customers: (teamId: string | undefined) => [teamId],
  customer: (teamId: string | undefined, companyId: string) => [
    teamId,
    companyId,
  ],
  sites: (teamId: string | undefined, companyId: string) => [teamId, companyId],
  customerPrices: (teamId: string | undefined, companyId: string) => [
    teamId,
    companyId,
  ],
});

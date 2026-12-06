import { useCrmCompanyPickerSearch } from '@app/features/crm/crm-search';
import { isCrmCompanyEntity } from '@entity';
import { useCurrentTeamQuery } from '@queries/team/teams';
import { getGraphqlSoupClient } from '@service-storage/graphql-soup';
import type { InvoicingContext } from './context/invoicing-context';
import type { CompanyRef } from './core/types';
import { createInvoicingContextFromApi } from './queries/create-context';
import { createGraphqlInvoicingApi } from './queries/graphql-api';
import { createGraphqlInvoicesApi } from './queries/graphql-invoices-api';

/**
 * The production composition root for Billing: the invoicing GraphQL API
 * (`queries/graphql-api.ts`) over the app's GraphQL client, the current team
 * and the CRM company search. There is no in-memory fallback; the test api
 * lives under `tests/`.
 */

/** Built once per mounted Billing view, under its owner. */
export function createProductionInvoicingContext(): InvoicingContext {
  const team = useCurrentTeamQuery();
  // Step 2's `InvoicesApi` is not wired to a service yet: see
  // `queries/graphql-invoices-api.ts`, the one place to connect it.
  const api = {
    ...createGraphqlInvoicingApi(getGraphqlSoupClient),
    ...createGraphqlInvoicesApi(getGraphqlSoupClient),
  };
  return createInvoicingContextFromApi({
    api,
    teamId: () => (team.isSuccess ? team.data?.team.id : undefined),
    createCompanyPicker: (search) => {
      const source = useCrmCompanyPickerSearch(search);
      return {
        companies: () =>
          source.companies().flatMap((entity): CompanyRef[] =>
            isCrmCompanyEntity(entity)
              ? [
                  {
                    id: entity.id,
                    name: entity.name,
                    domain: entity.domains[0]?.domain,
                  },
                ]
              : []
          ),
        isLoading: source.isLoading,
        isError: () => source.error() !== undefined,
      };
    },
  });
}

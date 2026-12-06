import { throwOnErr } from '@core/util/result';
import {
  type QueryClient,
  queryOptions,
  useQuery,
} from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { InvoicesApi } from '../context/invoices-api';
import type { RecurringServicesSource } from '../context/sources';
import type { RecurringService } from '../core/recurring';
import { invoicingKeys } from './keys';
import { createWrite, readOf, replaceIn } from './source-helpers';

function recurringServicesQueryOptions(
  api: InvoicesApi,
  teamId: string | undefined,
  companyId: string
) {
  return queryOptions({
    queryKey: invoicingKeys.recurringServices(teamId, companyId).queryKey,
    queryFn: async ({ signal }) =>
      await throwOnErr(() => api.listRecurringServices(companyId, { signal })),
    enabled: teamId !== undefined,
  });
}

type CompanyScope = { team: string | undefined; companyId: string };

export function createRecurringServicesSource(
  api: InvoicesApi,
  teamId: Accessor<string | undefined>,
  companyId: Accessor<string>
): RecurringServicesSource {
  const query = useQuery(() =>
    recurringServicesQueryOptions(api, teamId(), companyId())
  );
  const scope = (): CompanyScope => ({
    team: teamId(),
    companyId: companyId(),
  });
  const key = ({ team, companyId: company }: CompanyScope) =>
    invoicingKeys.recurringServices(team, company).queryKey;
  // The service changes the customer's open draft in the same step, so the
  // invoice lists and any open invoice are read again.
  const draftsChanged = async (client: QueryClient, { team }: CompanyScope) => {
    await Promise.all([
      client.invalidateQueries({
        queryKey: invoicingKeys.invoices(team).queryKey,
      }),
      client.invalidateQueries({ queryKey: invoicingKeys.invoice._def }),
    ]);
  };
  return {
    services: readOf(query),
    // A new service's place in the start-date order is read again.
    create: createWrite(
      scope,
      ({ companyId: company }, input) =>
        api.createRecurringService(company, input),
      async (client: QueryClient, serviceScope) => {
        await Promise.all([
          client.invalidateQueries({ queryKey: key(serviceScope) }),
          draftsChanged(client, serviceScope),
        ]);
      }
    ),
    update: createWrite(
      scope,
      ({ companyId: company }, { id, input }) =>
        api.updateRecurringService(company, id, input),
      async (client, serviceScope, service) => {
        replaceIn(
          client,
          key(serviceScope),
          service,
          (item: RecurringService) => item.id === service.id
        );
        await draftsChanged(client, serviceScope);
      }
    ),
    end: createWrite(
      scope,
      ({ companyId: company }, { id, endDate }) =>
        api.endRecurringService(company, id, endDate),
      async (client, serviceScope, service) => {
        replaceIn(
          client,
          key(serviceScope),
          service,
          (item: RecurringService) => item.id === service.id
        );
        await draftsChanged(client, serviceScope);
      }
    ),
  };
}

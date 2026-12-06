import { throwOnErr } from '@core/util/result';
import {
  type QueryClient,
  queryOptions,
  useQuery,
} from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { InvoicingAccess, InvoicingApi } from '../context/invoicing-api';
import type {
  AccessSource,
  SettingsSource,
  TaxRatesSource,
} from '../context/sources';
import { invoicingKeys } from './keys';
import { createWrite, readOf } from './source-helpers';

function accessQueryOptions(api: InvoicingApi, teamId: string | undefined) {
  return queryOptions({
    queryKey: invoicingKeys.access(teamId).queryKey,
    queryFn: async ({ signal }): Promise<InvoicingAccess> =>
      await throwOnErr(() => api.getAccess({ signal })),
    enabled: teamId !== undefined,
  });
}

function settingsQueryOptions(api: InvoicingApi, teamId: string | undefined) {
  return queryOptions({
    queryKey: invoicingKeys.settings(teamId).queryKey,
    queryFn: async ({ signal }) =>
      await throwOnErr(() => api.getSettings({ signal })),
    enabled: teamId !== undefined,
  });
}

function taxRatesQueryOptions(api: InvoicingApi, teamId: string | undefined) {
  return queryOptions({
    queryKey: invoicingKeys.taxRates(teamId).queryKey,
    queryFn: async ({ signal }) =>
      await throwOnErr(() => api.listTaxRates({ signal })),
    enabled: teamId !== undefined,
  });
}

export function createAccessSource(
  api: InvoicingApi,
  teamId: Accessor<string | undefined>
): AccessSource {
  return readOf(useQuery(() => accessQueryOptions(api, teamId())));
}

export function createSettingsSource(
  api: InvoicingApi,
  teamId: Accessor<string | undefined>
): SettingsSource {
  const query = useQuery(() => settingsQueryOptions(api, teamId()));
  return {
    settings: readOf(query),
    save: createWrite(
      teamId,
      (_team, input) => api.saveSettings(input),
      (client, team, saved) => {
        client.setQueryData(invoicingKeys.settings(team).queryKey, saved);
      }
    ),
  };
}

export function createTaxRatesSource(
  api: InvoicingApi,
  teamId: Accessor<string | undefined>
): TaxRatesSource {
  const query = useQuery(() => taxRatesQueryOptions(api, teamId()));
  // Products and the settings name a rate, so a rate change refreshes both.
  const refresh = async (client: QueryClient, team: string | undefined) => {
    await Promise.all([
      client.invalidateQueries({
        queryKey: invoicingKeys.taxRates(team).queryKey,
      }),
      client.invalidateQueries({
        queryKey: invoicingKeys.settings(team).queryKey,
      }),
      client.invalidateQueries({
        queryKey: invoicingKeys.products(team).queryKey,
      }),
    ]);
  };
  return {
    rates: readOf(query),
    create: createWrite(
      teamId,
      (_team, input) => api.createTaxRate(input),
      refresh
    ),
    update: createWrite(
      teamId,
      (_team, { id, input }) => api.updateTaxRate(id, input),
      refresh
    ),
    remove: createWrite(teamId, (_team, id) => api.deleteTaxRate(id), refresh),
  };
}

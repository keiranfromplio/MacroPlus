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
import type { TaxRate } from '../core/types';
import { invoicingKeys } from './keys';
import { createWrite, readOf, removeFrom, replaceIn } from './source-helpers';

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
    setEnabled: createWrite(
      teamId,
      (_team, enabled) => api.setInvoicingEnabled(enabled),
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
  const key = (team: string | undefined) =>
    invoicingKeys.taxRates(team).queryKey;
  // Products and settings name a rate by id, and a rate in use can't be
  // deleted, so a rate write changes only this list. A new rate's place in
  // the server's order is read again; a change or delete patches the list.
  return {
    rates: readOf(query),
    create: createWrite(
      teamId,
      (_team, input) => api.createTaxRate(input),
      async (client: QueryClient, team) => {
        await client.invalidateQueries({ queryKey: key(team) });
      }
    ),
    update: createWrite(
      teamId,
      (_team, { id, input }) => api.updateTaxRate(id, input),
      (client, team, rate) => {
        replaceIn(
          client,
          key(team),
          rate,
          (item: TaxRate) => item.id === rate.id
        );
      }
    ),
    remove: createWrite(
      teamId,
      (_team, id) => api.deleteTaxRate(id),
      (client, team, _output, id) => {
        removeFrom(client, key(team), (item: TaxRate) => item.id === id);
      }
    ),
  };
}

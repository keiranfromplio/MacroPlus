import { throwOnErr } from '@core/util/result';
import {
  infiniteQueryOptions,
  type QueryClient,
  queryOptions,
  useInfiniteQuery,
  useQuery,
} from '@tanstack/solid-query';
import type { Accessor } from 'solid-js';
import type { InvoicesApi } from '../context/invoices-api';
import type { InvoiceSource, InvoicesSource } from '../context/sources';
import {
  type Invoice,
  type InvoiceFilter,
  type InvoiceSummary,
  summaryOf,
} from '../core/invoices';
import { invoicingKeys } from './keys';
import { removeFromAllPages, replaceInAllPages } from './pages';
import { createWrite, listOf, nextCursorOf, readOf } from './source-helpers';

function invoicesQueryOptions(
  api: InvoicesApi,
  teamId: string | undefined,
  filter: InvoiceFilter
) {
  return infiniteQueryOptions({
    queryKey: invoicingKeys.invoices(teamId)._ctx.list(filter).queryKey,
    queryFn: async ({ signal, pageParam }) =>
      await throwOnErr(() =>
        api.listInvoices({ signal, after: pageParam, filter })
      ),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: nextCursorOf<InvoiceSummary>,
    // A new filter keeps the rows on screen until its own arrive, but never
    // another team's.
    placeholderData: (previous, previousQuery) =>
      previousQuery?.queryKey[2] === teamId ? previous : undefined,
    enabled: teamId !== undefined,
  });
}

function invoiceQueryOptions(
  api: InvoicesApi,
  teamId: string | undefined,
  invoiceId: string
) {
  return queryOptions({
    queryKey: invoicingKeys.invoice(teamId, invoiceId).queryKey,
    queryFn: async ({ signal }) =>
      await throwOnErr(() => api.getInvoice(invoiceId, { signal })),
    enabled: teamId !== undefined,
  });
}

function invoiceEventsQueryOptions(
  api: InvoicesApi,
  teamId: string | undefined,
  invoiceId: string
) {
  return queryOptions({
    queryKey: invoicingKeys.invoice(teamId, invoiceId)._ctx.events.queryKey,
    queryFn: async ({ signal }) =>
      await throwOnErr(() => api.listInvoiceEvents(invoiceId, { signal })),
    enabled: teamId !== undefined,
  });
}

export function createInvoicesSource(
  api: InvoicesApi,
  teamId: Accessor<string | undefined>,
  filter: Accessor<InvoiceFilter>
): InvoicesSource {
  const query = useInfiniteQuery(() =>
    invoicesQueryOptions(api, teamId(), filter())
  );
  return {
    invoices: listOf(query),
    // A new draft joins the lists at a place only the server knows, so they
    // are read again; the editor takes the reply.
    create: createWrite(
      teamId,
      (_team, input) => api.createInvoice(input),
      async (client, team, invoice) => {
        client.setQueryData(
          invoicingKeys.invoice(team, invoice.id).queryKey,
          invoice
        );
        await client.invalidateQueries({
          queryKey: invoicingKeys.invoices(team).queryKey,
        });
      }
    ),
  };
}

type InvoiceScope = { team: string | undefined; invoiceId: string };

/**
 * An edit's reply is the invoice as it now is: it replaces the open invoice
 * and the row of every cached list, and the trail grows by an entry.
 */
async function applyInvoice(
  client: QueryClient,
  { team, invoiceId }: InvoiceScope,
  invoice: Invoice
) {
  client.setQueryData(invoicingKeys.invoice(team, invoiceId).queryKey, invoice);
  replaceInAllPages(
    client,
    invoicingKeys.invoices(team).queryKey,
    summaryOf(invoice),
    (item: InvoiceSummary) => item.id === invoice.id
  );
  await client.invalidateQueries({
    queryKey: invoicingKeys.invoice(team, invoiceId)._ctx.events.queryKey,
  });
}

export function createInvoiceSource(
  api: InvoicesApi,
  teamId: Accessor<string | undefined>,
  invoiceId: Accessor<string>
): InvoiceSource {
  const invoice = useQuery(() =>
    invoiceQueryOptions(api, teamId(), invoiceId())
  );
  const events = useQuery(() =>
    invoiceEventsQueryOptions(api, teamId(), invoiceId())
  );
  const scope = (): InvoiceScope => ({
    team: teamId(),
    invoiceId: invoiceId(),
  });
  return {
    invoice: readOf(invoice),
    events: readOf(events),
    updateHeader: createWrite(
      scope,
      ({ invoiceId: id }, { version, input }) =>
        api.updateInvoiceHeader(id, version, input),
      applyInvoice
    ),
    addLine: createWrite(
      scope,
      ({ invoiceId: id }, { version, input, index }) =>
        api.addInvoiceLine(id, version, input, index),
      applyInvoice
    ),
    updateLine: createWrite(
      scope,
      ({ invoiceId: id }, { version, lineId, input }) =>
        api.updateInvoiceLine(id, version, lineId, input),
      applyInvoice
    ),
    removeLine: createWrite(
      scope,
      ({ invoiceId: id }, { version, lineId }) =>
        api.removeInvoiceLine(id, version, lineId),
      applyInvoice
    ),
    moveLine: createWrite(
      scope,
      ({ invoiceId: id }, { version, lineId, toIndex }) =>
        api.moveInvoiceLine(id, version, lineId, toIndex),
      applyInvoice
    ),
    resetLine: createWrite(
      scope,
      ({ invoiceId: id }, { version, lineId }) =>
        api.resetInvoiceLine(id, version, lineId),
      applyInvoice
    ),
    remove: createWrite(
      scope,
      ({ invoiceId: id }, { version }) => api.deleteInvoice(id, version),
      // The open invoice's own entry is left to be collected: removing it
      // under the view that still shows it would read a deleted invoice.
      (client, { team, invoiceId: id }) => {
        removeFromAllPages(
          client,
          invoicingKeys.invoices(team).queryKey,
          (item: InvoiceSummary) => item.id === id
        );
      }
    ),
  };
}

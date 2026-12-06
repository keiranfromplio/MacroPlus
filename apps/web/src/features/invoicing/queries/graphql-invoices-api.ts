import type { Client } from '@urql/core';
import { err } from 'neverthrow';
import type { InvoicesApi } from '../context/invoices-api';
import type { InvoicingCall } from '../context/invoicing-api';

/*
 * ==========================================================================
 * NOT WIRED: THE ONE SEAM FOR STEP 2.
 *
 * `InvoicesApi` (recurring services, draft invoices and their edits) has no
 * backend yet. Each method below is the single place to connect it: when the
 * GraphQL documents exist, replace `notWired(...)` with the same shape
 * `graphql-api.ts` uses (a `query`/`mutation` call, then `toRecurringService`,
 * `toInvoice` and friends mapping the schema's types into `core/`), and keep
 * the contract in `context/invoices-api.ts` as it is, so nothing above this
 * file changes.
 *
 * Until then every call fails with `UNAVAILABLE`, so the recurring services,
 * Invoices and editor views show their load-failed state against the real
 * service. There is no fallback to the in-memory api, which lives under
 * `tests/` and is never imported here.
 * ==========================================================================
 */

/** The failure every unwired call returns, so the views say "unavailable". */
function notWired<T>(operation: string): InvoicingCall<T> {
  return Promise.resolve(
    err([
      {
        code: 'UNAVAILABLE' as const,
        message: `${operation} is not connected to the invoicing service yet`,
      },
    ])
  );
}

/** Takes the client the real implementation will query with. */
export function createGraphqlInvoicesApi(_client: () => Client): InvoicesApi {
  return {
    listRecurringServices: () => notWired('listRecurringServices'),
    createRecurringService: () => notWired('createRecurringService'),
    updateRecurringService: () => notWired('updateRecurringService'),
    endRecurringService: () => notWired('endRecurringService'),

    listInvoices: () => notWired('listInvoices'),
    getInvoice: () => notWired('getInvoice'),
    listInvoiceEvents: () => notWired('listInvoiceEvents'),

    createInvoice: () => notWired('createInvoice'),
    updateInvoiceHeader: () => notWired('updateInvoiceHeader'),
    addInvoiceLine: () => notWired('addInvoiceLine'),
    updateInvoiceLine: () => notWired('updateInvoiceLine'),
    removeInvoiceLine: () => notWired('removeInvoiceLine'),
    moveInvoiceLine: () => notWired('moveInvoiceLine'),
    resetInvoiceLine: () => notWired('resetInvoiceLine'),
    deleteInvoice: () => notWired('deleteInvoice'),
  };
}

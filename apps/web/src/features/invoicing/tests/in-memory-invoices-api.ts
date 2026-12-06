import type { ResultError } from '@core/util/result';
import { err, ok } from 'neverthrow';
import type { InvoicesApi, InvoicesPageOptions } from '../context/invoices-api';
import type {
  InvoicingCall,
  InvoicingErrorCode,
  InvoicingPage,
} from '../context/invoicing-api';
import {
  type Invoice,
  type InvoiceEvent,
  type InvoiceEventKind,
  type InvoiceLine,
  type InvoiceLineInput,
  type InvoiceSummary,
  invoiceTotals,
  summaryOf,
} from '../core/invoices';
import type { RecurringService } from '../core/recurring';
import type { InvoicingSettings, Product, TaxRate } from '../core/types';

/**
 * TEST AND BROWSER-FIXTURE ONLY. The step 2 half of the in-memory api: the
 * recurring services and invoices the editor works on, without a service.
 * Never a production fallback; `architecture.test.ts` keeps it out of
 * production imports.
 *
 * It mirrors the rules the contract states: invoices page newest issue date
 * first by keyset, only a draft can be edited or deleted, and every edit
 * names the version it was made against or fails with `CONFLICT` and changes
 * nothing. Names here are invented.
 */

export type InMemoryInvoicesSeed = {
  /** Items per list page; 50 by default. */
  pageSize?: number;
  invoices?: Invoice[];
  recurringServices?: RecurringService[];
  events?: Record<string, InvoiceEvent[]>;
};

/** What the invoices need to know from the rest of the in-memory service. */
export type InMemoryInvoicesLookup = {
  settings(): InvoicingSettings;
  taxRates(): TaxRate[];
  companyName(companyId: string): string;
  siteName(siteId: string): string | null;
  product(productId: string): Product | undefined;
};

const CURSOR_SEPARATOR = '\u0000';

function failure(code: InvoicingErrorCode): ResultError<InvoicingErrorCode>[] {
  return [{ code, message: code }];
}

const done = <T>(value: T): InvoicingCall<T> => Promise.resolve(ok(value));
const fail = <T>(code: InvoicingErrorCode): InvoicingCall<T> =>
  Promise.resolve(err(failure(code)));

/** Newest issue date first, then by id; the cursor names the last row of the page before. */
function invoicesPage(
  invoices: InvoiceSummary[],
  options: InvoicesPageOptions,
  size: number
): InvoicingPage<InvoiceSummary> {
  const { filter } = options;
  const sorted = invoices
    .filter(
      (invoice) =>
        (filter.status === null || invoice.status === filter.status) &&
        (filter.companyId === null || invoice.companyId === filter.companyId) &&
        (filter.issuedFrom === null ||
          invoice.issueDate >= filter.issuedFrom) &&
        (filter.issuedTo === null || invoice.issueDate <= filter.issuedTo)
    )
    .sort(
      (a, b) =>
        b.issueDate.localeCompare(a.issueDate) || a.id.localeCompare(b.id)
    );
  const [afterDate, afterId] = options.after?.split(CURSOR_SEPARATOR) ?? [];
  const rest =
    afterDate === undefined || afterId === undefined
      ? sorted
      : sorted.filter(
          (invoice) =>
            invoice.issueDate < afterDate ||
            (invoice.issueDate === afterDate && invoice.id > afterId)
        );
  const items = rest.slice(0, size);
  const last = items.at(-1);
  return {
    items,
    nextCursor:
      last && rest.length > size
        ? `${last.issueDate}${CURSOR_SEPARATOR}${last.id}`
        : null,
  };
}

export function createInMemoryInvoices(
  seed: InMemoryInvoicesSeed,
  lookup: InMemoryInvoicesLookup
) {
  let invoices = [...(seed.invoices ?? [])];
  let services = [...(seed.recurringServices ?? [])];
  const events = new Map<string, InvoiceEvent[]>(
    Object.entries(seed.events ?? {})
  );
  const pageSize = seed.pageSize ?? 50;
  let nextId = 1;
  const newId = (prefix: string) => `${prefix}-${nextId++}`;

  const record = (invoiceId: string, kind: InvoiceEventKind, detail = '') => {
    const entry: InvoiceEvent = {
      id: newId('event'),
      kind,
      at: '2027-01-01T09:00:00Z',
      actorId: 'macro|admin@example.com',
      detail,
    };
    events.set(invoiceId, [...(events.get(invoiceId) ?? []), entry]);
  };

  const withTotal = (invoice: Invoice): Invoice => ({
    ...invoice,
    totalMinor: invoiceTotals(invoice.lines, lookup.taxRates()).totalMinor,
  });

  /** Applies an edit to a draft at the version the caller saw, or refuses it. */
  const edit = (
    invoiceId: string,
    version: number,
    kind: InvoiceEventKind,
    change: (invoice: Invoice) => Invoice | undefined,
    detail = ''
  ): InvoicingCall<Invoice> => {
    const current = invoices.find((invoice) => invoice.id === invoiceId);
    if (!current) return fail('NOT_FOUND');
    if (current.status !== 'draft' || current.version !== version) {
      return fail('CONFLICT');
    }
    const changed = change(current);
    if (!changed) return fail('NOT_FOUND');
    const saved = withTotal({ ...changed, version: version + 1 });
    invoices = invoices.map((invoice) =>
      invoice.id === invoiceId ? saved : invoice
    );
    record(invoiceId, kind, detail);
    return done(saved);
  };

  const lineFrom = (id: string, input: InvoiceLineInput): InvoiceLine =>
    input.kind === 'text'
      ? {
          id,
          kind: 'text',
          siteId: null,
          description: input.description,
          productId: null,
          quantityMilli: 0,
          unitPriceMinor: 0,
          taxRateId: null,
          recurring: null,
        }
      : {
          id,
          kind: input.kind,
          siteId: null,
          description: input.description,
          productId: input.productId,
          quantityMilli: input.quantityMilli,
          unitPriceMinor: input.unitPriceMinor,
          taxRateId: input.taxRateId,
          recurring: null,
        };

  const api: InvoicesApi = {
    listRecurringServices: (companyId) =>
      done(
        services
          .filter((service) => service.companyId === companyId)
          .sort((a, b) => a.startDate.localeCompare(b.startDate))
      ),
    createRecurringService: (companyId, input) => {
      const product = lookup.product(input.productId);
      if (!product) return fail('NOT_FOUND');
      const service: RecurringService = {
        id: newId('service'),
        companyId,
        product,
        siteId: input.siteId,
        description: input.description,
        quantityMilli: input.quantityMilli,
        priceOverrideMinor: input.priceOverrideMinor,
        interval: input.interval,
        billInAdvance: input.billInAdvance,
        startDate: input.startDate,
        endDate: input.endDate,
      };
      services = [...services, service];
      return done(service);
    },
    updateRecurringService: (companyId, serviceId, input) => {
      const existing = services.find(
        (service) => service.id === serviceId && service.companyId === companyId
      );
      const product = lookup.product(input.productId);
      if (!existing || !product) return fail('NOT_FOUND');
      const service: RecurringService = { ...existing, ...input, product };
      services = services.map((item) =>
        item.id === serviceId ? service : item
      );
      return done(service);
    },
    endRecurringService: (companyId, serviceId, endDate) => {
      const existing = services.find(
        (service) => service.id === serviceId && service.companyId === companyId
      );
      if (!existing) return fail('NOT_FOUND');
      if (endDate < existing.startDate) return fail('INVALID');
      const service = { ...existing, endDate };
      services = services.map((item) =>
        item.id === serviceId ? service : item
      );
      return done(service);
    },

    listInvoices: (options) =>
      done(invoicesPage(invoices.map(summaryOf), options, pageSize)),
    getInvoice: (invoiceId) => {
      const invoice = invoices.find((item) => item.id === invoiceId);
      return invoice ? done(invoice) : fail('NOT_FOUND');
    },
    listInvoiceEvents: (invoiceId) => done([...(events.get(invoiceId) ?? [])]),

    createInvoice: (input) => {
      const invoice: Invoice = {
        id: newId('inv'),
        companyId: input.companyId,
        companyName: lookup.companyName(input.companyId),
        siteId: input.siteId,
        siteName: input.siteId ? lookup.siteName(input.siteId) : null,
        status: 'draft',
        oneOff: true,
        number: null,
        issueDate: input.issueDate,
        dueDate: input.dueDate,
        currency: lookup.settings().currency ?? 'USD',
        totalMinor: 0,
        version: 1,
        lines: [],
      };
      invoices = [...invoices, invoice];
      record(invoice.id, 'drafted');
      return done(invoice);
    },
    updateInvoiceHeader: (invoiceId, version, input) =>
      edit(invoiceId, version, 'header-edited', (invoice) => ({
        ...invoice,
        siteId: input.siteId,
        siteName: input.siteId ? lookup.siteName(input.siteId) : null,
        issueDate: input.issueDate,
        dueDate: input.dueDate,
      })),
    addInvoiceLine: (invoiceId, version, input, index) =>
      edit(
        invoiceId,
        version,
        'line-added',
        (invoice) => {
          const lines = [...invoice.lines];
          lines.splice(
            index ?? lines.length,
            0,
            lineFrom(newId('line'), input)
          );
          return { ...invoice, lines };
        },
        input.description
      ),
    updateInvoiceLine: (invoiceId, version, lineId, input) =>
      edit(
        invoiceId,
        version,
        'line-edited',
        (invoice) => {
          if (!invoice.lines.some((line) => line.id === lineId)) {
            return undefined;
          }
          return {
            ...invoice,
            lines: invoice.lines.map((line) =>
              line.id === lineId
                ? {
                    ...lineFrom(lineId, input),
                    recurring: line.recurring && {
                      ...line.recurring,
                      handEdited: true,
                    },
                    kind: line.kind === 'recurring' ? 'recurring' : input.kind,
                  }
                : line
            ),
          };
        },
        input.description
      ),
    removeInvoiceLine: (invoiceId, version, lineId) => {
      const line = invoices
        .find((invoice) => invoice.id === invoiceId)
        ?.lines.find((item) => item.id === lineId);
      // The service decides what is billed; drafting would add it back.
      if (line?.kind === 'recurring') return fail('CONFLICT');
      return edit(invoiceId, version, 'line-removed', (invoice) =>
        invoice.lines.some((item) => item.id === lineId)
          ? {
              ...invoice,
              lines: invoice.lines.filter((item) => item.id !== lineId),
            }
          : undefined
      );
    },
    moveInvoiceLine: (invoiceId, version, lineId, toIndex) =>
      edit(invoiceId, version, 'lines-reordered', (invoice) => {
        const from = invoice.lines.findIndex((line) => line.id === lineId);
        if (from < 0) return undefined;
        const lines = [...invoice.lines];
        const [moved] = lines.splice(from, 1);
        if (moved) lines.splice(toIndex, 0, moved);
        return { ...invoice, lines };
      }),
    resetInvoiceLine: (invoiceId, version, lineId) =>
      edit(invoiceId, version, 'line-reset', (invoice) => {
        const target = invoice.lines.find((line) => line.id === lineId);
        if (!target?.recurring) return undefined;
        const { recurring } = target;
        return {
          ...invoice,
          lines: invoice.lines.map((line) =>
            line.id === lineId
              ? {
                  ...line,
                  unitPriceMinor: recurring.servicePriceMinor,
                  recurring: { ...recurring, handEdited: false },
                }
              : line
          ),
        };
      }),
    deleteInvoice: (invoiceId, version) => {
      const current = invoices.find((invoice) => invoice.id === invoiceId);
      if (!current) return fail('NOT_FOUND');
      if (current.status !== 'draft' || current.version !== version) {
        return fail('CONFLICT');
      }
      invoices = invoices.filter((invoice) => invoice.id !== invoiceId);
      events.delete(invoiceId);
      return done(undefined);
    },
  };

  return {
    api,
    /** Simulates someone else saving the invoice, so the caller's version is stale. */
    touchInvoice(invoiceId: string) {
      invoices = invoices.map((invoice) =>
        invoice.id === invoiceId
          ? { ...invoice, version: invoice.version + 1 }
          : invoice
      );
    },
  };
}

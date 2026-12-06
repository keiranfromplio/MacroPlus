import { beginInteraction } from '@app/observability/flow';
import { fireAndForget } from '@core/util/fireAndForget';
import { err, type Result } from 'neverthrow';
import { type Accessor, createMemo, createSignal } from 'solid-js';
import { useInvoicingContext } from '../context/invoicing-context';
import type { InvoicingFailure } from '../context/sources';
import { isIsoDate } from '../core/dates';
import {
  followedDueDate,
  type Invoice,
  type InvoiceEvent,
  type InvoiceHeaderInput,
  type InvoiceLine,
  type InvoiceLineInput,
  type InvoiceTotals,
  invoiceTotals,
  isEditableStatus,
} from '../core/invoices';
import { newLinePrice } from '../core/price';
import type {
  CustomerSite,
  InvoicingSettings,
  Product,
  TaxRate,
} from '../core/types';
import { type ReadView, readView } from './read-state';

export type InvoiceViewData = {
  invoice: Invoice;
  settings: InvoicingSettings;
  taxRates: TaxRate[];
  sites: CustomerSite[];
  /** Computed here from the lines, whatever the service sent. */
  totals: InvoiceTotals;
  /** Only a draft can be edited. */
  editable: boolean;
};

/** An invoice and what it shows beside its lines: the trail and the totals. */
export type InvoicePage = {
  view: Accessor<ReadView<InvoiceViewData>>;
  events: Accessor<ReadView<InvoiceEvent[]>>;
  refetch(): void;
};

export function createInvoicePage(invoiceId: Accessor<string>): InvoicePage {
  const context = useInvoicingContext();
  const source = context.createInvoice(invoiceId);
  const settings = context.createSettings();
  const rates = context.createTaxRates();
  // The customer is known once the invoice has loaded.
  const companyId = createMemo(() => source.invoice.data()?.companyId ?? '');
  const sites = context.createSites(companyId);

  const view = createMemo<ReadView<InvoiceViewData>>(() => {
    const invoice = source.invoice.data();
    const saved = settings.settings.data();
    const taxRates = rates.rates.data();
    const siteList = sites.sites.data();
    if (invoice && saved && taxRates && siteList) {
      return {
        t: 'ready',
        data: {
          invoice,
          settings: saved,
          taxRates,
          sites: siteList,
          totals: invoiceTotals(invoice.lines, taxRates),
          editable: isEditableStatus(invoice.status),
        },
      };
    }
    const failed =
      source.invoice.isError() ||
      settings.settings.isError() ||
      rates.rates.isError() ||
      sites.sites.isError();
    return failed ? { t: 'error' } : { t: 'loading' };
  });

  return {
    view,
    events: createMemo(() => readView(source.events)),
    refetch: () => {
      fireAndForget(source.invoice.refetch(), 'invoicing.refetch');
      fireAndForget(settings.settings.refetch(), 'invoicing.refetch');
      fireAndForget(rates.rates.refetch(), 'invoicing.refetch');
      fireAndForget(sites.sites.refetch(), 'invoicing.refetch');
    },
  };
}

/** Why the editor stopped and what it did about it. */
export type EditorNotice =
  | { t: 'conflict' }
  | { t: 'failed'; failure: InvoicingFailure };

export type InvoiceEditor = {
  /** Edits are being sent. */
  isSaving: Accessor<boolean>;
  /** Set after an edit was refused; cleared by the next accepted one. */
  notice: Accessor<EditorNotice | undefined>;
  dismissNotice(): void;
  updateHeader(
    invoice: Invoice,
    change: Partial<InvoiceHeaderInput>
  ): Promise<Result<Invoice, InvoicingFailure>>;
  addLine(
    input: InvoiceLineInput,
    index?: number
  ): Promise<Result<Invoice, InvoicingFailure>>;
  /** Adds a priced line for the product, at the customer's price for it. */
  addProductLine(product: Product): Promise<Result<Invoice, InvoicingFailure>>;
  updateLine(
    lineId: string,
    input: InvoiceLineInput
  ): Promise<Result<Invoice, InvoicingFailure>>;
  removeLine(lineId: string): Promise<Result<Invoice, InvoicingFailure>>;
  moveLine(
    lineId: string,
    toIndex: number
  ): Promise<Result<Invoice, InvoicingFailure>>;
  /** Puts a recurring line back on the price of its service. */
  resetLine(line: InvoiceLine): Promise<Result<Invoice, InvoicingFailure>>;
  deleteDraft(): Promise<Result<void, InvoicingFailure>>;
};

/**
 * The edits to one open invoice. They go to the service one at a time, each
 * against the version the one before it returned, so two quick edits never
 * collide with each other. When the service refuses a version because the
 * invoice changed elsewhere, nothing is overwritten: the edits still queued
 * are dropped, the invoice is read again, and `notice` says so.
 */
export function createInvoiceEditor(
  invoiceId: Accessor<string>,
  options: { onDeleted(): void }
): InvoiceEditor {
  const context = useInvoicingContext();
  const source = context.createInvoice(invoiceId);
  const prices = context.createCustomerPrices(
    () => source.invoice.data()?.companyId ?? ''
  );
  const settings = context.createSettings();
  const customer = context.createCustomer(
    () => source.invoice.data()?.companyId ?? ''
  );
  const [queued, setQueued] = createSignal(0);
  const [notice, setNotice] = createSignal<EditorNotice>();

  let tail: Promise<unknown> = Promise.resolve();
  // Bumped on a conflict: an edit queued under an older generation was made
  // against an invoice that is gone, and is dropped instead of sent.
  let generation = 0;

  const enqueue = async <Output>(
    operation: string,
    call: (version: number) => Promise<Result<Output, InvoicingFailure>>
  ): Promise<Result<Output, InvoicingFailure>> => {
    const queuedIn = generation;
    const previous = tail;
    setQueued((count) => count + 1);
    const job = (async () => {
      await previous;
      try {
        const current = source.invoice.data();
        if (queuedIn !== generation || !current) {
          return err<Output, InvoicingFailure>({ kind: 'conflict' });
        }
        const interaction = beginInteraction(`invoicing.invoice.${operation}`, {
          attributes: {
            invoiceId: invoiceId(),
            lineCount: current.lines.length,
          },
        });
        try {
          const result = await call(current.version);
          if (result.isErr()) {
            if (result.error.kind === 'conflict') {
              generation += 1;
              setNotice({ t: 'conflict' });
              await Promise.all([
                source.invoice.refetch(),
                source.events.refetch(),
              ]);
            } else {
              setNotice({ t: 'failed', failure: result.error });
            }
          } else {
            setNotice(undefined);
          }
          return result;
        } finally {
          interaction.end();
        }
      } finally {
        setQueued((count) => count - 1);
      }
    })();
    tail = job;
    return await job;
  };

  const dueDay = () => settings.settings.data()?.dueDayOfMonth ?? 20;

  return {
    isSaving: () => queued() > 0,
    notice,
    dismissNotice: () => setNotice(undefined),
    updateHeader: (invoice, change) => {
      const next: InvoiceHeaderInput = {
        siteId: invoice.siteId,
        issueDate: invoice.issueDate,
        dueDate: invoice.dueDate,
        ...change,
      };
      // The due date follows a moved issue date unless it was chosen.
      if (
        change.issueDate !== undefined &&
        change.dueDate === undefined &&
        isIsoDate(change.issueDate)
      ) {
        next.dueDate = followedDueDate(
          invoice,
          change.issueDate,
          dueDay(),
          customer.customer.data()?.dueDayOverride ?? null
        );
      }
      return enqueue('update_header', (version) =>
        source.updateHeader.run({ version, input: next })
      );
    },
    addLine: (input, index) =>
      enqueue('add_line', (version) =>
        source.addLine.run({ version, input, index })
      ),
    addProductLine: (product) =>
      enqueue('add_line', (version) =>
        source.addLine.run({
          version,
          input: {
            kind: product.kind === 'labour' ? 'labour' : 'product',
            productId: product.id,
            description: product.name,
            quantityMilli: 1000,
            unitPriceMinor: newLinePrice(product, prices.prices.data() ?? [])
              .priceMinor,
            taxRateId:
              product.taxRateId ??
              settings.settings.data()?.defaultTaxRateId ??
              null,
          },
        })
      ),
    updateLine: (lineId, input) =>
      enqueue('update_line', (version) =>
        source.updateLine.run({ version, lineId, input })
      ),
    removeLine: (lineId) =>
      enqueue('remove_line', (version) =>
        source.removeLine.run({ version, lineId })
      ),
    moveLine: (lineId, toIndex) =>
      enqueue('move_line', (version) =>
        source.moveLine.run({ version, lineId, toIndex })
      ),
    resetLine: (line) =>
      enqueue('reset_line', (version) =>
        source.resetLine.run({ version, lineId: line.id })
      ),
    deleteDraft: async () => {
      const result = await enqueue('delete', (version) =>
        source.remove.run({ version })
      );
      if (result.isOk()) options.onDeleted();
      return result;
    },
  };
}

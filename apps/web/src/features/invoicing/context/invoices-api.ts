import type { IsoDate } from '../core/dates';
import type {
  Invoice,
  InvoiceEvent,
  InvoiceFilter,
  InvoiceHeaderInput,
  InvoiceLineInput,
  InvoiceSummary,
  NewInvoiceInput,
} from '../core/invoices';
import type {
  RecurringService,
  RecurringServiceInput,
} from '../core/recurring';
import type {
  InvoicingCall,
  InvoicingPage,
  InvoicingPageOptions,
  InvoicingReadOptions,
} from './invoicing-api';

/**
 * What step 2 (recurring services, drafts and the invoice editor) asks of the
 * invoicing service, in the feature's vocabulary, beside `InvoicingApi`.
 *
 * Invoice edits are optimistic-concurrency writes: each names the `version`
 * of the invoice it was made against and returns the invoice as it is now.
 * The service answers `CONFLICT` when that version is stale (or the invoice is
 * no longer a draft), and the editor then reloads and tells the person rather
 * than overwriting. Dates are `YYYY-MM-DD` in the team's time zone; amounts are
 * integer minor units and quantities thousandths, as in step 1.
 *
 * Only drafts can be created or edited here. Approve, send and void arrive
 * with step 3 and are not part of this contract.
 */

export type InvoicesPageOptions = InvoicingPageOptions & {
  filter: InvoiceFilter;
};

export type InvoicesApi = {
  /** A customer's recurring services, ended ones included, by start date. */
  listRecurringServices(
    companyId: string,
    options?: InvoicingReadOptions
  ): InvoicingCall<RecurringService[]>;
  createRecurringService(
    companyId: string,
    input: RecurringServiceInput
  ): InvoicingCall<RecurringService>;
  /** Changing a service updates the customer's open draft in the same step. */
  updateRecurringService(
    companyId: string,
    serviceId: string,
    input: RecurringServiceInput
  ): InvoicingCall<RecurringService>;
  /** Sets the last day the service runs; its final period still bills. */
  endRecurringService(
    companyId: string,
    serviceId: string,
    endDate: IsoDate
  ): InvoicingCall<RecurringService>;

  /** A page of invoices, newest issue date first, narrowed by the filter. */
  listInvoices(
    options: InvoicesPageOptions
  ): InvoicingCall<InvoicingPage<InvoiceSummary>>;
  /** `NOT_FOUND` when the invoice does not exist or belongs to another team. */
  getInvoice(
    invoiceId: string,
    options?: InvoicingReadOptions
  ): InvoicingCall<Invoice>;
  /** The audit trail, oldest first. */
  listInvoiceEvents(
    invoiceId: string,
    options?: InvoicingReadOptions
  ): InvoicingCall<InvoiceEvent[]>;

  /** A new empty draft: a one-off invoice with any issue date. */
  createInvoice(input: NewInvoiceInput): InvoicingCall<Invoice>;
  updateInvoiceHeader(
    invoiceId: string,
    version: number,
    input: InvoiceHeaderInput
  ): InvoicingCall<Invoice>;
  /** Adds a line at `index` (a zero-based position), or at the end when absent. */
  addInvoiceLine(
    invoiceId: string,
    version: number,
    input: InvoiceLineInput,
    index?: number
  ): InvoicingCall<Invoice>;
  /** On a recurring line this marks it hand-edited. */
  updateInvoiceLine(
    invoiceId: string,
    version: number,
    lineId: string,
    input: InvoiceLineInput
  ): InvoicingCall<Invoice>;
  /**
   * Refuses a recurring line with `CONFLICT`: it follows its service, so it
   * is changed, paused or ended there.
   */
  removeInvoiceLine(
    invoiceId: string,
    version: number,
    lineId: string
  ): InvoicingCall<Invoice>;
  /** Moves a line to a zero-based position. */
  moveInvoiceLine(
    invoiceId: string,
    version: number,
    lineId: string,
    toIndex: number
  ): InvoicingCall<Invoice>;
  /**
   * Puts a hand-edited recurring line back on its service's price and
   * description, so it follows the service again.
   */
  resetInvoiceLine(
    invoiceId: string,
    version: number,
    lineId: string
  ): InvoicingCall<Invoice>;
  /** Deletes a draft; `CONFLICT` once it is not a draft or the version is stale. */
  deleteInvoice(invoiceId: string, version: number): InvoicingCall<void>;
};

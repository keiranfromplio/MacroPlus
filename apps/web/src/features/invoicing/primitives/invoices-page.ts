import { debouncedDependent } from '@core/util/debounce';
import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createMemo, createSignal } from 'solid-js';
import { createStore } from 'solid-js/store';
import { useInvoicingContext } from '../context/invoicing-context';
import type { InvoicesSource, InvoicingMore } from '../context/sources';
import { type IsoDate, isIsoDate, todayInTimeZone } from '../core/dates';
import {
  emptyInvoiceHeaderDraft,
  type InvoiceHeaderDraft,
  type InvoiceHeaderField,
  validateNewInvoiceDraft,
} from '../core/invoice-drafts';
import {
  defaultDueDate,
  type InvoiceFilter,
  type InvoiceStatus,
  type InvoiceSummary,
  NO_INVOICE_FILTER,
  nextIssueDate,
  nextIssueDrafts,
} from '../core/invoices';
import type { CompanyRef, CustomerSite } from '../core/types';
import { createDraftForm, type DraftForm } from './draft-form';
import { PRODUCT_SEARCH_DEBOUNCE_MS } from './product-search';
import { type ReadView, readView } from './read-state';

export type InvoicesPage = {
  list: Accessor<ReadView<InvoiceSummary[]>>;
  filter: Accessor<InvoiceFilter>;
  /** The customer chosen in the filter, for its chip; null for any. */
  customer: Accessor<CompanyRef | null>;
  setStatus(status: InvoiceStatus | null): void;
  setIssuedFrom(date: IsoDate | null): void;
  setIssuedTo(date: IsoDate | null): void;
  setCustomer(company: CompanyRef | null): void;
  /** Shows only the drafts waiting for the next issue date. */
  showNextIssueDrafts(): void;
  /** The next issue date, in the team's time zone; undefined until it is known. */
  nextIssue: Accessor<IsoDate | undefined>;
  /** The filter is exactly the drafts for the next issue date. */
  isNextIssueView: Accessor<boolean>;
  clearFilter(): void;
  more: InvoicingMore;
  create: InvoicesSource['create'];
  refetch(): void;
};

/**
 * The invoices list and its filters. A page of a customer passes its
 * `companyId`, which no filter can change.
 */
export function createInvoicesPage(options: {
  companyId?: Accessor<string>;
}): InvoicesPage {
  const context = useInvoicingContext();
  const settings = context.createSettings();
  const [filter, setFilter] = createStore<InvoiceFilter>({
    ...NO_INVOICE_FILTER,
  });
  const [customer, setCustomer] = createSignal<CompanyRef | null>(null);

  const effective = createMemo<InvoiceFilter>(() => ({
    status: filter.status,
    issuedFrom: filter.issuedFrom,
    issuedTo: filter.issuedTo,
    companyId: options.companyId?.() ?? filter.companyId,
  }));
  const source = context.createInvoices(effective);

  const today = createMemo(() => {
    const zone = settings.settings.data()?.timeZone;
    return zone ? todayInTimeZone(zone, new Date()) : undefined;
  });
  const nextIssue = createMemo(() => {
    const date = today();
    return date === undefined ? undefined : nextIssueDate(date);
  });
  const isNextIssueView = createMemo(() => {
    const date = nextIssue();
    if (date === undefined) return false;
    const wanted = nextIssueDrafts(date);
    return (
      filter.status === wanted.status &&
      filter.issuedFrom === wanted.issuedFrom &&
      filter.issuedTo === wanted.issuedTo &&
      filter.companyId === null
    );
  });

  return {
    list: createMemo(() => readView(source.invoices)),
    filter: effective,
    customer,
    setStatus: (status) => setFilter('status', status),
    setIssuedFrom: (date) => setFilter('issuedFrom', date),
    setIssuedTo: (date) => setFilter('issuedTo', date),
    setCustomer: (company) => {
      setCustomer(company);
      setFilter('companyId', company?.id ?? null);
    },
    showNextIssueDrafts: () => {
      const date = nextIssue();
      if (date === undefined) return;
      setFilter({ ...nextIssueDrafts(date), companyId: null });
      setCustomer(null);
    },
    nextIssue,
    isNextIssueView,
    clearFilter: () => {
      setFilter({ ...NO_INVOICE_FILTER });
      setCustomer(null);
    },
    more: source.invoices.more,
    create: source.create,
    refetch: () => {
      fireAndForget(source.invoices.refetch(), 'invoicing.refetch');
      fireAndForget(settings.settings.refetch(), 'invoicing.refetch');
    },
  };
}

export type CustomerFilterPicker = {
  isOpen: Accessor<boolean>;
  open(): void;
  close(): void;
  search: Accessor<string>;
  setSearch(search: string): void;
  companies: Accessor<CompanyRef[]>;
  isLoading: Accessor<boolean>;
  isError: Accessor<boolean>;
};

/**
 * The customer filter's picker: only companies with a billing profile, the
 * others have no invoices. The server matches the company's name or domain.
 */
export function createCustomerFilterPicker(): CustomerFilterPicker {
  const [isOpen, setOpen] = createSignal(false);
  const [search, setSearch] = createSignal('');
  const term = debouncedDependent(search, PRODUCT_SEARCH_DEBOUNCE_MS);
  const customers = useInvoicingContext().createCustomers(term).customers;
  const companies = createMemo<CompanyRef[]>(() =>
    (customers.data() ?? []).map((customer) => ({
      id: customer.companyId,
      name: customer.companyName,
    }))
  );
  return {
    isOpen,
    open: () => setOpen(true),
    close: () => {
      setOpen(false);
      setSearch('');
    },
    search,
    setSearch,
    companies,
    isLoading: customers.isPending,
    isError: customers.isError,
  };
}

export type NewInvoiceEditor = {
  form: DraftForm<InvoiceHeaderDraft, InvoiceHeaderField>;
  sites: Accessor<CustomerSite[]>;
  /** The issue date was changed; the due date follows unless it was typed. */
  setIssueDate(issueDate: string): void;
  setDueDate(dueDate: string): void;
};

/**
 * The one-off invoice dialog: any issue date, due on the due day of that
 * month (the customer's own day when it has one). The due date follows the
 * issue date until the person types one of their own.
 */
export function createNewInvoiceEditor(options: {
  companyId: string;
  create: InvoicesSource['create'];
  /** Invoked with the draft to open. */
  onCreated(invoiceId: string): void;
}): NewInvoiceEditor {
  const context = useInvoicingContext();
  const settings = context.createSettings();
  const customer = context.createCustomer(() => options.companyId);
  const sites = context.createSites(() => options.companyId);
  let dueDateTyped = false;

  const dueDay = () => settings.settings.data()?.dueDayOfMonth ?? 20;
  const customerDueDay = () => customer.customer.data()?.dueDayOverride ?? null;
  const followed = (issueDate: string) =>
    defaultDueDate(issueDate, dueDay(), customerDueDay());

  const zone = settings.settings.data()?.timeZone ?? 'UTC';
  const issueDate = nextIssueDate(todayInTimeZone(zone, new Date()));
  const form = createDraftForm({
    initial: emptyInvoiceHeaderDraft(issueDate, followed(issueDate)),
    validate: (draft: InvoiceHeaderDraft) =>
      validateNewInvoiceDraft(options.companyId, draft),
    save: (input) => options.create.run(input),
    trace: 'invoicing.invoice.create',
    attributes: { companyId: options.companyId },
    onSaved: (invoice) => options.onCreated(invoice.id),
  });

  return {
    form,
    sites: () => sites.sites.data() ?? [],
    setIssueDate: (next) => {
      form.setField('issueDate', next);
      if (!dueDateTyped && isIsoDate(next)) {
        form.setField('dueDate', followed(next));
      }
    },
    setDueDate: (next) => {
      dueDateTyped = true;
      form.setField('dueDate', next);
    },
  };
}

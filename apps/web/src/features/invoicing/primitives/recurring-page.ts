import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createMemo, createSignal } from 'solid-js';
import { useInvoicingContext } from '../context/invoicing-context';
import { type IsoDate, isIsoDate, todayInTimeZone } from '../core/dates';
import {
  emptyRecurringServiceDraft,
  type RecurringServiceDraft,
  type RecurringServiceField,
  recurringServiceToDraft,
  scheduleDefaultsFromProduct,
  validateEndDate,
  validateRecurringServiceDraft,
} from '../core/invoice-drafts';
import { parseMoneyInput } from '../core/money';
import {
  customerPriceOf,
  type PriceSource,
  resolveUnitPrice,
  serviceUnitPrice,
} from '../core/price';
import {
  nextInvoiceDate,
  type RecurringService,
  type RecurringServiceRow,
} from '../core/recurring';
import type { CustomerSite, Product } from '../core/types';
import { createDraftForm, type DraftForm } from './draft-form';

export type RecurringView =
  | { t: 'loading' }
  | { t: 'error' }
  | { t: 'no-currency' }
  | {
      t: 'ready';
      currency: string;
      timeZone: string;
      /** Today in the team's time zone. */
      today: IsoDate;
      rows: RecurringServiceRow[];
    };

export type RecurringEditing =
  | { t: 'closed' }
  | { t: 'new' }
  | { t: 'edit'; service: RecurringService }
  | { t: 'end'; service: RecurringService };

export type RecurringPage = {
  view: Accessor<RecurringView>;
  editing: Accessor<RecurringEditing>;
  startNew(): void;
  startEdit(service: RecurringService): void;
  startEnd(service: RecurringService): void;
  closeEditor(): void;
  refetch(): void;
};

/** A customer's Recurring services tab: the list, and which service is open. */
export function createRecurringPage(
  companyId: Accessor<string>
): RecurringPage {
  const context = useInvoicingContext();
  const services = context.createRecurringServices(companyId);
  const prices = context.createCustomerPrices(companyId);
  const sites = context.createSites(companyId);
  const settings = context.createSettings();
  const [editing, setEditing] = createSignal<RecurringEditing>({ t: 'closed' });

  const view = createMemo<RecurringView>(() => {
    const list = services.services.data();
    const priceList = prices.prices.data();
    const siteList = sites.sites.data();
    const saved = settings.settings.data();
    if (list && priceList && siteList && saved) {
      if (saved.currency === null || saved.timeZone === null) {
        return { t: 'no-currency' };
      }
      const today = todayInTimeZone(saved.timeZone, new Date());
      return {
        t: 'ready',
        currency: saved.currency,
        timeZone: saved.timeZone,
        today,
        rows: list.map((service) => ({
          service,
          siteName:
            siteList.find((site) => site.id === service.siteId)?.name ?? null,
          unitPrice: serviceUnitPrice(service, priceList),
          nextInvoice: nextInvoiceDate(service, today),
        })),
      };
    }
    const failed =
      services.services.isError() ||
      prices.prices.isError() ||
      sites.sites.isError() ||
      settings.settings.isError();
    return failed ? { t: 'error' } : { t: 'loading' };
  });

  return {
    view,
    editing,
    startNew: () => setEditing({ t: 'new' }),
    startEdit: (service) => setEditing({ t: 'edit', service }),
    startEnd: (service) => setEditing({ t: 'end', service }),
    closeEditor: () => setEditing({ t: 'closed' }),
    refetch: () => {
      fireAndForget(services.services.refetch(), 'invoicing.refetch');
      fireAndForget(prices.prices.refetch(), 'invoicing.refetch');
      fireAndForget(sites.sites.refetch(), 'invoicing.refetch');
      fireAndForget(settings.settings.refetch(), 'invoicing.refetch');
    },
  };
}

export type RecurringServiceEditor = {
  form: DraftForm<RecurringServiceDraft, RecurringServiceField>;
  /** The product the service bills; undefined until one is picked. */
  product: Accessor<Product | undefined>;
  pickProduct(product: Product): void;
  sites: Accessor<CustomerSite[]>;
  /** The unit price the service would charge as typed, and where it comes from. */
  price: Accessor<{ priceMinor: number; source: PriceSource } | undefined>;
  /** The first invoice the service will appear on, from the dates typed. */
  firstInvoice: Accessor<IsoDate | null>;
};

/** The service dialog's form; a service being edited starts from its values. */
export function createRecurringServiceEditor(options: {
  companyId: string;
  service: RecurringService | undefined;
  currency: string;
  timeZone: string;
  locale: string;
  onSaved(): void;
}): RecurringServiceEditor {
  const context = useInvoicingContext();
  const source = context.createRecurringServices(() => options.companyId);
  const prices = context.createCustomerPrices(() => options.companyId);
  const sites = context.createSites(() => options.companyId);
  const { service, currency, locale } = options;
  const [product, setProduct] = createSignal<Product | undefined>(
    service?.product
  );

  const form = createDraftForm({
    initial: service
      ? recurringServiceToDraft(service, currency, locale)
      : emptyRecurringServiceDraft(
          todayInTimeZone(options.timeZone, new Date())
        ),
    validate: (draft) => validateRecurringServiceDraft(draft, currency, locale),
    save: (input) =>
      service
        ? source.update.run({ id: service.id, input })
        : source.create.run(input),
    trace: service
      ? 'invoicing.recurring.update'
      : 'invoicing.recurring.create',
    attributes: { companyId: options.companyId },
    onSaved: options.onSaved,
  });

  const price = createMemo(() => {
    const chosen = product();
    if (!chosen) return undefined;
    const typed = form.draft.priceOverride.trim();
    const override =
      typed === '' ? null : parseMoneyInput(typed, currency, locale);
    // Text that does not read as a price falls back to the price it would
    // replace; the field shows what is wrong with it.
    const overrideMinor = override?.isOk() ? override.value : null;
    return resolveUnitPrice({
      recurringServicePriceMinor: overrideMinor,
      customerPriceMinor: customerPriceOf(
        prices.prices.data() ?? [],
        chosen.id
      ),
      productDefaultPriceMinor: chosen.defaultPriceMinor,
    });
  });

  const firstInvoice = createMemo(() => {
    if (!isIsoDate(form.draft.startDate)) return null;
    const end = form.draft.endDate;
    return nextInvoiceDate(
      {
        interval: form.draft.interval,
        billInAdvance: form.draft.billInAdvance,
        startDate: form.draft.startDate,
        endDate: isIsoDate(end) ? end : null,
      },
      form.draft.startDate
    );
  });

  return {
    form,
    product,
    pickProduct: (picked) => {
      setProduct(picked);
      form.setField('productId', picked.id);
      // A product that recurs suggests how; the person can still change it.
      const defaults = scheduleDefaultsFromProduct(picked);
      if (defaults) {
        form.setField('interval', defaults.interval);
        form.setField('billInAdvance', defaults.billInAdvance);
      }
    },
    sites: () => sites.sites.data() ?? [],
    price,
    firstInvoice,
  };
}

/** The end-service dialog's form: the last day the service runs. */
export function createEndServiceForm(options: {
  companyId: string;
  service: RecurringService;
  today: IsoDate;
  onSaved(): void;
}): DraftForm<{ endDate: string }, 'endDate'> {
  const source = useInvoicingContext().createRecurringServices(
    () => options.companyId
  );
  const { service } = options;
  return createDraftForm({
    initial: { endDate: service.endDate ?? options.today },
    validate: (draft: { endDate: string }) =>
      validateEndDate(draft.endDate, service.startDate),
    save: (endDate: string) => source.end.run({ id: service.id, endDate }),
    trace: 'invoicing.recurring.end',
    attributes: { companyId: options.companyId },
    onSaved: options.onSaved,
  });
}

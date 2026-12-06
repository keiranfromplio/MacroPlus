import { formatLocale, t } from '@app/lib/i18n';
import { For, Show } from 'solid-js';
import {
  ActivityTrail,
  ReadOnlyLineRow,
  StatusBadge,
  TotalsPanel,
} from '../../components/invoice-rows';
import { DetailRow } from '../../components/rows';
import { formatIsoDate } from '../../core/dates';
import type { InvoiceEvent } from '../../core/invoices';
import type { InvoiceViewData } from '../../primitives/invoice-editor';

/** An invoice's header facts: customer, site, status, dates. */
export function InvoiceFacts(props: { data: InvoiceViewData }) {
  const invoice = () => props.data.invoice;
  const locale = formatLocale();
  return (
    <div>
      <DetailRow
        label={t('invoicing.customer')}
        value={invoice().companyName}
      />
      <Show when={invoice().siteName}>
        {(name) => <DetailRow label={t('invoicing.site')} value={name()} />}
      </Show>
      <DetailRow
        label={t('invoicing.status')}
        value={<StatusBadge status={invoice().status} />}
      />
      <DetailRow
        label={t('invoicing.issueDate')}
        value={formatIsoDate(invoice().issueDate, locale)}
      />
      <DetailRow
        label={t('invoicing.dueDate')}
        value={formatIsoDate(invoice().dueDate, locale)}
      />
    </div>
  );
}

/** Lines and totals with nothing to edit. */
export function InvoiceReadOnlyLines(props: { data: InvoiceViewData }) {
  const taxName = (id: string | null) =>
    props.data.taxRates.find((rate) => rate.id === id)?.name ?? null;
  return (
    <>
      <Show
        when={props.data.invoice.lines.length > 0}
        fallback={
          <p class="px-3 text-sm text-ink-muted">{t('invoicing.noLines')}</p>
        }
      >
        <For each={props.data.invoice.lines}>
          {(line, index) => (
            <ReadOnlyLineRow
              line={line}
              amountMinor={props.data.totals.lines[index()]?.netMinor ?? 0}
              currency={props.data.invoice.currency}
              taxName={taxName(line.taxRateId)}
            />
          )}
        </For>
      </Show>
      <TotalsPanel
        totals={props.data.totals}
        currency={props.data.invoice.currency}
      />
    </>
  );
}

export function InvoiceActivity(props: { events: InvoiceEvent[] }) {
  return (
    <section class="flex flex-col gap-1">
      <h3 class="px-3 text-sm font-medium text-ink">
        {t('invoicing.activity')}
      </h3>
      <ActivityTrail events={props.events} />
    </section>
  );
}

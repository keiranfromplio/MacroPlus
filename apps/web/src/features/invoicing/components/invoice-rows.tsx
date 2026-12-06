import { formatLocale, t } from '@app/lib/i18n';
import { getDisplayName, tryMacroId } from '@core/user';
import { Button, cn } from '@ui';
import { For, type JSX, Show } from 'solid-js';
import { formatIsoDate } from '../core/dates';
import type {
  InvoiceEvent,
  InvoiceLine,
  InvoiceStatus,
  InvoiceSummary,
  InvoiceTotals,
} from '../core/invoices';
import { formatMoney, formatQuantity } from '../core/money';
import type { RecurringServiceRow as RecurringRowData } from '../core/recurring';
import {
  eventKindLabel,
  invoiceStatusLabel,
  lineKindLabel,
  priceSourceLabel,
  recurringIntervalLabel,
} from './labels';

const ROW =
  'flex min-h-12 min-w-0 items-center gap-3 border-b border-edge-divider px-3 py-2';

/** Who made a change: a member's name, or automatic for the drafting job. */
function actorName(actorId: string | null): string {
  const id = actorId === null ? undefined : tryMacroId(actorId);
  return getDisplayName(id) || t('invoicing.actorSystem');
}

/** Status is shown the same for every state the service may send. */
export function StatusBadge(props: { status: InvoiceStatus }) {
  return (
    <span
      class={cn(
        'shrink-0 rounded-full bg-control px-2 py-0.5 text-xs',
        props.status === 'draft' || props.status === 'void'
          ? 'text-ink-muted'
          : 'text-ink'
      )}
    >
      {invoiceStatusLabel(props.status)}
    </span>
  );
}

/** An invoice in a list; a click opens it. */
export function InvoiceRow(props: {
  invoice: InvoiceSummary;
  showCustomer: boolean;
  onOpen(): void;
}) {
  const subtitle = () =>
    [
      props.invoice.number,
      props.invoice.siteName,
      t('invoicing.dueOn', {
        date: formatIsoDate(props.invoice.dueDate, formatLocale()),
      }),
    ]
      .filter((part) => part !== null && part !== '')
      .join(' · ');
  return (
    <button
      type="button"
      class={cn(ROW, 'w-full text-left hover:bg-hover')}
      onClick={props.onOpen}
    >
      <div class="min-w-0 flex-1">
        <div class="truncate text-sm text-ink">
          {formatIsoDate(props.invoice.issueDate, formatLocale())}
          <Show when={props.showCustomer}>
            {' · '}
            {props.invoice.companyName}
          </Show>
        </div>
        <div class="truncate text-xs text-ink-muted">{subtitle()}</div>
      </div>
      <StatusBadge status={props.invoice.status} />
      <span class="w-28 shrink-0 text-right text-sm text-ink tabular-nums">
        {formatMoney(
          props.invoice.totalMinor,
          props.invoice.currency,
          formatLocale()
        )}
      </span>
    </button>
  );
}

/** A recurring service: what it bills, how often, and when it is next due. */
export function RecurringRow(props: {
  row: RecurringRowData;
  currency: string;
  onEdit?(): void;
  onEnd?(): void;
}) {
  const locale = formatLocale();
  const service = () => props.row.service;
  const details = () =>
    [
      props.row.siteName,
      `${formatQuantity(service().quantityMilli, locale)} × ${formatMoney(
        props.row.unitPrice.priceMinor,
        props.currency,
        locale
      )}`,
      recurringIntervalLabel(service().interval),
      service().billInAdvance
        ? t('invoicing.inAdvance')
        : t('invoicing.inArrears'),
    ]
      .filter((part): part is string => part !== null && part !== '')
      .join(' · ');
  const dates = () => {
    const end = service().endDate;
    const range = end
      ? t('invoicing.serviceRange', {
          start: formatIsoDate(service().startDate, locale),
          end: formatIsoDate(end, locale),
        })
      : t('invoicing.serviceFrom', {
          start: formatIsoDate(service().startDate, locale),
        });
    const next = props.row.nextInvoice;
    return `${range} · ${
      next
        ? t('invoicing.nextDue', { date: formatIsoDate(next, locale) })
        : t('invoicing.nothingDue')
    }`;
  };
  return (
    <div class={cn(ROW, props.row.nextInvoice === null && 'opacity-60')}>
      <div class="min-w-0 flex-1">
        <div class="truncate text-sm text-ink">{service().product.name}</div>
        <div class="truncate text-xs text-ink-muted">{details()}</div>
        <div class="truncate text-xs text-ink-muted">
          {priceSourceLabel(props.row.unitPrice.source)} · {dates()}
        </div>
      </div>
      <Show when={props.onEdit}>
        {(onEdit) => (
          <Button variant="ghost" size="sm" onClick={onEdit()}>
            {t('invoicing.edit')}
          </Button>
        )}
      </Show>
      <Show when={props.onEnd && service().endDate === null}>
        <Button variant="ghost" size="sm" onClick={props.onEnd}>
          {t('invoicing.endService')}
        </Button>
      </Show>
    </div>
  );
}

/** The subtotal, tax and total of an invoice. */
export function TotalsPanel(props: {
  totals: InvoiceTotals;
  currency: string;
}) {
  const locale = formatLocale();
  const line = (label: string, minor: number, strong = false) => (
    <div class={cn('flex justify-between gap-6', strong && 'font-medium')}>
      <dt class={strong ? 'text-ink' : 'text-ink-muted'}>{label}</dt>
      <dd class="text-ink tabular-nums">
        {formatMoney(minor, props.currency, locale)}
      </dd>
    </div>
  );
  return (
    <dl class="ml-auto flex w-72 max-w-full flex-col gap-1 px-3 py-3 text-sm">
      {line(t('invoicing.subtotal'), props.totals.subtotalMinor)}
      {line(t('invoicing.tax'), props.totals.taxMinor)}
      {line(t('invoicing.total'), props.totals.totalMinor, true)}
    </dl>
  );
}

/** The audit trail, newest first. */
export function ActivityTrail(props: { events: InvoiceEvent[] }) {
  const locale = formatLocale();
  const newestFirst = () => [...props.events].reverse();
  return (
    <ol class="flex flex-col">
      <For each={newestFirst()}>
        {(event) => (
          <li class="flex min-w-0 flex-col gap-0.5 border-b border-edge-divider px-3 py-2">
            <span class="text-sm text-ink">
              {eventKindLabel(event.kind)}
              <Show when={event.detail !== ''}>
                {' · '}
                <span class="text-ink-muted">{event.detail}</span>
              </Show>
            </span>
            <span class="text-xs text-ink-muted">
              {new Date(event.at).toLocaleString(locale)}
              {' · '}
              {actorName(event.actorId)}
            </span>
          </li>
        )}
      </For>
    </ol>
  );
}

/** A read-only line: for touch devices, and for an invoice that is not a draft. */
export function ReadOnlyLineRow(props: {
  line: InvoiceLine;
  amountMinor: number;
  currency: string;
  taxName: string | null;
}) {
  const locale = formatLocale();
  return (
    <div class={ROW}>
      <div class="min-w-0 flex-1">
        <div class="truncate text-sm text-ink">{props.line.description}</div>
        <Show when={props.line.kind !== 'text'}>
          <div class="truncate text-xs text-ink-muted">
            {[
              lineKindLabel(props.line.kind),
              `${formatQuantity(props.line.quantityMilli, locale)} × ${formatMoney(
                props.line.unitPriceMinor,
                props.currency,
                locale
              )}`,
              props.taxName,
            ]
              .filter((part): part is string => part !== null)
              .join(' · ')}
          </div>
        </Show>
        <Show when={props.line.recurring}>
          {(origin) => (
            <div class="truncate text-xs text-ink-muted">
              {t('invoicing.linePeriod', {
                start: formatIsoDate(origin().periodStart, locale),
                end: formatIsoDate(origin().periodEnd, locale),
              })}
              <Show when={origin().handEdited}>
                {' · '}
                {t('invoicing.handEdited')}
              </Show>
            </div>
          )}
        </Show>
      </div>
      <Show when={props.line.kind !== 'text'}>
        <span class="w-28 shrink-0 text-right text-sm text-ink tabular-nums">
          {formatMoney(props.amountMinor, props.currency, locale)}
        </span>
      </Show>
    </div>
  );
}

/** Centres a row's trailing controls. */
export function RowActions(props: { children: JSX.Element }) {
  return <div class="flex shrink-0 items-center gap-1">{props.children}</div>;
}

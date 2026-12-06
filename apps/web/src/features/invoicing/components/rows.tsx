import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, cn } from '@ui';
import { createSignal, type JSX, Show } from 'solid-js';
import { formatMoney } from '../core/money';
import type { CustomerPriceRow } from '../core/price';
import type { Customer, CustomerSite, Product } from '../core/types';
import { TextInput } from './fields';
import { kindLabel, statusLabel } from './labels';

const ROW =
  'flex min-h-12 min-w-0 items-center gap-3 border-b border-edge-divider px-3 py-2';

function Badge(props: { children: JSX.Element; muted?: boolean }) {
  return (
    <span
      class={cn(
        'shrink-0 rounded-full bg-control px-2 py-0.5 text-xs',
        props.muted ? 'text-ink-muted' : 'text-ink'
      )}
    >
      {props.children}
    </span>
  );
}

/** A customer in the list; a click opens its page. */
export function CustomerRow(props: { customer: Customer; onOpen(): void }) {
  return (
    <button
      type="button"
      class={cn(ROW, 'w-full text-left hover:bg-hover')}
      onClick={props.onOpen}
    >
      <span class="min-w-0 flex-1 truncate text-sm text-ink">
        {props.customer.companyName}
      </span>
      <Show when={props.customer.invoicePerSite}>
        <Badge muted>{t('invoicing.invoicePerSiteBadge')}</Badge>
      </Show>
      <Badge muted={props.customer.status !== 'active'}>
        {statusLabel(props.customer.status)}
      </Badge>
    </button>
  );
}

/** A product in the list; edit and archive controls appear when handlers are given. */
export function ProductRow(props: {
  product: Product;
  currency: string | null | undefined;
  locale: string;
  onEdit?(): void;
  onToggleArchived?(): void;
}) {
  return (
    <div class={cn(ROW, props.product.archived && 'opacity-60')}>
      <div class="min-w-0 flex-1">
        <div class="truncate text-sm text-ink">{props.product.name}</div>
        <div class="truncate text-xs text-ink-muted">
          {[
            kindLabel(props.product.kind),
            props.product.sku,
            props.product.unit,
          ]
            .filter((part) => part !== '')
            .join(' · ')}
        </div>
      </div>
      <Show when={props.product.archived}>
        <Badge muted>{t('invoicing.archived')}</Badge>
      </Show>
      <span class="shrink-0 text-sm text-ink tabular-nums">
        {props.currency
          ? formatMoney(
              props.product.defaultPriceMinor,
              props.currency,
              props.locale
            )
          : ''}
      </span>
      <Show when={props.onEdit}>
        {(onEdit) => (
          <Button variant="ghost" size="sm" onClick={onEdit()}>
            {t('invoicing.edit')}
          </Button>
        )}
      </Show>
      <Show when={props.onToggleArchived}>
        {(toggle) => (
          <Button variant="ghost" size="sm" onClick={toggle()}>
            {props.product.archived
              ? t('invoicing.unarchive')
              : t('invoicing.archive')}
          </Button>
        )}
      </Show>
    </div>
  );
}

/** A site in a customer's list; edit and remove appear when handlers are given. */
export function SiteRow(props: {
  site: CustomerSite;
  onEdit?(): void;
  onRemove?(): void;
}) {
  return (
    <div class={ROW}>
      <div class="min-w-0 flex-1">
        <div class="truncate text-sm text-ink">{props.site.name}</div>
        <Show when={props.site.address !== ''}>
          <div class="truncate text-xs text-ink-muted">
            {props.site.address}
          </div>
        </Show>
      </div>
      <Show when={props.onEdit}>
        {(onEdit) => (
          <Button variant="ghost" size="sm" onClick={onEdit()}>
            {t('invoicing.edit')}
          </Button>
        )}
      </Show>
      <Show when={props.onRemove}>
        {(onRemove) => (
          <Button variant="ghost" size="sm" onClick={onRemove()}>
            {t('invoicing.remove')}
          </Button>
        )}
      </Show>
    </div>
  );
}

/**
 * A product's default price beside the customer's own. Giving `onSave` makes
 * the customer price editable; the typed text stays here until it is saved.
 */
export function PriceRow(props: {
  row: CustomerPriceRow;
  currency: string;
  locale: string;
  /** Resolves with what was wrong, worded for the person, or nothing once saved. */
  onSave?(text: string): Promise<string | undefined>;
  onClear?(): void;
  /** What the field starts with: the customer's price as text, or empty. */
  initialText: string;
}) {
  const [text, setText] = createSignal(props.initialText);
  const [error, setError] = createSignal<string>();

  const save = async () => {
    setError(await props.onSave?.(text()));
  };

  return (
    <div class={ROW}>
      <div class="min-w-0 flex-1">
        <div class="truncate text-sm text-ink">{props.row.product.name}</div>
        <div class="truncate text-xs text-ink-muted">
          {t('invoicing.priceDefault')}:{' '}
          {formatMoney(
            props.row.defaultPriceMinor,
            props.currency,
            props.locale
          )}
        </div>
      </div>
      <Show
        when={props.onSave}
        fallback={
          <span class="shrink-0 text-sm text-ink tabular-nums">
            {props.row.customerPriceMinor === null
              ? t('invoicing.priceUsesDefault')
              : formatMoney(
                  props.row.customerPriceMinor,
                  props.currency,
                  props.locale
                )}
          </span>
        }
      >
        <div class="w-40 shrink-0">
          <TextInput
            label={t('invoicing.priceFor', { name: props.row.product.name })}
            value={text()}
            onChange={(value) => {
              setText(value);
              setError(undefined);
            }}
            placeholder={t('invoicing.priceUsesDefault')}
            inputMode="decimal"
            error={error()}
          />
        </div>
        <Button
          variant="ghost"
          size="sm"
          onClick={() => fireAndForget(save(), 'invoicing.price.save')}
        >
          {t('invoicing.save')}
        </Button>
        <Show when={props.row.customerPriceMinor !== null && props.onClear}>
          <Button variant="ghost" size="sm" onClick={props.onClear}>
            {t('invoicing.priceUseDefault')}
          </Button>
        </Show>
      </Show>
    </div>
  );
}

/** A label with its value, for read-only detail. */
export function DetailRow(props: { label: string; value: JSX.Element }) {
  return (
    <div class="flex min-w-0 flex-col gap-0.5 border-b border-edge-divider px-3 py-2">
      <span class="text-xs text-ink-muted">{props.label}</span>
      <span class="min-w-0 whitespace-pre-wrap break-words text-sm text-ink">
        {props.value}
      </span>
    </div>
  );
}

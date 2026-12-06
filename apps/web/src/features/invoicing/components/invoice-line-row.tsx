import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button, cn } from '@ui';
import { Show } from 'solid-js';
import { formatIsoDate } from '../core/dates';
import type {
  InvoiceLineDraft,
  InvoiceLineField,
} from '../core/invoice-drafts';
import type { InvoiceLine } from '../core/invoices';
import { formatMoney } from '../core/money';
import type { TaxRate } from '../core/types';
import type { FieldErrors } from '../core/validation';
import { SelectInput, TextInput } from './fields';
import { lineKindLabel } from './labels';
import { fieldMessage } from './messages';

/** What a line row needs to show and send its fields. */
export type LineFieldEditor = {
  value(field: keyof InvoiceLineDraft): string;
  type(field: keyof InvoiceLineDraft, text: string): void;
  errors(): FieldErrors<InvoiceLineField>;
  commit(): Promise<void>;
};

/**
 * One editable line of a draft. Fields send when they lose focus or on
 * Enter. The grip drags the line; the arrows are the same move for keyboards.
 */
export function InvoiceLineRow(props: {
  line: InvoiceLine;
  index: number;
  count: number;
  editor: LineFieldEditor;
  amountMinor: number;
  currency: string;
  taxRates: TaxRate[];
  onMove(toIndex: number): void;
  onRemove(): void;
  onReset(): void;
  onDragStart(): void;
  onDrop(): void;
}) {
  const locale = formatLocale();
  const isText = () => props.line.kind === 'text';
  const taxOptions = () => [
    { value: '', label: t('invoicing.noTax') },
    ...props.taxRates.map((rate) => ({ value: rate.id, label: rate.name })),
  ];
  const commit = () =>
    fireAndForget(props.editor.commit(), 'invoicing.invoice.line.commit');
  const errors = () => props.editor.errors();
  const origin = () => props.line.recurring;
  const needsReset = () => {
    const current = origin();
    return (
      current !== null &&
      (current.handEdited ||
        current.servicePriceMinor !== props.line.unitPriceMinor)
    );
  };
  return (
    <div
      class="flex flex-col gap-1 border-b border-edge-divider px-3 py-2"
      onDragOver={(event) => event.preventDefault()}
      onDrop={(event) => {
        event.preventDefault();
        props.onDrop();
      }}
    >
      <div class="flex min-w-0 items-start gap-2">
        <button
          type="button"
          draggable="true"
          aria-label={t('invoicing.dragLine')}
          class="mt-2 shrink-0 cursor-grab rounded px-1 text-ink-muted hover:bg-hover"
          onDragStart={(event) => {
            event.dataTransfer?.setData('text/plain', props.line.id);
            props.onDragStart();
          }}
        >
          ⋮⋮
        </button>
        <div class="min-w-0 flex-1">
          <TextInput
            hideLabel
            label={t('invoicing.lineDescription')}
            value={props.editor.value('description')}
            onChange={(text) => props.editor.type('description', text)}
            onBlur={commit}
            onEnter={commit}
            error={fieldMessage(errors(), 'description')}
          />
        </div>
        <Show when={!isText()}>
          <div class="w-20 shrink-0">
            <TextInput
              hideLabel
              label={t('invoicing.lineQuantity')}
              value={props.editor.value('quantity')}
              onChange={(text) => props.editor.type('quantity', text)}
              onBlur={commit}
              onEnter={commit}
              inputMode="decimal"
              error={fieldMessage(errors(), 'quantity')}
            />
          </div>
          <div class="w-28 shrink-0">
            <TextInput
              hideLabel
              label={t('invoicing.lineUnitPrice')}
              value={props.editor.value('unitPrice')}
              onChange={(text) => props.editor.type('unitPrice', text)}
              onBlur={commit}
              onEnter={commit}
              inputMode="decimal"
              error={fieldMessage(errors(), 'unitPrice')}
            />
          </div>
          <div class="w-36 shrink-0">
            <SelectInput
              hideLabel
              label={t('invoicing.lineTax')}
              value={props.editor.value('taxRateId')}
              options={taxOptions()}
              onChange={(value) => {
                props.editor.type('taxRateId', value);
                commit();
              }}
            />
          </div>
          <span class="mt-2 w-24 shrink-0 text-right text-sm text-ink tabular-nums">
            {formatMoney(props.amountMinor, props.currency, locale)}
          </span>
        </Show>
        <div class="flex shrink-0 items-center gap-0.5 pt-1">
          <Button
            variant="ghost"
            size="sm"
            aria-label={t('invoicing.moveLineUp')}
            disabled={props.index === 0}
            onClick={() => props.onMove(props.index - 1)}
          >
            ↑
          </Button>
          <Button
            variant="ghost"
            size="sm"
            aria-label={t('invoicing.moveLineDown')}
            disabled={props.index >= props.count - 1}
            onClick={() => props.onMove(props.index + 1)}
          >
            ↓
          </Button>
          {/* A recurring line follows its service; the server refuses it. */}
          <Button
            variant="ghost"
            size="sm"
            disabled={origin() !== null}
            title={
              origin() !== null
                ? t('invoicing.recurringLineRemoveHint')
                : undefined
            }
            onClick={props.onRemove}
          >
            {t('invoicing.remove')}
          </Button>
        </div>
      </div>
      <div class={cn('flex flex-wrap items-center gap-2 pl-7 text-xs')}>
        <span class="text-ink-muted">{lineKindLabel(props.line.kind)}</span>
        <Show when={origin()}>
          {(current) => (
            <>
              <span class="text-ink-muted">
                {t('invoicing.linePeriod', {
                  start: formatIsoDate(current().periodStart, locale),
                  end: formatIsoDate(current().periodEnd, locale),
                })}
              </span>
              <Show when={current().handEdited}>
                <span class="rounded-full bg-control px-2 py-0.5 text-ink">
                  {t('invoicing.handEdited')}
                </span>
              </Show>
              <span class="text-ink-muted">
                {t('invoicing.recurringLineRemoveHint')}
              </span>
              <Show when={needsReset()}>
                <Button variant="ghost" size="sm" onClick={props.onReset}>
                  {t('invoicing.resetToServicePrice', {
                    price: formatMoney(
                      current().servicePriceMinor,
                      props.currency,
                      locale
                    ),
                  })}
                </Button>
              </Show>
            </>
          )}
        </Show>
      </div>
    </div>
  );
}

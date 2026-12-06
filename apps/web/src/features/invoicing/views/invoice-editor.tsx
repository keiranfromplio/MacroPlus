import { formatLocale, t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { Key } from '@solid-primitives/keyed';
import { Button } from '@ui';
import { createSignal, Match, Show, Switch } from 'solid-js';
import { DateInput, SelectInput } from '../components/fields';
import { FormDialog } from '../components/form-dialog';
import { InvoiceLineRow } from '../components/invoice-line-row';
import { StatusBadge, TotalsPanel } from '../components/invoice-rows';
import { BillingError, BillingLoading } from '../components/list-state';
import { failureMessage } from '../components/messages';
import type { InvoiceLine } from '../core/invoices';
import {
  createInvoiceEditor,
  createInvoicePage,
  type EditorNotice,
  type InvoiceEditor,
  type InvoiceViewData,
} from '../primitives/invoice-editor';
import { createLineEditor } from '../primitives/invoice-lines';
import { AddLineDialog } from './add-line-dialog';
import { ProductPickerDialog } from './product-picker-dialog';
import {
  InvoiceActivity,
  InvoiceFacts,
  InvoiceReadOnlyLines,
} from './shared/invoice-detail';

function noticeText(notice: EditorNotice): string {
  return notice.t === 'conflict'
    ? t('invoicing.conflictNotice')
    : failureMessage(notice.failure.kind);
}

type Dialog = 'none' | 'product' | 'labour' | 'text' | 'delete';

function EditableLine(props: {
  line: InvoiceLine;
  index: number;
  data: InvoiceViewData;
  editor: InvoiceEditor;
  onDragStart(): void;
  onDrop(index: number): void;
}) {
  const lineEditor = createLineEditor({
    line: () => props.line,
    currency: props.data.invoice.currency,
    locale: formatLocale(),
    editor: props.editor,
  });
  return (
    <InvoiceLineRow
      line={props.line}
      index={props.index}
      count={props.data.invoice.lines.length}
      editor={lineEditor}
      amountMinor={props.data.totals.lines[props.index]?.totalMinor ?? 0}
      currency={props.data.invoice.currency}
      taxRates={props.data.taxRates}
      onMove={(toIndex) => {
        void props.editor.moveLine(props.line.id, toIndex);
      }}
      onRemove={() => {
        void props.editor.removeLine(props.line.id);
      }}
      onReset={() => {
        void props.editor.resetLine(props.line);
      }}
      onDragStart={props.onDragStart}
      onDrop={() => props.onDrop(props.index)}
    />
  );
}

function EditableBody(props: { data: InvoiceViewData; editor: InvoiceEditor }) {
  const invoice = () => props.data.invoice;
  const [dialog, setDialog] = createSignal<Dialog>('none');
  let dragged: string | undefined;
  const close = () => setDialog('none');
  const siteOptions = () => [
    { value: '', label: t('invoicing.noSite') },
    ...props.data.sites.map((site) => ({ value: site.id, label: site.name })),
  ];
  return (
    <>
      <div class="flex flex-wrap items-end gap-3 px-3">
        <div class="flex flex-col gap-1.5">
          <span class="text-sm text-ink">{t('invoicing.customer')}</span>
          <span class="py-1.5 text-sm text-ink">{invoice().companyName}</span>
        </div>
        <div class="w-48">
          <SelectInput
            label={t('invoicing.site')}
            value={invoice().siteId ?? ''}
            options={siteOptions()}
            disabled={!invoice().oneOff}
            onChange={(value) => {
              void props.editor.updateHeader(invoice(), {
                siteId: value === '' ? null : value,
              });
            }}
          />
        </div>
        <DateInput
          label={t('invoicing.issueDate')}
          value={invoice().issueDate}
          disabled={!invoice().oneOff}
          onChange={(value) => {
            if (value !== '') {
              void props.editor.updateHeader(invoice(), { issueDate: value });
            }
          }}
        />
        <DateInput
          label={t('invoicing.dueDate')}
          value={invoice().dueDate}
          onChange={(value) => {
            if (value !== '') {
              void props.editor.updateHeader(invoice(), { dueDate: value });
            }
          }}
        />
        <div class="flex flex-col gap-1.5">
          <span class="text-sm text-ink">{t('invoicing.status')}</span>
          <StatusBadge status={invoice().status} />
        </div>
      </div>
      {/* Drafting owns a scheduled draft's issue date and site. */}
      <Show when={!invoice().oneOff}>
        <p class="px-3 text-xs text-ink-muted">
          {t('invoicing.scheduledDraftHeaderHint')}
        </p>
      </Show>
      <div class="flex flex-wrap items-center gap-2 px-3">
        <Button
          variant="secondary"
          size="sm"
          onClick={() => setDialog('product')}
        >
          {t('invoicing.addProductLine')}
        </Button>
        <Button
          variant="secondary"
          size="sm"
          onClick={() => setDialog('labour')}
        >
          {t('invoicing.addLabourLine')}
        </Button>
        <Button variant="secondary" size="sm" onClick={() => setDialog('text')}>
          {t('invoicing.addTextLine')}
        </Button>
        <div class="flex-1" />
        <Button variant="ghost" size="sm" onClick={() => setDialog('delete')}>
          {t('invoicing.deleteDraft')}
        </Button>
      </div>
      <Show
        when={invoice().lines.length > 0}
        fallback={
          <p class="px-3 text-sm text-ink-muted">{t('invoicing.noLines')}</p>
        }
      >
        <div>
          <Key each={invoice().lines} by={(line) => line.id}>
            {(line, index) => (
              <EditableLine
                line={line()}
                index={index()}
                data={props.data}
                editor={props.editor}
                onDragStart={() => {
                  dragged = line().id;
                }}
                onDrop={(toIndex) => {
                  const id = dragged;
                  dragged = undefined;
                  if (id && id !== line().id) {
                    void props.editor.moveLine(id, toIndex);
                  }
                }}
              />
            )}
          </Key>
        </div>
      </Show>
      <TotalsPanel totals={props.data.totals} currency={invoice().currency} />
      <Switch>
        <Match when={dialog() === 'product'}>
          <ProductPickerDialog
            currency={invoice().currency}
            onPick={(product) => {
              close();
              void props.editor.addProductLine(product);
            }}
            onClose={close}
          />
        </Match>
        <Match when={dialog() === 'labour' || dialog() === 'text'}>
          <AddLineDialog
            kind={dialog() === 'text' ? 'text' : 'labour'}
            invoiceId={invoice().id}
            editor={props.editor}
            currency={invoice().currency}
            taxRates={props.data.taxRates}
            defaultTaxRateId={props.data.settings.defaultTaxRateId}
            onClose={close}
          />
        </Match>
        <Match when={dialog() === 'delete'}>
          <DeleteDraftDialog editor={props.editor} onClose={close} />
        </Match>
      </Switch>
    </>
  );
}

function DeleteDraftDialog(props: { editor: InvoiceEditor; onClose(): void }) {
  const [failure, setFailure] = createSignal<string>();
  const [saving, setSaving] = createSignal(false);
  return (
    <FormDialog
      title={t('invoicing.deleteDraft')}
      description={t('invoicing.deleteDraftDescription')}
      submitLabel={t('invoicing.deleteDraft')}
      isSaving={saving()}
      failure={failure()}
      onSubmit={async () => {
        setSaving(true);
        const result = await props.editor.deleteDraft();
        setSaving(false);
        if (result.isErr()) setFailure(failureMessage(result.error.kind));
      }}
      onClose={props.onClose}
    >
      <span />
    </FormDialog>
  );
}

/**
 * One invoice on a computer. A draft is edited in place; any other status
 * is shown read-only, since only a draft has lines a person may change.
 */
export function InvoiceEditorView(props: {
  invoiceId: string;
  onClose(): void;
}) {
  const page = createInvoicePage(() => props.invoiceId);
  const editor = createInvoiceEditor(() => props.invoiceId, {
    onDeleted: props.onClose,
  });
  usePending('invoicing.invoice', () => page.view().t === 'loading');
  const events = () => {
    const view = page.events();
    return view.t === 'ready' ? view.data : [];
  };
  return (
    <div class="flex min-h-0 flex-1 flex-col gap-3">
      <div class="flex items-center gap-3 px-3">
        <Button variant="ghost" size="sm" onClick={props.onClose}>
          {t('invoicing.backToInvoices')}
        </Button>
        <Show when={editor.isSaving()}>
          <span class="text-xs text-ink-muted" role="status">
            {t('invoicing.saving')}
          </span>
        </Show>
      </div>
      <Show when={editor.notice()}>
        {(notice) => (
          <div class="mx-3 flex items-start gap-3 rounded-lg bg-control px-3 py-2">
            <div class="min-w-0 flex-1 text-sm text-ink" role="alert">
              {noticeText(notice())}
            </div>
            <Button variant="ghost" size="sm" onClick={editor.dismissNotice}>
              {t('invoicing.dismiss')}
            </Button>
          </div>
        )}
      </Show>
      <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto">
        <Switch>
          <Match when={page.view().t === 'loading'}>
            <BillingLoading />
          </Match>
          <Match when={page.view().t === 'error'}>
            <BillingError onRetry={page.refetch} />
          </Match>
          <Match when>
            {(() => {
              const view = page.view();
              if (view.t !== 'ready') return null;
              return (
                <>
                  <Show
                    when={view.data.editable}
                    fallback={
                      <>
                        <InvoiceFacts data={view.data} />
                        <InvoiceReadOnlyLines data={view.data} />
                      </>
                    }
                  >
                    <EditableBody data={view.data} editor={editor} />
                  </Show>
                  <InvoiceActivity events={events()} />
                </>
              );
            })()}
          </Match>
        </Switch>
      </div>
    </div>
  );
}

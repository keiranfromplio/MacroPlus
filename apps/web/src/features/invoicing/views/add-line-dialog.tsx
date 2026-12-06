import { formatLocale, t } from '@app/lib/i18n';
import { Show } from 'solid-js';
import { SelectInput, TextInput } from '../components/fields';
import { FormDialog } from '../components/form-dialog';
import { failureText, fieldMessage } from '../components/messages';
import type { TaxRate } from '../core/types';
import type { InvoiceEditor } from '../primitives/invoice-editor';
import { createAddLineForm } from '../primitives/invoice-lines';

/** Add a labour line, or a line of text, to a draft. */
export function AddLineDialog(props: {
  kind: 'labour' | 'text';
  invoiceId: string;
  editor: InvoiceEditor;
  currency: string;
  taxRates: TaxRate[];
  defaultTaxRateId: string | null;
  onClose(): void;
}) {
  const form = createAddLineForm({
    kind: props.kind,
    editor: props.editor,
    currency: props.currency,
    locale: formatLocale(),
    defaultTaxRateId: props.defaultTaxRateId,
    invoiceId: props.invoiceId,
    onSaved: props.onClose,
  });
  const taxOptions = () => [
    { value: '', label: t('invoicing.noTax') },
    ...props.taxRates.map((rate) => ({ value: rate.id, label: rate.name })),
  ];
  return (
    <FormDialog
      title={
        props.kind === 'labour'
          ? t('invoicing.addLabourLine')
          : t('invoicing.addTextLine')
      }
      isSaving={form.isSaving()}
      failure={failureText(form.failure())}
      onSubmit={form.submit}
      onClose={props.onClose}
    >
      <TextInput
        label={t('invoicing.lineDescription')}
        value={form.draft.description}
        onChange={(value) => form.setField('description', value)}
        error={fieldMessage(form.errors(), 'description')}
        autofocus
      />
      <Show when={props.kind === 'labour'}>
        <TextInput
          label={t('invoicing.lineQuantity')}
          value={form.draft.quantity}
          onChange={(value) => form.setField('quantity', value)}
          inputMode="decimal"
          error={fieldMessage(form.errors(), 'quantity')}
        />
        <TextInput
          label={t('invoicing.lineUnitPrice')}
          value={form.draft.unitPrice}
          onChange={(value) => form.setField('unitPrice', value)}
          inputMode="decimal"
          error={fieldMessage(form.errors(), 'unitPrice')}
        />
        <SelectInput
          label={t('invoicing.lineTax')}
          value={form.draft.taxRateId}
          options={taxOptions()}
          onChange={(value) => form.setField('taxRateId', value)}
        />
      </Show>
    </FormDialog>
  );
}

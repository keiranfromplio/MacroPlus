import { formatLocale, t } from '@app/lib/i18n';
import { TextInput } from '../components/fields';
import { FormDialog } from '../components/form-dialog';
import { failureText, fieldMessage } from '../components/messages';
import type { TaxRateField } from '../core/drafts';
import type { TaxRate } from '../core/types';
import { createTaxRateEditor } from '../primitives/settings-page';

/** Create or edit one tax rate. */
export function TaxRateDialog(props: {
  rate: TaxRate | undefined;
  onClose(): void;
}) {
  const form = createTaxRateEditor({
    rate: props.rate,
    locale: formatLocale(),
    onSaved: props.onClose,
  });
  const error = (field: TaxRateField) => fieldMessage(form.errors(), field);
  return (
    <FormDialog
      title={
        props.rate ? t('invoicing.editTaxRate') : t('invoicing.newTaxRate')
      }
      isSaving={form.isSaving()}
      failure={failureText(form.failure())}
      onSubmit={form.submit}
      onClose={props.onClose}
    >
      <TextInput
        label={t('invoicing.taxRateName')}
        value={form.draft.name}
        onChange={(value) => form.setField('name', value)}
        error={error('name')}
        autofocus
      />
      <TextInput
        label={t('invoicing.taxRatePercent')}
        value={form.draft.rate}
        onChange={(value) => form.setField('rate', value)}
        error={error('rate')}
        inputMode="decimal"
      />
    </FormDialog>
  );
}

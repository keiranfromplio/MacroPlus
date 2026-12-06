import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { createSignal, Show } from 'solid-js';
import {
  SelectInput,
  SwitchField,
  TextAreaInput,
  TextInput,
} from '../components/fields';
import { statusOptions } from '../components/labels';
import { FormFailure } from '../components/list-state';
import { failureText, fieldMessage } from '../components/messages';
import type { CustomerField } from '../core/drafts';
import type { Customer } from '../core/types';
import { createCustomerEditor } from '../primitives/customer-page';

/** The Overview sub-tab on a computer: edit the billing profile. */
export function CustomerOverview(props: { customer: Customer }) {
  const [saved, setSaved] = createSignal(false);
  const form = createCustomerEditor({
    customer: props.customer,
    onSaved: () => setSaved(true),
  });
  const error = (field: CustomerField) => fieldMessage(form.errors(), field);
  const edit = <K extends keyof typeof form.draft>(
    key: K,
    value: (typeof form.draft)[K]
  ) => {
    setSaved(false);
    form.setField(key, value);
  };

  return (
    <form
      class="flex max-w-xl flex-col gap-4 px-3 pb-6"
      onSubmit={(event) => {
        event.preventDefault();
        fireAndForget(form.submit(), 'invoicing.customer.save');
      }}
    >
      <TextAreaInput
        label={t('invoicing.billingEmailsTo')}
        value={form.draft.billingEmailsTo}
        onChange={(value) => edit('billingEmailsTo', value)}
        error={error('billingEmailsTo')}
        hint={t('invoicing.billingEmailsHint')}
      />
      <TextAreaInput
        label={t('invoicing.billingEmailsCc')}
        value={form.draft.billingEmailsCc}
        onChange={(value) => edit('billingEmailsCc', value)}
        error={error('billingEmailsCc')}
        hint={t('invoicing.billingEmailsHint')}
      />
      <TextAreaInput
        label={t('invoicing.address')}
        value={form.draft.address}
        onChange={(value) => edit('address', value)}
      />
      <TextInput
        label={t('invoicing.taxNumber')}
        value={form.draft.taxNumber}
        onChange={(value) => edit('taxNumber', value)}
      />
      <TextInput
        label={t('invoicing.dueDayOverride')}
        value={form.draft.dueDayOverride}
        onChange={(value) => edit('dueDayOverride', value)}
        error={error('dueDayOverride')}
        hint={t('invoicing.dueDayOverrideHint')}
        inputMode="numeric"
      />
      <SwitchField
        label={t('invoicing.invoicePerSite')}
        hint={t('invoicing.invoicePerSiteHint')}
        checked={form.draft.invoicePerSite}
        onChange={(value) => edit('invoicePerSite', value)}
      />
      <SelectInput
        label={t('invoicing.status')}
        value={form.draft.status}
        options={statusOptions()}
        onChange={(value) => edit('status', value)}
      />
      <Show when={failureText(form.failure())}>
        {(message) => <FormFailure message={message()} />}
      </Show>
      <div class="flex items-center gap-3">
        <Button type="submit" variant="primary" disabled={form.isSaving()}>
          {form.isSaving() ? t('invoicing.saving') : t('invoicing.saveChanges')}
        </Button>
        <Show when={saved()}>
          <span role="status" class="text-sm text-ink-muted">
            {t('invoicing.saved')}
          </span>
        </Show>
      </div>
    </form>
  );
}

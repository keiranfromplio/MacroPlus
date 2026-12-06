import { SettingsSection } from '@app/features/settings/primitives';
import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { createSignal, Show } from 'solid-js';
import {
  SelectInput,
  TextAreaInput,
  TextInput,
  TimeZoneInput,
} from '../components/fields';
import { FormFailure } from '../components/list-state';
import { failureText, fieldMessage } from '../components/messages';
import type { SettingsField } from '../core/drafts';
import { formatTaxRate } from '../core/money';
import type { InvoicingSettings, TaxRate } from '../core/types';
import { createSettingsEditor } from '../primitives/settings-page';

const NO_TAX_RATE = '';

/** The Settings form. Members who are not admins see it disabled. */
export function SettingsForm(props: {
  settings: InvoicingSettings;
  taxRates: TaxRate[];
  isAdmin: boolean;
}) {
  const [saved, setSaved] = createSignal(false);
  const form = createSettingsEditor({
    settings: props.settings,
    onSaved: () => setSaved(true),
  });
  const error = (field: SettingsField) => fieldMessage(form.errors(), field);
  const locked = () => !props.isAdmin;
  const edit = <K extends keyof typeof form.draft>(
    key: K,
    value: (typeof form.draft)[K]
  ) => {
    setSaved(false);
    form.setField(key, value);
  };
  const taxRateOptions = () => [
    { value: NO_TAX_RATE, label: t('invoicing.noTaxRate') },
    ...props.taxRates.map((rate) => ({
      value: rate.id,
      label: `${rate.name} (${formatTaxRate(rate.rateBps, formatLocale())})`,
    })),
  ];

  return (
    <form
      class="flex max-w-xl flex-col gap-6 px-3 pb-6"
      onSubmit={(event) => {
        event.preventDefault();
        fireAndForget(form.submit(), 'invoicing.settings.save');
      }}
    >
      <Show when={locked()}>
        <p class="text-sm text-ink-muted">{t('invoicing.adminOnly')}</p>
      </Show>
      <SettingsSection title={t('invoicing.settingsGeneral')}>
        <div class="flex flex-col gap-4">
          <TextInput
            label={t('invoicing.currency')}
            value={form.draft.currency}
            onChange={(value) => edit('currency', value.toUpperCase())}
            error={error('currency')}
            hint={t('invoicing.currencyHint')}
            disabled={locked()}
          />
          <TimeZoneInput
            label={t('invoicing.timeZone')}
            value={form.draft.timeZone}
            onChange={(value) => edit('timeZone', value)}
            error={error('timeZone')}
            disabled={locked()}
          />
          <SelectInput
            label={t('invoicing.defaultTaxRate')}
            value={form.draft.defaultTaxRateId ?? NO_TAX_RATE}
            options={taxRateOptions()}
            onChange={(value) =>
              edit('defaultTaxRateId', value === NO_TAX_RATE ? null : value)
            }
            disabled={locked()}
          />
          <TextInput
            label={t('invoicing.numberPrefix')}
            value={form.draft.numberPrefix}
            onChange={(value) => edit('numberPrefix', value)}
            disabled={locked()}
          />
          <TextInput
            label={t('invoicing.dueDay')}
            value={form.draft.dueDayOfMonth}
            onChange={(value) => edit('dueDayOfMonth', value)}
            error={error('dueDayOfMonth')}
            hint={t('invoicing.dueDayHint')}
            inputMode="numeric"
            disabled={locked()}
          />
        </div>
      </SettingsSection>
      <SettingsSection title={t('invoicing.settingsSender')}>
        <div class="flex flex-col gap-4">
          <TextInput
            label={t('invoicing.senderName')}
            value={form.draft.senderName}
            onChange={(value) => edit('senderName', value)}
            disabled={locked()}
          />
          <TextInput
            label={t('invoicing.senderEmail')}
            value={form.draft.senderEmail}
            onChange={(value) => edit('senderEmail', value)}
            error={error('senderEmail')}
            inputMode="email"
            disabled={locked()}
          />
          <TextInput
            label={t('invoicing.replyToEmail')}
            value={form.draft.replyToEmail}
            onChange={(value) => edit('replyToEmail', value)}
            error={error('replyToEmail')}
            inputMode="email"
            disabled={locked()}
          />
        </div>
      </SettingsSection>
      <SettingsSection title={t('invoicing.settingsTemplate')}>
        <div class="flex flex-col gap-4">
          <TextAreaInput
            label={t('invoicing.introText')}
            value={form.draft.introText}
            onChange={(value) => edit('introText', value)}
            disabled={locked()}
          />
          <TextAreaInput
            label={t('invoicing.footerText')}
            value={form.draft.footerText}
            onChange={(value) => edit('footerText', value)}
            disabled={locked()}
          />
          <TextAreaInput
            label={t('invoicing.paymentDetails')}
            value={form.draft.paymentDetails}
            onChange={(value) => edit('paymentDetails', value)}
            disabled={locked()}
          />
        </div>
      </SettingsSection>
      <Show when={failureText(form.failure())}>
        {(message) => <FormFailure message={message()} />}
      </Show>
      <Show when={!locked()}>
        <div class="flex items-center gap-3">
          <Button type="submit" variant="primary" disabled={form.isSaving()}>
            {form.isSaving()
              ? t('invoicing.saving')
              : t('invoicing.saveChanges')}
          </Button>
          <Show when={saved()}>
            <span role="status" class="text-sm text-ink-muted">
              {t('invoicing.saved')}
            </span>
          </Show>
        </div>
      </Show>
    </form>
  );
}

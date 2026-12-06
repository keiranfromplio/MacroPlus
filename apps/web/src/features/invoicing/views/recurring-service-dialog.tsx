import { formatLocale, t } from '@app/lib/i18n';
import { Button } from '@ui';
import { createSignal, Show } from 'solid-js';
import {
  DateInput,
  SelectInput,
  SwitchField,
  TextInput,
} from '../components/fields';
import { FormDialog } from '../components/form-dialog';
import {
  priceSourceLabel,
  recurringIntervalOptions,
} from '../components/labels';
import { failureText, fieldMessage } from '../components/messages';
import { formatIsoDate } from '../core/dates';
import { formatMoney } from '../core/money';
import type { RecurringService } from '../core/recurring';
import {
  createEndServiceForm,
  createRecurringServiceEditor,
} from '../primitives/recurring-page';
import { ProductPickerDialog } from './product-picker-dialog';

/** Add a recurring service to a customer, or edit one. */
export function RecurringServiceDialog(props: {
  companyId: string;
  service: RecurringService | undefined;
  currency: string;
  timeZone: string;
  onClose(): void;
}) {
  const locale = formatLocale();
  const editor = createRecurringServiceEditor({
    companyId: props.companyId,
    service: props.service,
    currency: props.currency,
    timeZone: props.timeZone,
    locale,
    onSaved: props.onClose,
  });
  const form = editor.form;
  const [picking, setPicking] = createSignal(false);
  const error = (field: Parameters<typeof fieldMessage>[1]) =>
    fieldMessage(form.errors(), field as never);
  const siteOptions = () => [
    { value: '', label: t('invoicing.wholeCustomer') },
    ...editor.sites().map((site) => ({ value: site.id, label: site.name })),
  ];
  return (
    <>
      <FormDialog
        title={
          props.service ? t('invoicing.editService') : t('invoicing.newService')
        }
        isSaving={form.isSaving()}
        failure={failureText(form.failure())}
        onSubmit={form.submit}
        onClose={props.onClose}
      >
        <div class="flex flex-col gap-1.5">
          <span class="text-sm text-ink">{t('invoicing.product')}</span>
          <div class="flex items-center gap-2">
            <span class="min-w-0 flex-1 truncate text-sm text-ink">
              {editor.product()?.name ?? t('invoicing.noProductChosen')}
            </span>
            {/* A saved service keeps its product: end it and add another. */}
            <Show when={!props.service}>
              <Button
                type="button"
                variant="secondary"
                size="sm"
                onClick={() => setPicking(true)}
              >
                {editor.product()
                  ? t('invoicing.changeProduct')
                  : t('invoicing.pickProduct')}
              </Button>
            </Show>
          </div>
          <Show when={props.service}>
            <p class="text-xs text-ink-muted">
              {t('invoicing.serviceProductFixed')}
            </p>
          </Show>
          <Show when={error('productId')}>
            {(message) => (
              <p role="alert" class="text-xs text-failure">
                {message()}
              </p>
            )}
          </Show>
        </div>
        <SelectInput
          label={t('invoicing.site')}
          value={form.draft.siteId}
          options={siteOptions()}
          onChange={(value) => form.setField('siteId', value)}
        />
        <TextInput
          label={t('invoicing.serviceDescription')}
          value={form.draft.description}
          onChange={(value) => form.setField('description', value)}
          hint={t('invoicing.serviceDescriptionHint')}
        />
        <TextInput
          label={t('invoicing.lineQuantity')}
          value={form.draft.quantity}
          onChange={(value) => form.setField('quantity', value)}
          inputMode="decimal"
          error={error('quantity')}
        />
        <TextInput
          label={t('invoicing.priceOverride')}
          value={form.draft.priceOverride}
          onChange={(value) => form.setField('priceOverride', value)}
          inputMode="decimal"
          error={error('priceOverride')}
          hint={(() => {
            const price = editor.price();
            return price
              ? t('invoicing.priceComesFrom', {
                  price: formatMoney(price.priceMinor, props.currency, locale),
                  source: priceSourceLabel(price.source),
                })
              : t('invoicing.priceNeedsProduct');
          })()}
        />
        <SelectInput
          label={t('invoicing.interval')}
          value={form.draft.interval}
          options={recurringIntervalOptions()}
          onChange={(value) => form.setField('interval', value)}
        />
        <SwitchField
          label={t('invoicing.billInAdvance')}
          hint={t('invoicing.billInAdvanceHint')}
          checked={form.draft.billInAdvance}
          onChange={(value) => form.setField('billInAdvance', value)}
        />
        <DateInput
          label={t('invoicing.startDate')}
          value={form.draft.startDate}
          onChange={(value) => form.setField('startDate', value)}
          error={error('startDate')}
        />
        <DateInput
          label={t('invoicing.endDate')}
          value={form.draft.endDate}
          onChange={(value) => form.setField('endDate', value)}
          error={error('endDate')}
          hint={t('invoicing.endDateHint')}
        />
        <p class="text-xs text-ink-muted">
          {(() => {
            const first = editor.firstInvoice();
            return first
              ? t('invoicing.firstInvoice', {
                  date: formatIsoDate(first, locale),
                })
              : t('invoicing.nothingDue');
          })()}
        </p>
      </FormDialog>
      <Show when={picking()}>
        <ProductPickerDialog
          currency={props.currency}
          onPick={(product) => {
            editor.pickProduct(product);
            setPicking(false);
          }}
          onClose={() => setPicking(false)}
        />
      </Show>
    </>
  );
}

/** Set the last day a service runs. */
export function EndServiceDialog(props: {
  companyId: string;
  service: RecurringService;
  today: string;
  onClose(): void;
}) {
  const form = createEndServiceForm({
    companyId: props.companyId,
    service: props.service,
    today: props.today,
    onSaved: props.onClose,
  });
  return (
    <FormDialog
      title={t('invoicing.endService')}
      description={t('invoicing.endServiceDescription', {
        name: props.service.product.name,
      })}
      isSaving={form.isSaving()}
      failure={failureText(form.failure())}
      onSubmit={form.submit}
      onClose={props.onClose}
    >
      <DateInput
        label={t('invoicing.endDate')}
        value={form.draft.endDate}
        onChange={(value) => form.setField('endDate', value)}
        error={fieldMessage(form.errors(), 'endDate')}
      />
    </FormDialog>
  );
}

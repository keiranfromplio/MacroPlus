import { formatLocale, t } from '@app/lib/i18n';
import { Show } from 'solid-js';
import { SelectInput, SwitchField, TextInput } from '../components/fields';
import { FormDialog } from '../components/form-dialog';
import { intervalOptions, kindOptions } from '../components/labels';
import { failureText, fieldMessage } from '../components/messages';
import { type ProductField, productKindAllows } from '../core/drafts';
import { formatTaxRate } from '../core/money';
import type { Product } from '../core/types';
import { createProductEditor } from '../primitives/products-page';

const NO_TAX_RATE = '';

/** Create or edit one product. */
export function ProductDialog(props: {
  product: Product | undefined;
  currency: string;
  defaultTaxRateId: string | null;
  taxRates: { id: string; name: string; rateBps: number }[];
  onClose(): void;
}) {
  const locale = formatLocale();
  const form = createProductEditor({
    product: props.product,
    currency: props.currency,
    locale,
    defaultTaxRateId: props.defaultTaxRateId,
    onSaved: props.onClose,
  });
  const allows = () => productKindAllows(form.draft.kind);
  const error = (field: ProductField) => fieldMessage(form.errors(), field);
  const taxRateOptions = () => [
    { value: NO_TAX_RATE, label: t('invoicing.noTaxRate') },
    ...props.taxRates.map((rate) => ({
      value: rate.id,
      label: `${rate.name} (${formatTaxRate(rate.rateBps, locale)})`,
    })),
  ];

  return (
    <FormDialog
      title={
        props.product ? t('invoicing.editProduct') : t('invoicing.newProduct')
      }
      isSaving={form.isSaving()}
      failure={failureText(form.failure())}
      onSubmit={form.submit}
      onClose={props.onClose}
    >
      <TextInput
        label={t('invoicing.productName')}
        value={form.draft.name}
        onChange={(value) => form.setField('name', value)}
        error={error('name')}
        autofocus
      />
      <SelectInput
        label={t('invoicing.kind')}
        value={form.draft.kind}
        options={kindOptions()}
        onChange={(value) => form.setField('kind', value)}
      />
      <div class="grid grid-cols-2 gap-3">
        <TextInput
          label={t('invoicing.sku')}
          value={form.draft.sku}
          onChange={(value) => form.setField('sku', value)}
        />
        <TextInput
          label={t('invoicing.unit')}
          value={form.draft.unit}
          onChange={(value) => form.setField('unit', value)}
          hint={t('invoicing.unitHint')}
        />
      </div>
      <div class="grid grid-cols-2 gap-3">
        <TextInput
          label={t('invoicing.defaultPrice')}
          value={form.draft.defaultPrice}
          onChange={(value) => form.setField('defaultPrice', value)}
          error={error('defaultPrice')}
          hint={t('invoicing.defaultPriceHint')}
          inputMode="decimal"
        />
        <TextInput
          label={t('invoicing.cost')}
          value={form.draft.cost}
          onChange={(value) => form.setField('cost', value)}
          error={error('cost')}
          inputMode="decimal"
        />
      </div>
      <SelectInput
        label={t('invoicing.taxRate')}
        value={form.draft.taxRateId ?? NO_TAX_RATE}
        options={taxRateOptions()}
        onChange={(value) =>
          form.setField('taxRateId', value === NO_TAX_RATE ? null : value)
        }
      />
      <Show when={allows().interval}>
        <SelectInput
          label={t('invoicing.interval')}
          value={form.draft.defaultInterval}
          options={intervalOptions()}
          onChange={(value) => form.setField('defaultInterval', value)}
        />
        <Show when={form.draft.defaultInterval !== 'none'}>
          <SwitchField
            label={t('invoicing.billInAdvance')}
            hint={t('invoicing.billInAdvanceHint')}
            checked={form.draft.billInAdvance}
            onChange={(value) => form.setField('billInAdvance', value)}
          />
        </Show>
      </Show>
      <Show when={allows().stock}>
        <SwitchField
          label={t('invoicing.stockTracked')}
          checked={form.draft.stockTracked}
          onChange={(value) => form.setField('stockTracked', value)}
        />
        <Show when={form.draft.stockTracked}>
          <SwitchField
            label={t('invoicing.serialised')}
            hint={t('invoicing.serialisedHint')}
            checked={form.draft.serialised}
            onChange={(value) => form.setField('serialised', value)}
          />
        </Show>
      </Show>
    </FormDialog>
  );
}

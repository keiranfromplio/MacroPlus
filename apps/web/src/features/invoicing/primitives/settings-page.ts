import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createMemo } from 'solid-js';
import { useInvoicingContext } from '../context/invoicing-context';
import type { InvoicingFailure } from '../context/sources';
import {
  type SettingsDraft,
  type SettingsField,
  settingsToDraft,
  type TaxRateDraft,
  type TaxRateField,
  taxRateToDraft,
  validateSettingsDraft,
  validateTaxRateDraft,
} from '../core/drafts';
import type { InvoicingSettings, TaxRate } from '../core/types';
import { createDraftForm, type DraftForm } from './draft-form';
import { type ReadView, readView } from './read-state';

export type SettingsPage = {
  settings: Accessor<ReadView<InvoicingSettings>>;
  taxRates: Accessor<ReadView<TaxRate[]>>;
  removeTaxRate(rate: TaxRate): Promise<InvoicingFailure | undefined>;
  refetch(): void;
};

/** The Settings tab's reads, and removing a tax rate. */
export function createSettingsPage(): SettingsPage {
  const context = useInvoicingContext();
  const settings = context.createSettings();
  const taxRates = context.createTaxRates();
  return {
    settings: createMemo(() => readView(settings.settings)),
    taxRates: createMemo(() => readView(taxRates.rates)),
    removeTaxRate: async (rate) => {
      const result = await taxRates.remove.run(rate.id);
      return result.isErr() ? result.error : undefined;
    },
    refetch: () => {
      fireAndForget(settings.settings.refetch(), 'invoicing.refetch');
      fireAndForget(taxRates.rates.refetch(), 'invoicing.refetch');
    },
  };
}

/** The settings form, started from what is saved. */
export function createSettingsEditor(options: {
  settings: InvoicingSettings;
  onSaved?(): void;
}): DraftForm<SettingsDraft, SettingsField> {
  const source = useInvoicingContext().createSettings();
  return createDraftForm({
    initial: settingsToDraft(options.settings),
    validate: validateSettingsDraft,
    save: (input) => source.save.run(input),
    trace: 'invoicing.settings.save',
    onSaved: options.onSaved,
  });
}

/** The tax-rate dialog's form; a rate being edited starts from its values. */
export function createTaxRateEditor(options: {
  rate: TaxRate | undefined;
  locale: string;
  onSaved(): void;
}): DraftForm<TaxRateDraft, TaxRateField> {
  const source = useInvoicingContext().createTaxRates();
  const { rate, locale } = options;
  return createDraftForm({
    initial: rate ? taxRateToDraft(rate, locale) : { name: '', rate: '' },
    validate: (draft) => validateTaxRateDraft(draft, locale),
    save: (input) =>
      rate
        ? source.update.run({ id: rate.id, input })
        : source.create.run(input),
    trace: rate ? 'invoicing.tax_rate.update' : 'invoicing.tax_rate.create',
    onSaved: options.onSaved,
  });
}

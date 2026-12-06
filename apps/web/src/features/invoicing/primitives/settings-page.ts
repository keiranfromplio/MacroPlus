import { beginInteraction } from '@app/observability/flow';
import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createMemo, createSignal } from 'solid-js';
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
import { canTurnBillingOn } from '../core/validation';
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

export type EnableSwitch = {
  /** Whether the team has Billing turned on. */
  isOn: Accessor<boolean>;
  /** A currency and a time zone are saved, so turning on can succeed. */
  canTurnOn: Accessor<boolean>;
  isSaving: Accessor<boolean>;
  /** Why the last change was refused by the service; cleared by the next try. */
  failure: Accessor<InvoicingFailure | undefined>;
  set(on: boolean): Promise<void>;
};

/**
 * The switch that turns Billing on for the team. It follows the saved
 * settings, not what is being typed in the form: the service decides from
 * what is saved, and refuses turning on without a currency and a time zone.
 */
export function createEnableSwitch(
  settings: Accessor<InvoicingSettings>
): EnableSwitch {
  const source = useInvoicingContext().createSettings();
  const [failure, setFailure] = createSignal<InvoicingFailure>();
  return {
    isOn: () => settings().enabled,
    canTurnOn: () => canTurnBillingOn(settings()),
    isSaving: source.setEnabled.isPending,
    failure,
    set: async (on) => {
      setFailure(undefined);
      const interaction = beginInteraction('invoicing.settings.enable', {
        attributes: { enabled: on },
      });
      try {
        const result = await source.setEnabled.run(on);
        if (result.isErr()) setFailure(result.error);
      } finally {
        interaction.end();
      }
    },
  };
}

import { SettingsSection } from '@app/features/settings/primitives';
import { formatLocale, t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { createSignal, For, Show } from 'solid-js';
import { FormFailure } from '../components/list-state';
import { formatTaxRate } from '../core/money';
import type { TaxRate } from '../core/types';

/** The tax-rate list; admins add, edit and remove rates. */
export function TaxRatesSection(props: {
  rates: TaxRate[];
  isAdmin: boolean;
  onAdd(): void;
  onEdit(rate: TaxRate): void;
  /** Resolves with a message when the rate could not be removed. */
  onRemove(rate: TaxRate): Promise<string | undefined>;
}) {
  const [failure, setFailure] = createSignal<string>();
  const remove = async (rate: TaxRate) => {
    setFailure(await props.onRemove(rate));
  };
  return (
    <div class="max-w-xl px-3 pb-6">
      <SettingsSection
        title={t('invoicing.settingsTaxRates')}
        actions={
          <Show when={props.isAdmin}>
            <Button variant="ghost" size="sm" onClick={props.onAdd}>
              {t('invoicing.addTaxRate')}
            </Button>
          </Show>
        }
      >
        <Show
          when={props.rates.length > 0}
          fallback={
            <p class="text-sm text-ink-muted">{t('invoicing.taxRatesEmpty')}</p>
          }
        >
          <For each={props.rates}>
            {(rate) => (
              <div class="flex min-h-10 items-center gap-3 border-b border-edge-divider py-1">
                <span class="min-w-0 flex-1 truncate text-sm text-ink">
                  {rate.name}
                </span>
                <span class="text-sm text-ink tabular-nums">
                  {formatTaxRate(rate.rateBps, formatLocale())}
                </span>
                <Show when={props.isAdmin}>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() => props.onEdit(rate)}
                  >
                    {t('invoicing.edit')}
                  </Button>
                  <Button
                    variant="ghost"
                    size="sm"
                    onClick={() =>
                      fireAndForget(remove(rate), 'invoicing.tax_rate.remove')
                    }
                  >
                    {t('invoicing.remove')}
                  </Button>
                </Show>
              </div>
            )}
          </For>
        </Show>
        <Show when={failure()}>
          {(message) => <FormFailure message={message()} />}
        </Show>
      </SettingsSection>
    </div>
  );
}

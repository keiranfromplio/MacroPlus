import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { createSignal, Match, Show, Switch, untrack } from 'solid-js';
import { BillingError, BillingLoading } from '../components/list-state';
import { failureMessage } from '../components/messages';
import type { TaxRate } from '../core/types';
import { createSettingsPage } from '../primitives/settings-page';
import { SettingsEnable } from './settings-enable';
import { SettingsForm } from './settings-form';
import { TaxRateDialog } from './tax-rate-dialog';
import { TaxRatesSection } from './tax-rates-section';

type RateEditing =
  | { t: 'closed' }
  | { t: 'new' }
  | { t: 'edit'; rate: TaxRate };

/** The Settings tab on a computer. Only admins can change anything. */
export function SettingsView(props: { isAdmin: boolean }) {
  const page = createSettingsPage();
  const [editing, setEditing] = createSignal<RateEditing>({ t: 'closed' });
  usePending(
    'invoicing.settings',
    () => page.settings().t === 'loading' || page.taxRates().t === 'loading'
  );
  const ready = () =>
    page.settings().t === 'ready' && page.taxRates().t === 'ready';
  const failed = () =>
    page.settings().t === 'error' || page.taxRates().t === 'error';
  // The form starts from the settings as first loaded; a later refresh must
  // not replace what is being typed.
  const settingsSnapshot = () => {
    const current = untrack(page.settings);
    return current.t === 'ready' ? current.data : undefined;
  };
  // The switch follows what is saved, so it reads the live settings.
  const settings = () => {
    const current = page.settings();
    return current.t === 'ready' ? current.data : undefined;
  };
  const rates = () => {
    const current = page.taxRates();
    return current.t === 'ready' ? current.data : [];
  };
  const editingRate = () => {
    const current = editing();
    return current.t === 'edit' ? current.rate : undefined;
  };

  return (
    <div class="min-h-0 flex-1 overflow-y-auto">
      <Switch>
        <Match when={failed()}>
          <BillingError onRetry={page.refetch} />
        </Match>
        <Match when={!ready()}>
          <BillingLoading />
        </Match>
        <Match when>
          <Show when={settings()}>
            {(current) => (
              <SettingsEnable settings={current()} isAdmin={props.isAdmin} />
            )}
          </Show>
          <Show when={settingsSnapshot()}>
            {(settings) => (
              <SettingsForm
                settings={settings()}
                taxRates={rates()}
                isAdmin={props.isAdmin}
              />
            )}
          </Show>
          <TaxRatesSection
            rates={rates()}
            isAdmin={props.isAdmin}
            onAdd={() => setEditing({ t: 'new' })}
            onEdit={(rate) => setEditing({ t: 'edit', rate })}
            onRemove={async (rate) => {
              const failure = await page.removeTaxRate(rate);
              if (!failure) return undefined;
              return failure.kind === 'conflict'
                ? t('invoicing.removeTaxRateFailed')
                : failureMessage(failure.kind);
            }}
          />
        </Match>
      </Switch>
      <Switch>
        <Match when={editing().t === 'new'}>
          <TaxRateDialog
            rate={undefined}
            onClose={() => setEditing({ t: 'closed' })}
          />
        </Match>
        <Match when={editingRate()}>
          {(rate) => (
            <TaxRateDialog
              rate={rate()}
              onClose={() => setEditing({ t: 'closed' })}
            />
          )}
        </Match>
      </Switch>
    </div>
  );
}

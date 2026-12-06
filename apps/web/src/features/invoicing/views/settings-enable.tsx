import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Show } from 'solid-js';
import { SwitchField } from '../components/fields';
import { FormFailure } from '../components/list-state';
import { enableFailureMessage } from '../components/messages';
import type { InvoicingSettings } from '../core/types';
import { createEnableSwitch } from '../primitives/settings-page';

/**
 * Turns Billing on for the team. Admins only, and only once a currency and a
 * time zone are saved; the service's refusal is shown beside the switch.
 */
export function SettingsEnable(props: {
  settings: InvoicingSettings;
  isAdmin: boolean;
}) {
  const enable = createEnableSwitch(() => props.settings);
  // Turning off is always allowed; turning on needs the saved setup.
  const disabled = () =>
    !props.isAdmin ||
    enable.isSaving() ||
    (!enable.isOn() && !enable.canTurnOn());
  return (
    <div class="flex max-w-xl flex-col gap-2 px-3 pb-6">
      <SwitchField
        label={t('invoicing.enableBilling')}
        hint={
          enable.isOn() || enable.canTurnOn()
            ? t('invoicing.enableBillingHint')
            : t('invoicing.enableNeedsSetup')
        }
        checked={enable.isOn()}
        onChange={(on) => fireAndForget(enable.set(on), 'invoicing.enable')}
        disabled={disabled()}
      />
      <Show when={enable.failure()}>
        {(failure) => (
          <FormFailure message={enableFailureMessage(failure().kind)} />
        )}
      </Show>
    </div>
  );
}

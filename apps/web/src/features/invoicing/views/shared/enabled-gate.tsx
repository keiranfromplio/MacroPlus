import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { EmptyStatePanel } from '@ui';
import { type JSX, Match, Switch } from 'solid-js';
import { BillingError, BillingLoading } from '../../components/list-state';
import { createBillingEnabled } from '../../primitives/billing-enabled';

/**
 * Shows a tab's content only once the team has turned Billing on, and says
 * so when it has not. `onOpenSettings` is the desktop admin's way to the
 * switch; touch devices pass none and the text says where to go.
 */
export function EnabledGate(props: {
  isAdmin: boolean;
  onOpenSettings?(): void;
  children: JSX.Element;
}) {
  const { enabled, retry } = createBillingEnabled();
  usePending('invoicing.enabled', () => enabled().t === 'loading');
  return (
    <Switch>
      <Match when={enabled().t === 'loading'}>
        <BillingLoading />
      </Match>
      <Match when={enabled().t === 'unavailable'}>
        <BillingError onRetry={retry} />
      </Match>
      <Match when={enabled().t === 'off'}>
        <EmptyStatePanel
          centered
          title={t('invoicing.notEnabled')}
          description={
            props.isAdmin
              ? t('invoicing.notEnabledAdmin')
              : t('invoicing.notEnabledMember')
          }
          primaryAction={
            props.isAdmin && props.onOpenSettings
              ? {
                  label: t('invoicing.openSettings'),
                  onClick: props.onOpenSettings,
                }
              : undefined
          }
        />
      </Match>
      <Match when={enabled().t === 'on'}>{props.children}</Match>
    </Switch>
  );
}

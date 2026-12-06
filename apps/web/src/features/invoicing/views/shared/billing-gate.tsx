import { t } from '@app/lib/i18n';
import { usePending } from '@app/observability/flow';
import { EmptyStatePanel } from '@ui';
import { type JSX, Match, Switch } from 'solid-js';
import { BillingError, BillingLoading } from '../../components/list-state';
import { createBillingAccess } from '../../primitives/access';

/**
 * Shows Billing only to members who may open it. The service decides; this
 * view says why a member sees nothing.
 */
export function BillingGate(props: {
  children(access: { isAdmin: boolean }): JSX.Element;
}) {
  const { access, retry } = createBillingAccess();
  usePending('invoicing.access', () => access().t === 'loading');
  return (
    <Switch>
      <Match when={access().t === 'loading'}>
        <BillingLoading />
      </Match>
      <Match when={access().t === 'unavailable'}>
        <BillingError onRetry={retry} />
      </Match>
      <Match when={access().t === 'denied'}>
        <EmptyStatePanel
          centered
          title={t('invoicing.accessDenied')}
          description={t('invoicing.accessDeniedDetail')}
        />
      </Match>
      <Match when={access()}>
        {(current) => {
          const value = current();
          return value.t === 'allowed'
            ? props.children({ isAdmin: value.isAdmin })
            : null;
        }}
      </Match>
    </Switch>
  );
}

import { usePosthog } from '@app/lib/analytics/posthog';
import {
  RedirectSplit,
  usePageViewTracking,
  withAuth,
} from '@components/app/split-layout/split-router/app-route-shell';
import { Show } from 'solid-js';
import { Invoicing } from './invoicing';
import { createBillingNavigation } from './navigation-adapter';
import { useInvoicingFlag } from './use-invoicing-flag';

function TrackedBillingView() {
  usePageViewTracking('billing');
  return <Invoicing nav={createBillingNavigation()} />;
}

/** The `/billing` route. Redirects home while the feature flag is off. */
export const BillingRouteView = withAuth(() => {
  const enabled = useInvoicingFlag();
  const posthog = usePosthog();
  return (
    <Show
      when={enabled()}
      fallback={
        <Show when={posthog.flagsLoaded()}>
          <RedirectSplit to={{ type: 'component', id: 'home' }} />
        </Show>
      }
    >
      <TrackedBillingView />
    </Show>
  );
});

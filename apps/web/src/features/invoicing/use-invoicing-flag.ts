import { useFeatureFlag } from '@app/lib/analytics/posthog';
import { enableInvoicing } from '@core/constant/featureFlags';
import type { Accessor } from 'solid-js';

/**
 * Whether Billing (customer invoicing) and its navigation entries are shown.
 * When off, the `/billing` route redirects home and no invoicing query is
 * issued. A loading flag is not "off": callers wait for `flagsLoaded`.
 */
export function useInvoicingFlag(): Accessor<boolean> {
  const flag = useFeatureFlag(enableInvoicing);
  return () => flag().enabled;
}

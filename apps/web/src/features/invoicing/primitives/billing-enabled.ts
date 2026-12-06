import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createMemo } from 'solid-js';
import { useInvoicingContext } from '../context/invoicing-context';

export type BillingEnabled =
  | { t: 'loading' }
  | { t: 'unavailable' }
  | { t: 'off' }
  | { t: 'on' };

/**
 * Whether the team has turned Billing on. Customers, Products and Invoices
 * show nothing but an explanation while it is off, so none of their queries
 * run.
 */
export function createBillingEnabled(): {
  enabled: Accessor<BillingEnabled>;
  retry(): void;
} {
  const source = useInvoicingContext().createSettings();
  const enabled = createMemo<BillingEnabled>(() => {
    const settings = source.settings.data();
    if (settings) return settings.enabled ? { t: 'on' } : { t: 'off' };
    return source.settings.isError() ? { t: 'unavailable' } : { t: 'loading' };
  });
  return {
    enabled,
    retry: () => fireAndForget(source.settings.refetch(), 'invoicing.enabled'),
  };
}

import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createMemo } from 'solid-js';
import { useInvoicingContext } from '../context/invoicing-context';

export type BillingAccess =
  | { t: 'loading' }
  | { t: 'denied' }
  | { t: 'unavailable' }
  | { t: 'allowed'; isAdmin: boolean };

/** Whether this member may open Billing, and whether they may change settings. */
export function createBillingAccess(): {
  access: Accessor<BillingAccess>;
  retry(): void;
} {
  const source = useInvoicingContext().createAccess();
  const access = createMemo<BillingAccess>(() => {
    const value = source.data();
    if (value) {
      return value.allowed
        ? { t: 'allowed', isAdmin: value.isAdmin }
        : { t: 'denied' };
    }
    return source.isError() ? { t: 'unavailable' } : { t: 'loading' };
  });
  return {
    access,
    retry: () => fireAndForget(source.refetch(), 'invoicing.access'),
  };
}

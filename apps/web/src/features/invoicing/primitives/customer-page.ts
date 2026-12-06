import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createMemo } from 'solid-js';
import { useInvoicingContext } from '../context/invoicing-context';
import {
  type CustomerDraft,
  type CustomerField,
  customerToDraft,
  validateCustomerDraft,
} from '../core/drafts';
import type { Customer } from '../core/types';
import { createDraftForm, type DraftForm } from './draft-form';

export type CustomerView =
  | { t: 'loading' }
  | { t: 'error' }
  | { t: 'missing' }
  | { t: 'ready'; customer: Customer };

/** One customer's billing profile, or why it is not shown. */
export function createCustomerPage(companyId: Accessor<string>): {
  view: Accessor<CustomerView>;
  retry(): void;
} {
  const source = useInvoicingContext().createCustomer(companyId);
  const view = createMemo<CustomerView>(() => {
    const customer = source.customer.data();
    if (customer) return { t: 'ready', customer };
    if (customer === null) return { t: 'missing' };
    return source.customer.isError() ? { t: 'error' } : { t: 'loading' };
  });
  return {
    view,
    retry: () => fireAndForget(source.customer.refetch(), 'invoicing.customer'),
  };
}

/** The Overview form, started from the saved profile. */
export function createCustomerEditor(options: {
  customer: Customer;
  onSaved?(): void;
}): DraftForm<CustomerDraft, CustomerField> {
  const { customer } = options;
  const source = useInvoicingContext().createCustomer(() => customer.companyId);
  return createDraftForm({
    initial: customerToDraft(customer),
    validate: validateCustomerDraft,
    save: (input) => source.save.run(input),
    trace: 'invoicing.customer.save',
    attributes: { companyId: customer.companyId },
    onSaved: options.onSaved,
  });
}

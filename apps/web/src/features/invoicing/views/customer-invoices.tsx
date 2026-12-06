import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import { createSignal, Show } from 'solid-js';
import { createInvoicesPage } from '../primitives/invoices-page';
import { NewInvoiceDialog } from './new-invoice-dialog';
import { InvoicesList } from './shared/invoices-list';

/** A customer's Invoices tab on a computer: their invoices, and a one-off draft. */
export function CustomerInvoices(props: {
  companyId: string;
  onOpen(invoiceId: string): void;
}) {
  const page = createInvoicesPage({ companyId: () => props.companyId });
  const [creating, setCreating] = createSignal(false);
  return (
    <>
      <InvoicesList
        page={page}
        showCustomer={false}
        onOpen={props.onOpen}
        action={
          <Button variant="primary" onClick={() => setCreating(true)}>
            {t('invoicing.newInvoice')}
          </Button>
        }
      />
      <Show when={creating()}>
        <NewInvoiceDialog
          companyId={props.companyId}
          create={page.create}
          onCreated={props.onOpen}
          onClose={() => setCreating(false)}
        />
      </Show>
    </>
  );
}

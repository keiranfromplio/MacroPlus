import { createInvoicesPage } from '../../primitives/invoices-page';
import { InvoicesList } from '../shared/invoices-list';

/** The Invoices tab on a touch device: the list, read-only. */
export function MobileInvoicesView(props: { onOpen(invoiceId: string): void }) {
  return (
    <InvoicesList
      page={createInvoicesPage({})}
      showCustomer
      onOpen={props.onOpen}
    />
  );
}

/** A customer's invoices on a touch device. */
export function MobileCustomerInvoices(props: {
  companyId: string;
  onOpen(invoiceId: string): void;
}) {
  return (
    <InvoicesList
      page={createInvoicesPage({ companyId: () => props.companyId })}
      showCustomer={false}
      onOpen={props.onOpen}
    />
  );
}

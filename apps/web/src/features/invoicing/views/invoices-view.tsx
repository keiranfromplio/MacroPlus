import { t } from '@app/lib/i18n';
import { Button } from '@ui';
import { Show } from 'solid-js';
import { CompanyPickerDialog } from '../components/company-picker-dialog';
import { DateInput, SelectInput } from '../components/fields';
import { invoiceStatusOptions } from '../components/labels';
import type { InvoiceStatus } from '../core/invoices';
import {
  createCustomerFilterPicker,
  createInvoicesPage,
} from '../primitives/invoices-page';
import { InvoicesList } from './shared/invoices-list';

/** The Invoices tab on a computer: every invoice, filtered, and next month's drafts. */
export function InvoicesView(props: { onOpen(invoiceId: string): void }) {
  const page = createInvoicesPage({});
  const picker = createCustomerFilterPicker();
  const statusOptions = () => [
    { value: '', label: t('invoicing.anyStatus') },
    ...invoiceStatusOptions(),
  ];
  return (
    <>
      <InvoicesList
        page={page}
        showCustomer
        onOpen={props.onOpen}
        emptyTitle={
          page.isNextIssueView()
            ? t('invoicing.nextDraftsEmpty')
            : t('invoicing.invoicesEmpty')
        }
        toolbar={
          <>
            <div class="w-36">
              <SelectInput
                label={t('invoicing.filterStatus')}
                value={page.filter().status ?? ''}
                options={statusOptions()}
                onChange={(value) =>
                  page.setStatus(value === '' ? null : (value as InvoiceStatus))
                }
              />
            </div>
            <DateInput
              label={t('invoicing.filterIssuedFrom')}
              value={page.filter().issuedFrom ?? ''}
              onChange={(value) =>
                page.setIssuedFrom(value === '' ? null : value)
              }
            />
            <DateInput
              label={t('invoicing.filterIssuedTo')}
              value={page.filter().issuedTo ?? ''}
              onChange={(value) =>
                page.setIssuedTo(value === '' ? null : value)
              }
            />
            <div class="flex flex-col gap-1.5">
              <span class="text-sm text-ink">
                {t('invoicing.filterCustomer')}
              </span>
              <Button variant="secondary" onClick={picker.open}>
                {page.customer()?.name ?? t('invoicing.anyCustomer')}
              </Button>
            </div>
            <Show when={page.customer()}>
              <Button variant="ghost" onClick={() => page.setCustomer(null)}>
                {t('invoicing.clearCustomer')}
              </Button>
            </Show>
            <Button
              variant={page.isNextIssueView() ? 'primary' : 'secondary'}
              disabled={page.nextIssue() === undefined}
              onClick={page.showNextIssueDrafts}
            >
              {t('invoicing.nextIssueDrafts')}
            </Button>
            <Button variant="ghost" onClick={page.clearFilter}>
              {t('invoicing.clearFilters')}
            </Button>
          </>
        }
      />
      <Show when={picker.isOpen()}>
        <CompanyPickerDialog
          title={t('invoicing.filterCustomer')}
          description={t('invoicing.filterCustomerDescription')}
          search={picker.search()}
          onSearch={picker.setSearch}
          companies={picker.companies()}
          isLoading={picker.isLoading()}
          isError={picker.isError()}
          onPick={(companyId) => {
            const company = picker.companies().find((c) => c.id === companyId);
            if (company) page.setCustomer(company);
            picker.close();
          }}
          onClose={picker.close}
        />
      </Show>
    </>
  );
}

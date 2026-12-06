import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { Show } from 'solid-js';
import { CompanyPickerDialog } from '../components/company-picker-dialog';
import { failureText } from '../components/messages';
import { createCustomersPage } from '../primitives/customers-page';
import { CustomersList } from './shared/customers-list';

/** The Customers tab on a computer: the list and "Set up billing". */
export function CustomersView(props: { onOpen(companyId: string): void }) {
  const page = createCustomersPage();
  const picker = page.picker;
  const setUp = async (companyId: string) => {
    if (await picker.setUp(companyId)) props.onOpen(companyId);
  };
  return (
    <>
      <CustomersList
        page={page}
        onOpen={props.onOpen}
        action={
          <Button variant="primary" onClick={picker.open}>
            {t('invoicing.setUpBilling')}
          </Button>
        }
      />
      <Show when={picker.isOpen()}>
        <CompanyPickerDialog
          search={picker.search()}
          onSearch={picker.setSearch}
          companies={picker.companies()}
          isLoading={picker.isLoading()}
          isError={picker.isError()}
          isSaving={picker.isSaving()}
          failure={failureText(picker.failure())}
          onPick={(companyId) =>
            fireAndForget(setUp(companyId), 'invoicing.customer.setup')
          }
          onClose={picker.close}
        />
      </Show>
    </>
  );
}

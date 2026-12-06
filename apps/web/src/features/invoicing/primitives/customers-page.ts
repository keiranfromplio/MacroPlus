import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createMemo, createSignal } from 'solid-js';
import { useInvoicingContext } from '../context/invoicing-context';
import type { InvoicingFailure, InvoicingMore } from '../context/sources';
import { newCustomerInput } from '../core/drafts';
import { companiesWithoutBilling, filterCustomers } from '../core/search';
import type { CompanyRef, Customer } from '../core/types';
import { type ReadView, readView } from './read-state';

export type CustomersPage = {
  list: Accessor<ReadView<Customer[]>>;
  search: Accessor<string>;
  setSearch(search: string): void;
  picker: {
    isOpen: Accessor<boolean>;
    open(): void;
    close(): void;
    search: Accessor<string>;
    setSearch(search: string): void;
    companies: Accessor<CompanyRef[]>;
    isLoading: Accessor<boolean>;
    isError: Accessor<boolean>;
    isSaving: Accessor<boolean>;
    failure: Accessor<InvoicingFailure | undefined>;
    /** Sets up billing for the company; true once it has a profile. */
    setUp(companyId: string): Promise<boolean>;
  };
  /** The next page of the list; search and filters cover loaded pages. */
  more: InvoicingMore;
  refetch(): void;
};

/** The Customers tab: companies with billing, and the set-up picker. */
export function createCustomersPage(): CustomersPage {
  const context = useInvoicingContext();
  const customers = context.createCustomers();
  const [search, setSearch] = createSignal('');
  const [isOpen, setOpen] = createSignal(false);
  const [pickerSearch, setPickerSearch] = createSignal('');
  const [failure, setFailure] = createSignal<InvoicingFailure>();
  const company = context.createCompanyPicker(pickerSearch);

  const all = createMemo(() => readView(customers.customers));
  const list = createMemo<ReadView<Customer[]>>(() => {
    const view = all();
    if (view.t !== 'ready') return view;
    return { t: 'ready', data: filterCustomers(view.data, search()) };
  });
  const candidates = createMemo(() =>
    companiesWithoutBilling(
      company.companies(),
      customers.customers.data() ?? []
    )
  );

  return {
    list,
    search,
    setSearch,
    picker: {
      isOpen,
      open: () => {
        setFailure(undefined);
        setOpen(true);
      },
      close: () => {
        setOpen(false);
        setPickerSearch('');
      },
      search: pickerSearch,
      setSearch: setPickerSearch,
      companies: candidates,
      isLoading: company.isLoading,
      isError: company.isError,
      isSaving: customers.create.isPending,
      failure,
      setUp: async (companyId) => {
        const result = await customers.create.run({
          companyId,
          input: newCustomerInput(),
        });
        if (result.isErr()) {
          setFailure(result.error);
          return false;
        }
        setOpen(false);
        setPickerSearch('');
        return true;
      },
    },
    more: customers.customers.more,
    refetch: () => {
      fireAndForget(customers.customers.refetch(), 'invoicing.refetch');
    },
  };
}

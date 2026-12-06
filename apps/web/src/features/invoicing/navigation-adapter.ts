import { useNavigate, useParams } from '@app/lib/split-router';
import {
  billingCustomerInvoiceRoute,
  billingCustomerRoute,
  billingInvoiceRoute,
  billingRoute,
  billingTabRoute,
} from '@app/routes/routes';
import { fireAndForget } from '@core/util/fireAndForget';
import {
  type BillingNavigation,
  DEFAULT_CUSTOMER_SECTION,
  DEFAULT_INVOICING_TAB,
  isCustomerSection,
  isInvoicingTab,
} from './core/navigation';

type BillingParams = {
  tab?: string;
  customerId?: string;
  invoiceId?: string;
  section?: string;
};

/** Billing's location, held by the split's route (`/billing/...`). */
export function createBillingNavigation(): BillingNavigation {
  const params = useParams<BillingParams>();
  const navigate = useNavigate();

  const tab = () => {
    if (params.customerId) return 'customers';
    if (params.invoiceId) return 'invoices';
    return params.tab && isInvoicingTab(params.tab)
      ? params.tab
      : DEFAULT_INVOICING_TAB;
  };
  const section = () => {
    // An invoice under a customer was opened from its Invoices sub-tab.
    if (params.customerId && params.invoiceId) return 'invoices';
    return params.section && isCustomerSection(params.section)
      ? params.section
      : DEFAULT_CUSTOMER_SECTION;
  };

  const openCustomerSection = (
    customerId: string,
    next: ReturnType<typeof section>,
    replace: boolean
  ) =>
    fireAndForget(
      navigate(
        {
          route: billingCustomerRoute,
          params: {
            customerId,
            section: next === DEFAULT_CUSTOMER_SECTION ? undefined : next,
          },
        },
        { replace }
      ),
      'invoicing.navigate'
    );

  return {
    get tab() {
      return tab();
    },
    get customerId() {
      return params.customerId;
    },
    get section() {
      return section();
    },
    get invoiceId() {
      return params.invoiceId;
    },
    openTab: (next) =>
      fireAndForget(
        next === DEFAULT_INVOICING_TAB
          ? navigate({ route: billingRoute }, { replace: true })
          : navigate(
              { route: billingTabRoute, params: { tab: next } },
              { replace: true }
            ),
        'invoicing.navigate'
      ),
    openCustomer: (customerId) =>
      openCustomerSection(customerId, DEFAULT_CUSTOMER_SECTION, false),
    openSection: (next) => {
      const customerId = params.customerId;
      if (customerId) openCustomerSection(customerId, next, true);
    },
    openInvoice: (invoiceId) => {
      const customerId = params.customerId;
      fireAndForget(
        customerId
          ? navigate({
              route: billingCustomerInvoiceRoute,
              params: { customerId, invoiceId },
            })
          : navigate({ route: billingInvoiceRoute, params: { invoiceId } }),
        'invoicing.navigate'
      );
    },
    closeInvoice: () => {
      const customerId = params.customerId;
      if (customerId) {
        openCustomerSection(customerId, 'invoices', false);
        return;
      }
      fireAndForget(
        navigate({ route: billingTabRoute, params: { tab: 'invoices' } }),
        'invoicing.navigate'
      );
    },
    closeCustomer: () =>
      fireAndForget(
        navigate({ route: billingRoute }, { replace: false }),
        'invoicing.navigate'
      ),
  };
}

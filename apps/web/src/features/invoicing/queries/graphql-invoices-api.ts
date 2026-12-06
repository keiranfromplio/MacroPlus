import {
  AddInvoicingInvoiceLineDocument,
  CreateInvoicingOneOffInvoiceDocument,
  CreateInvoicingRecurringServiceDocument,
  DeleteInvoicingDraftDocument,
  InvoicingCompanyCustomerDocument,
  InvoicingCompanyRecurringServicesDocument,
  InvoicingCustomerContextDocument,
  type InvoicingCustomerContextQuery,
  InvoicingInvoiceDocument,
  type InvoicingInvoiceEventKind,
  InvoicingInvoiceEventsDocument,
  type InvoicingInvoiceFieldsFragment,
  type InvoicingInvoiceLineFieldsFragment,
  type InvoicingInvoiceStatus,
  InvoicingInvoicesDocument,
  type InvoicingInvoiceWithLinesFieldsFragment,
  type InvoicingLineKind,
  InvoicingProductDocument,
  type InvoicingRecurringServiceFieldsFragment,
  RemoveInvoicingInvoiceLineDocument,
  ReorderInvoicingInvoiceLinesDocument,
  ResetInvoicingInvoiceLineDocument,
  UpdateInvoicingInvoiceHeaderDocument,
  UpdateInvoicingInvoiceLineDocument,
  UpdateInvoicingRecurringServiceDocument,
} from '@service-storage/graphql/generated/graphql';
import type { Client } from '@urql/core';
import { match } from 'ts-pattern';
import type { InvoicesApi } from '../context/invoices-api';
import type { InvoicingPage } from '../context/invoicing-api';
import type {
  Invoice,
  InvoiceEvent,
  InvoiceEventKind,
  InvoiceLine,
  InvoiceLineInput,
  InvoiceStatus,
  InvoiceSummary,
} from '../core/invoices';
import {
  INTERVAL_MONTHS,
  type RecurringInterval,
  type RecurringService,
  type RecurringServiceInput,
} from '../core/recurring';
import type { Product } from '../core/types';
import {
  blankToNull,
  call,
  companyNames,
  graphqlRequests,
  refusal,
  teamInvoicing,
  toProduct,
} from './graphql-api';

/**
 * `InvoicesApi` (recurring services, draft invoices and their edits) over
 * the invoicing GraphQL API. The schema and the feature differ in a few
 * places, reconciled here so nothing above this file changes:
 *
 * - An invoice and a service name the billing profile (`customerId`); the
 *   feature names the CRM company. A profile's company, site names, own
 *   prices and services are read once per customer (`customerContext`) and
 *   kept for the edits that follow; a list's first page and opening an
 *   invoice read them again.
 * - A recurring line's `servicePriceMinor` is not on the wire. It is what
 *   the service resolves to, as the server prices a reset: the service's own
 *   price, else the customer's price for the product, else the product's.
 * - The trail arrives newest first and the feature wants it oldest first.
 * - There is no move of one line: the whole order is sent.
 * - An invoice has no number before approval (step 3).
 */

const PAGE_SIZE = 50;

const INVOICE_STATUS: Record<InvoiceStatus, InvoicingInvoiceStatus> = {
  draft: 'DRAFT',
  approved: 'APPROVED',
  sent: 'SENT',
  'part-paid': 'PART_PAID',
  paid: 'PAID',
  void: 'VOID',
};

function toStatus(status: InvoicingInvoiceStatus): InvoiceStatus {
  return match(status)
    .with('DRAFT', () => 'draft' as const)
    .with('APPROVED', () => 'approved' as const)
    .with('SENT', () => 'sent' as const)
    .with('PART_PAID', () => 'part-paid' as const)
    .with('PAID', () => 'paid' as const)
    .with('VOID', () => 'void' as const)
    .exhaustive();
}

function toLineKind(kind: InvoicingLineKind): InvoiceLine['kind'] {
  return match(kind)
    .with('RECURRING', () => 'recurring' as const)
    .with('PRODUCT', () => 'product' as const)
    .with('LABOUR', () => 'labour' as const)
    .with('TEXT', () => 'text' as const)
    .exhaustive();
}

/** A deleted draft has no trail to show, so `DELETED` has no kind. */
function toEventKind(kind: InvoicingInvoiceEventKind): InvoiceEventKind | null {
  return match(kind)
    .with('DRAFTED', () => 'drafted' as const)
    .with('RECURRING_SYNCED', () => 'recurring-synced' as const)
    .with('HEADER_EDITED', () => 'header-edited' as const)
    .with('LINE_ADDED', () => 'line-added' as const)
    .with('LINE_UPDATED', () => 'line-edited' as const)
    .with('LINE_REMOVED', () => 'line-removed' as const)
    .with('LINES_REORDERED', () => 'lines-reordered' as const)
    .with('LINE_RESET', () => 'line-reset' as const)
    .with('DELETED', () => null)
    .exhaustive();
}

function toInterval(months: number): RecurringInterval {
  return match(months)
    .with(3, () => 'quarterly' as const)
    .with(12, () => 'annual' as const)
    .otherwise(() => 'monthly' as const);
}

type ServiceFields = InvoicingRecurringServiceFieldsFragment;

type CustomerFields = NonNullable<
  NonNullable<InvoicingCustomerContextQuery['user']['invoicing']>['customer']
>;

/** What a customer's invoices need from its billing profile. */
type CustomerContext = {
  companyId: string;
  companyName: string;
  siteNames: Map<string, string>;
  prices: Map<string, number>;
  services: Map<string, ServiceFields>;
  /** Default prices of the products its services bill. */
  productPrices: Map<string, number>;
};

function toRecurringService(
  fields: ServiceFields,
  companyId: string,
  product: Product
): RecurringService {
  return {
    id: fields.id,
    companyId,
    siteId: fields.siteId ?? null,
    product,
    description: fields.description ?? '',
    quantityMilli: fields.quantityMilli,
    priceOverrideMinor: fields.priceOverrideMinor ?? null,
    interval: toInterval(fields.intervalMonths),
    billInAdvance: fields.billInAdvance,
    startDate: fields.startDate,
    endDate: fields.endDate ?? null,
  };
}

/** What a recurring line's service charges now, as a reset would set it. */
function servicePrice(
  line: InvoicingInvoiceLineFieldsFragment,
  context: CustomerContext
): number {
  const service = line.recurringServiceId
    ? context.services.get(line.recurringServiceId)
    : undefined;
  if (!service) return line.unitPriceMinor ?? 0;
  return (
    service.priceOverrideMinor ??
    context.prices.get(service.productId) ??
    context.productPrices.get(service.productId) ??
    line.unitPriceMinor ??
    0
  );
}

function toLine(
  fields: InvoicingInvoiceLineFieldsFragment,
  context: CustomerContext
): InvoiceLine {
  const kind = toLineKind(fields.kind);
  const recurring =
    kind === 'recurring' &&
    fields.recurringServiceId &&
    fields.periodStart &&
    fields.periodEnd
      ? {
          serviceId: fields.recurringServiceId,
          periodStart: fields.periodStart,
          periodEnd: fields.periodEnd,
          handEdited: fields.handEdited,
          servicePriceMinor: servicePrice(fields, context),
        }
      : null;
  return {
    id: fields.id,
    kind,
    siteId: fields.siteId ?? null,
    description: fields.description,
    productId: fields.productId ?? null,
    quantityMilli: fields.quantityMilli ?? 0,
    unitPriceMinor: fields.unitPriceMinor ?? 0,
    taxRateId: fields.taxRateId ?? null,
    recurring,
  };
}

function toSummary(
  fields: InvoicingInvoiceFieldsFragment,
  context: CustomerContext
): InvoiceSummary {
  const siteId = fields.siteId ?? null;
  return {
    id: fields.id,
    companyId: context.companyId,
    companyName: context.companyName,
    siteId,
    siteName: siteId ? (context.siteNames.get(siteId) ?? null) : null,
    status: toStatus(fields.status),
    // Numbers are assigned at approval, which arrives with step 3.
    number: null,
    issueDate: fields.issueDate,
    dueDate: fields.dueDate,
    currency: fields.currency,
    totalMinor: fields.totalMinor,
  };
}

function toInvoice(
  fields: InvoicingInvoiceWithLinesFieldsFragment,
  context: CustomerContext
): Invoice {
  return {
    ...toSummary(fields, context),
    version: fields.rowVersion,
    oneOff: fields.oneOff,
    lines: [...fields.lines]
      .sort((a, b) => a.position - b.position)
      .map((line) => toLine(line, context)),
  };
}

/** A line's fields as the service takes them; a text line has only its text. */
function lineFields(input: InvoiceLineInput) {
  if (input.kind === 'text') return { description: input.description };
  return {
    description: input.description,
    quantityMilli: input.quantityMilli,
    unitPriceMinor: input.unitPriceMinor,
    // Null asks the service for the product's rate, else the team's.
    taxRateId: input.taxRateId,
  };
}

const LINE_KIND: Record<InvoiceLineInput['kind'], InvoicingLineKind> = {
  text: 'TEXT',
  product: 'PRODUCT',
  labour: 'LABOUR',
};

/** Every field of a service write; on an update, null clears a field. */
function serviceFields(input: RecurringServiceInput) {
  return {
    siteId: input.siteId,
    description: blankToNull(input.description),
    quantityMilli: input.quantityMilli,
    priceOverrideMinor: input.priceOverrideMinor,
    intervalMonths: INTERVAL_MONTHS[input.interval],
    billInAdvance: input.billInAdvance,
    startDate: input.startDate,
    endDate: input.endDate,
  };
}

export function createGraphqlInvoicesApi(client: () => Client): InvoicesApi {
  const { query, mutation } = graphqlRequests(client);
  const contexts = new Map<string, CustomerContext>();

  /** The catalogue entries of `ids`, read in parallel. */
  async function productsById(ids: Iterable<string>, signal?: AbortSignal) {
    const unique = [...new Set(ids)];
    const products = await Promise.all(
      unique.map(async (id) => {
        const data = await query(InvoicingProductDocument, { id }, signal);
        return toProduct(teamInvoicing(data.user.invoicing).product);
      })
    );
    return new Map(products.map((product) => [product.id, product]));
  }

  async function readCustomerContext(
    customerId: string,
    signal?: AbortSignal
  ): Promise<CustomerContext> {
    const data = await query(
      InvoicingCustomerContextDocument,
      { customerId },
      signal
    );
    const customer: CustomerFields = teamInvoicing(
      data.user.invoicing
    ).customer;
    const services = new Map(
      customer.recurringServices.map((service) => [service.id, service])
    );
    const prices = new Map(
      customer.prices.map((price) => [price.productId, price.priceMinor])
    );
    // Only a product no service or customer price covers needs its default.
    const unpriced = [...services.values()]
      .filter(
        (service) =>
          service.priceOverrideMinor == null && !prices.has(service.productId)
      )
      .map((service) => service.productId);
    const [names, products] = await Promise.all([
      companyNames([customer.companyId], signal),
      productsById(unpriced, signal),
    ]);
    const context: CustomerContext = {
      companyId: customer.companyId,
      companyName: names.get(customer.companyId) ?? '',
      siteNames: new Map(customer.sites.map((site) => [site.id, site.name])),
      prices,
      services,
      productPrices: new Map(
        [...products.values()].map((product) => [
          product.id,
          product.defaultPriceMinor,
        ])
      ),
    };
    contexts.set(customerId, context);
    return context;
  }

  /** The customer's context, read again when `fresh` or not yet known. */
  async function customerContext(
    customerId: string,
    options: { fresh: boolean; signal?: AbortSignal }
  ) {
    const known = contexts.get(customerId);
    if (known && !options.fresh) return known;
    return await readCustomerContext(customerId, options.signal);
  }

  /** An edit's reply in the feature's terms. */
  async function edited(fields: InvoicingInvoiceWithLinesFieldsFragment) {
    const context = await customerContext(fields.customerId, { fresh: false });
    return toInvoice(fields, context);
  }

  /** The billing profile of a company, for calls that name it. */
  async function customerIdOf(companyId: string, signal?: AbortSignal) {
    const data = await query(
      InvoicingCompanyCustomerDocument,
      { companyId },
      signal
    );
    const customer = teamInvoicing(data.user.invoicing).companyCustomer;
    if (!customer) throw refusal('NOT_FOUND', 'customer not found');
    return customer.id;
  }

  async function namedService(fields: ServiceFields, companyId: string) {
    const products = await productsById([fields.productId]);
    const product = products.get(fields.productId);
    if (!product) throw refusal('NOT_FOUND', 'product not found');
    return toRecurringService(fields, companyId, product);
  }

  return {
    listRecurringServices: (companyId, options) =>
      call(async () => {
        const data = await query(
          InvoicingCompanyRecurringServicesDocument,
          { companyId },
          options?.signal
        );
        const customer = teamInvoicing(data.user.invoicing).companyCustomer;
        const services = customer?.recurringServices ?? [];
        const products = await productsById(
          services.map((service) => service.productId),
          options?.signal
        );
        return services
          .flatMap((service) => {
            const product = products.get(service.productId);
            return product
              ? [toRecurringService(service, companyId, product)]
              : [];
          })
          .sort((a, b) => a.startDate.localeCompare(b.startDate));
      }),
    createRecurringService: (companyId, input) =>
      call(async () => {
        const data = await mutation(CreateInvoicingRecurringServiceDocument, {
          input: {
            customerId: await customerIdOf(companyId),
            productId: input.productId,
            ...serviceFields(input),
          },
        });
        return await namedService(
          data.createInvoicingRecurringService,
          companyId
        );
      }),
    // A service's product is fixed: the editor does not offer to change it.
    updateRecurringService: (companyId, serviceId, input) =>
      call(async () => {
        const data = await mutation(UpdateInvoicingRecurringServiceDocument, {
          id: serviceId,
          input: serviceFields(input),
        });
        return await namedService(
          data.updateInvoicingRecurringService,
          companyId
        );
      }),
    endRecurringService: (companyId, serviceId, endDate) =>
      call(async () => {
        const data = await mutation(UpdateInvoicingRecurringServiceDocument, {
          id: serviceId,
          input: { endDate },
        });
        return await namedService(
          data.updateInvoicingRecurringService,
          companyId
        );
      }),

    listInvoices: ({ filter, after, signal }) =>
      call(async (): Promise<InvoicingPage<InvoiceSummary>> => {
        const customerId = filter.companyId
          ? await customerIdOf(filter.companyId, signal)
          : undefined;
        const data = await query(
          InvoicingInvoicesDocument,
          {
            customerId,
            status: filter.status ? INVOICE_STATUS[filter.status] : undefined,
            issuedFrom: filter.issuedFrom ?? undefined,
            issuedTo: filter.issuedTo ?? undefined,
            after,
            limit: PAGE_SIZE,
          },
          signal
        );
        const page = teamInvoicing(data.user.invoicing).invoices;
        // A list's first page reads its customers again; later pages reuse them.
        const customerIds = [
          ...new Set(page.items.map((invoice) => invoice.customerId)),
        ];
        const read = await Promise.all(
          customerIds.map(
            async (id) =>
              [
                id,
                await customerContext(id, {
                  fresh: after === undefined,
                  signal,
                }),
              ] as const
          )
        );
        const byCustomer = new Map(read);
        return {
          items: page.items.flatMap((invoice) => {
            const context = byCustomer.get(invoice.customerId);
            return context ? [toSummary(invoice, context)] : [];
          }),
          nextCursor: page.nextCursor ?? null,
        };
      }),
    getInvoice: (invoiceId, options) =>
      call(async () => {
        const data = await query(
          InvoicingInvoiceDocument,
          { id: invoiceId },
          options?.signal
        );
        const invoice = teamInvoicing(data.user.invoicing).invoice;
        const context = await customerContext(invoice.customerId, {
          fresh: true,
          signal: options?.signal,
        });
        return toInvoice(invoice, context);
      }),
    // The service sends the trail newest first; the feature reads it oldest
    // first. A line's text names it while the line is still on the invoice.
    listInvoiceEvents: (invoiceId, options) =>
      call(async () => {
        const data = await query(
          InvoicingInvoiceEventsDocument,
          { id: invoiceId },
          options?.signal
        );
        const invoice = teamInvoicing(data.user.invoicing).invoice;
        const lineText = new Map(
          invoice.lines.map((line) => [line.id, line.description])
        );
        return [...invoice.events]
          .reverse()
          .flatMap((event): InvoiceEvent[] => {
            const kind = toEventKind(event.kind);
            if (kind === null) return [];
            return [
              {
                id: event.id,
                kind,
                // A DateTime scalar: RFC 3339 text on the wire.
                at: typeof event.createdAt === 'string' ? event.createdAt : '',
                actorId: event.actorUserId ?? null,
                detail: event.lineId ? (lineText.get(event.lineId) ?? '') : '',
              },
            ];
          });
      }),

    createInvoice: (input) =>
      call(async () => {
        const data = await mutation(CreateInvoicingOneOffInvoiceDocument, {
          input: {
            customerId: await customerIdOf(input.companyId),
            siteId: input.siteId,
            issueDate: input.issueDate,
            dueDate: input.dueDate,
          },
        });
        return await edited(data.createInvoicingOneOffInvoice);
      }),
    updateInvoiceHeader: (invoiceId, version, input) =>
      call(async () => {
        const data = await mutation(UpdateInvoicingInvoiceHeaderDocument, {
          id: invoiceId,
          rowVersion: version,
          input: {
            siteId: input.siteId,
            issueDate: input.issueDate,
            dueDate: input.dueDate,
          },
        });
        return await edited(data.updateInvoicingInvoiceHeader);
      }),
    addInvoiceLine: (invoiceId, version, input, index) =>
      call(async () => {
        const data = await mutation(AddInvoicingInvoiceLineDocument, {
          invoiceId,
          rowVersion: version,
          input: {
            kind: LINE_KIND[input.kind],
            productId: input.kind === 'text' ? undefined : input.productId,
            ...lineFields(input),
            index,
          },
        });
        return await edited(data.addInvoicingInvoiceLine);
      }),
    updateInvoiceLine: (invoiceId, version, lineId, input) =>
      call(async () => {
        const data = await mutation(UpdateInvoicingInvoiceLineDocument, {
          invoiceId,
          lineId,
          rowVersion: version,
          input: lineFields(input),
        });
        return await edited(data.updateInvoicingInvoiceLine);
      }),
    // The service refuses a recurring line (`CONFLICT`): its service decides
    // whether it is billed. The editor does not offer it.
    removeInvoiceLine: (invoiceId, version, lineId) =>
      call(async () => {
        const data = await mutation(RemoveInvoicingInvoiceLineDocument, {
          invoiceId,
          lineId,
          rowVersion: version,
        });
        return await edited(data.removeInvoicingInvoiceLine);
      }),
    // One move is the whole order with the line in its new place, against
    // the version the editor holds, so a line added elsewhere is a conflict.
    moveInvoiceLine: (invoiceId, version, lineId, toIndex) =>
      call(async () => {
        const data = await query(InvoicingInvoiceDocument, { id: invoiceId });
        const invoice = teamInvoicing(data.user.invoicing).invoice;
        if (invoice.rowVersion !== version) {
          throw refusal('CONFLICT', 'the invoice changed since it was read');
        }
        const order = [...invoice.lines]
          .sort((a, b) => a.position - b.position)
          .map((line) => line.id)
          .filter((id) => id !== lineId);
        if (order.length === invoice.lines.length) {
          throw refusal('NOT_FOUND', 'line not found');
        }
        order.splice(toIndex, 0, lineId);
        const reordered = await mutation(ReorderInvoicingInvoiceLinesDocument, {
          invoiceId,
          rowVersion: version,
          lineIds: order,
        });
        return await edited(reordered.reorderInvoicingInvoiceLines);
      }),
    resetInvoiceLine: (invoiceId, version, lineId) =>
      call(async () => {
        const data = await mutation(ResetInvoicingInvoiceLineDocument, {
          invoiceId,
          lineId,
          rowVersion: version,
        });
        return await edited(data.resetInvoicingInvoiceLine);
      }),
    deleteInvoice: (invoiceId, version) =>
      call(async () => {
        await mutation(DeleteInvoicingDraftDocument, {
          id: invoiceId,
          rowVersion: version,
        });
      }),
  };
}

import { fireAndForget } from '@core/util/fireAndForget';
import { type Accessor, createMemo, createSignal } from 'solid-js';
import { useInvoicingContext } from '../context/invoicing-context';
import type { InvoicingFailure } from '../context/sources';
import {
  emptySiteDraft,
  type SiteDraft,
  type SiteField,
  siteToDraft,
  validateSiteDraft,
} from '../core/drafts';
import type { CustomerSite } from '../core/types';
import { createDraftForm, type DraftForm } from './draft-form';
import { type ReadView, readView } from './read-state';

export type SiteEditing =
  | { t: 'closed' }
  | { t: 'new' }
  | { t: 'edit'; site: CustomerSite };

export type SitesPage = {
  list: Accessor<ReadView<CustomerSite[]>>;
  editing: Accessor<SiteEditing>;
  startNew(): void;
  startEdit(site: CustomerSite): void;
  closeEditor(): void;
  remove(site: CustomerSite): Promise<InvoicingFailure | undefined>;
  refetch(): void;
};

/** A customer's Sites tab: the list and which site is open. */
export function createSitesPage(companyId: Accessor<string>): SitesPage {
  const sites = useInvoicingContext().createSites(companyId);
  const [editing, setEditing] = createSignal<SiteEditing>({ t: 'closed' });
  return {
    list: createMemo(() => readView(sites.sites)),
    editing,
    startNew: () => setEditing({ t: 'new' }),
    startEdit: (site) => setEditing({ t: 'edit', site }),
    closeEditor: () => setEditing({ t: 'closed' }),
    remove: async (site) => {
      const result = await sites.remove.run(site.id);
      return result.isErr() ? result.error : undefined;
    },
    refetch: () => {
      fireAndForget(sites.sites.refetch(), 'invoicing.refetch');
    },
  };
}

/** The site dialog's form; a site being edited starts from its values. */
export function createSiteEditor(options: {
  companyId: string;
  site: CustomerSite | undefined;
  onSaved(): void;
}): DraftForm<SiteDraft, SiteField> {
  const { site } = options;
  const source = useInvoicingContext().createSites(() => options.companyId);
  return createDraftForm({
    initial: site ? siteToDraft(site) : emptySiteDraft(),
    validate: validateSiteDraft,
    save: (input) =>
      site
        ? source.update.run({ id: site.id, input })
        : source.create.run(input),
    trace: site ? 'invoicing.site.update' : 'invoicing.site.create',
    attributes: { companyId: options.companyId },
    onSaved: options.onSaved,
  });
}

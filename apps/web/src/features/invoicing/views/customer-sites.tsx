import { t } from '@app/lib/i18n';
import { fireAndForget } from '@core/util/fireAndForget';
import { Button } from '@ui';
import { createSignal, Match, Show, Switch } from 'solid-js';
import { failureMessage } from '../components/messages';
import type { CustomerSite } from '../core/types';
import { createSitesPage, type SiteEditing } from '../primitives/sites-page';
import { SitesList } from './shared/sites-list';
import { SiteDialog } from './site-dialog';

function editingSite(editing: SiteEditing) {
  return editing.t === 'edit' ? editing.site : undefined;
}

/** The Sites sub-tab on a computer: add, edit and remove sites. */
export function CustomerSites(props: { companyId: string }) {
  const page = createSitesPage(() => props.companyId);
  const [error, setError] = createSignal<string>();
  const remove = async (site: CustomerSite) => {
    const failure = await page.remove(site);
    setError(failure ? failureMessage(failure.kind) : undefined);
  };
  return (
    <>
      <Show when={error()}>
        {(message) => (
          <p role="alert" class="px-3 text-sm text-failure">
            {message()}
          </p>
        )}
      </Show>
      <SitesList
        page={page}
        action={
          <div class="px-3">
            <Button variant="primary" onClick={page.startNew}>
              {t('invoicing.addSite')}
            </Button>
          </div>
        }
        onEdit={page.startEdit}
        onRemove={(site) =>
          fireAndForget(remove(site), 'invoicing.site.remove')
        }
      />
      <Switch>
        <Match when={page.editing().t === 'new'}>
          <SiteDialog
            companyId={props.companyId}
            site={undefined}
            onClose={page.closeEditor}
          />
        </Match>
        <Match when={editingSite(page.editing())}>
          {(site) => (
            <SiteDialog
              companyId={props.companyId}
              site={site()}
              onClose={page.closeEditor}
            />
          )}
        </Match>
      </Switch>
    </>
  );
}

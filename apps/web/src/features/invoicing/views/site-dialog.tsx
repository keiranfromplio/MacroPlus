import { t } from '@app/lib/i18n';
import { TextAreaInput, TextInput } from '../components/fields';
import { FormDialog } from '../components/form-dialog';
import { failureText, fieldMessage } from '../components/messages';
import type { SiteField } from '../core/drafts';
import type { CustomerSite } from '../core/types';
import { createSiteEditor } from '../primitives/sites-page';

/** Create or edit one site of a customer. */
export function SiteDialog(props: {
  companyId: string;
  site: CustomerSite | undefined;
  onClose(): void;
}) {
  const form = createSiteEditor({
    companyId: props.companyId,
    site: props.site,
    onSaved: props.onClose,
  });
  const error = (field: SiteField) => fieldMessage(form.errors(), field);
  return (
    <FormDialog
      title={props.site ? t('invoicing.editSite') : t('invoicing.newSite')}
      isSaving={form.isSaving()}
      failure={failureText(form.failure())}
      onSubmit={form.submit}
      onClose={props.onClose}
    >
      <TextInput
        label={t('invoicing.siteName')}
        value={form.draft.name}
        onChange={(value) => form.setField('name', value)}
        error={error('name')}
        autofocus
      />
      <TextAreaInput
        label={t('invoicing.address')}
        value={form.draft.address}
        onChange={(value) => form.setField('address', value)}
      />
      <TextAreaInput
        label={t('invoicing.billingEmailsTo')}
        value={form.draft.billingEmailsTo}
        onChange={(value) => form.setField('billingEmailsTo', value)}
        error={error('billingEmailsTo')}
        hint={t('invoicing.billingEmailsHint')}
      />
      <TextAreaInput
        label={t('invoicing.billingEmailsCc')}
        value={form.draft.billingEmailsCc}
        onChange={(value) => form.setField('billingEmailsCc', value)}
        error={error('billingEmailsCc')}
        hint={t('invoicing.billingEmailsHint')}
      />
    </FormDialog>
  );
}

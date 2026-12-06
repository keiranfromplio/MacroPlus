import { t } from '@app/lib/i18n';
import { DateInput, SelectInput } from '../components/fields';
import { FormDialog } from '../components/form-dialog';
import { failureText, fieldMessage } from '../components/messages';
import type { InvoicesPage } from '../primitives/invoices-page';
import { createNewInvoiceEditor } from '../primitives/invoices-page';

/** A one-off invoice for a customer: a draft to fill in. */
export function NewInvoiceDialog(props: {
  companyId: string;
  create: InvoicesPage['create'];
  onCreated(invoiceId: string): void;
  onClose(): void;
}) {
  const editor = createNewInvoiceEditor({
    companyId: props.companyId,
    create: props.create,
    onCreated: props.onCreated,
  });
  const form = editor.form;
  const siteOptions = () => [
    { value: '', label: t('invoicing.noSite') },
    ...editor.sites().map((site) => ({ value: site.id, label: site.name })),
  ];
  return (
    <FormDialog
      title={t('invoicing.newInvoice')}
      description={t('invoicing.newInvoiceDescription')}
      isSaving={form.isSaving()}
      failure={failureText(form.failure())}
      submitLabel={t('invoicing.createDraft')}
      onSubmit={form.submit}
      onClose={props.onClose}
    >
      <SelectInput
        label={t('invoicing.site')}
        value={form.draft.siteId}
        options={siteOptions()}
        onChange={(value) => form.setField('siteId', value)}
      />
      <DateInput
        label={t('invoicing.issueDate')}
        value={form.draft.issueDate}
        onChange={editor.setIssueDate}
        error={fieldMessage(form.errors(), 'issueDate')}
      />
      <DateInput
        label={t('invoicing.dueDate')}
        value={form.draft.dueDate}
        onChange={editor.setDueDate}
        error={fieldMessage(form.errors(), 'dueDate')}
      />
    </FormDialog>
  );
}

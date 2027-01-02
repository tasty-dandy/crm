import { useState } from "react";
import { Link } from "react-router";
import type { Account } from "../../api/types/Account.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { Specialization } from "../../api/types/Specialization.ts";
import type { ContactAccount } from "../../api/types/ContactAccount.ts";
import type { ContactSummary } from "../../api/types/ContactSummary.ts";
import { useTenant } from "../../core/tenant.ts";
import { Button, Dialog, ErrorNote, TextInput } from "../../ui/controls.tsx";
import { useIndustryNames } from "../accounts/industries.ts";
import { ACCOUNTS } from "../accounts/kind.ts";
import { AddedInputs, isAboutAdded, useAdded } from "../records/Added.tsx";
import { type Choice, Picker } from "../records/Picker.tsx";
import { type NamedRow, useReplacements } from "../records/OnlyOne.tsx";
import { OfRecord, RowSpecializationParts, useRowSpecializations } from "../records/specializations.tsx";
import { useStart, WithPresets } from "../presets/useStart.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { type Values, valuesOf } from "../schemas/values.ts";
import { CONTACTS, fullName, jobTitleLabel, LINKS } from "./kind.ts";
import { useLinks } from "./queries.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";

export function AccountPicker(props: {
  label: string;
  optional?: boolean;
  value: Choice | null;
  onChange: (choice: Choice | null) => void;
  error?: string | null;
}) {
  const industry = useIndustryNames().short;
  return (
    <Picker<Account>
      {...props}
      kind={ACCOUNTS}
      search={t.contacts.searchAccount}
      noMatch={t.contacts.noAccountFound}
      choiceOf={(account) => ({ id: account.id, name: account.name, note: account.industry && industry(account.industry) })}
    />
  );
}

/** Two people linked: one side is known, the other one is looked for. */
type Known = { action: ScreenAction } & ({ contactId: string } | { account: Choice });

/** Links a contact and an account that both exist. */
export function AddLink(props: Known & { onClose: () => void }) {
  return (
    <WithPresets target={LINKS} parent={"contactId" in props ? props.contactId : undefined}>
      {(presets) => <LinkForm {...props} presets={presets} />}
    </WithPresets>
  );
}

function LinkForm({
  action,
  onClose,
  presets,
  ...known
}: Known & { presets: AvailablePreset[]; onClose: () => void }) {
  const { path } = useTenant();
  const [choice, setChoice] = useState<Choice | null>(null);
  const [missing, setMissing] = useState(false);
  const { add } = useLinks(action, onClose);
  // Already read by the page of the record.
  const schemas = useSchemas().data ?? [];
  const start = useStart({ target: LINKS, schemas, presets, usual: { job_title: "" } });
  const link = {
    contact_id: "account" in known ? choice?.id : known.contactId,
    account_id: "account" in known ? known.account.id : choice?.id,
    job_title: start.draft.job_title || null,
    extended: valuesOf(start.properties, start.extended, schemas),
  };
  const specialized = useRowSpecializations({ target: LINKS, schemas, record: link });
  const error = missing && !choice ? t.contacts.chooseInList : problemOf(add.error, "account_id");
  return (
    <Dialog title={named(action.names)} onClose={onClose}>
      <form
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (add.isPending) return;
          setMissing(true);
          const { contact_id, account_id, ...rest } = link;
          if (!contact_id || !account_id) return;
          add.mutate({ contactId: contact_id, account_id, ...rest, specializations: specialized.given });
        }}
      >
        {start.choice}
        {"account" in known ? (
          <>
            <p>
              {t.contacts.notKnownYet}{" "}
              <Link to={path(`contacts/nouveau?compte=${known.account.id}`)}>{t.contacts.createOne}</Link>
            </p>
            <Picker<ContactSummary>
              kind={CONTACTS}
              label={t.contacts.contact}
              search={t.contacts.searchContact}
              noMatch={t.contacts.noContactFound}
              choiceOf={(contact) => ({
                id: contact.id,
                name: fullName(contact),
                note: contact.accounts.map(({ name }) => name).join(", ") || (contact.emails[0]?.value ?? null),
              })}
              value={choice}
              onChange={setChoice}
              error={error}
            />
          </>
        ) : (
          <AccountPicker label={t.contacts.account} value={choice} onChange={setChoice} error={error} />
        )}
        <TextInput
          label={jobTitleLabel()}
          optional
          value={start.draft.job_title}
          onChange={(job_title) => start.set({ job_title })}
          error={problemOf(add.error, "job_title")}
        />
        <AddedInputs
          fields={start.properties}
          drafts={start.extended}
          onChange={start.setExtended}
          schemas={schemas}
          error={add.error}
          live={{ target: LINKS, record: link, of: link.contact_id || undefined }}
        />
        <RowSpecializationParts of={specialized} refused={add.error} />
        {!error && !isAboutAdded(add.error) && <ErrorNote error={add.error} />}
        <div className="row">
          <Button type="submit" primary busy={add.isPending}>
            {t.common.add}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

export interface LinkShown {
  contactId: string;
  contactName: string;
  accountId: string;
  accountName: string;
  jobTitle: string | null;
  extended: Values;
  specializations: Specialization[];
  /** To the other accounts of this contact. */
  others: NamedRow[];
}

/** Those of a contact, without this one. */
export const otherLinks = (accounts: ContactAccount[], accountId: string): NamedRow[] =>
  accounts
    .filter(({ account_id }) => account_id !== accountId)
    .map(({ link_id, ...link }) => ({ ...link, id: link_id }));

interface LinkProps {
  action: ScreenAction;
  link: LinkShown;
  onClose: () => void;
}

export function EditLink({ action, link, onClose }: LinkProps) {
  const [jobTitle, setJobTitle] = useState(link.jobTitle ?? "");
  const { update } = useLinks(action, onClose);
  const added = useAdded(LINKS, link.extended);
  const input = { account_id: link.accountId, job_title: jobTitle || null, extended: added.extended() };
  const specialized = useRowSpecializations({
    target: LINKS,
    schemas: added.schemas,
    record: { ...input, contact_id: link.contactId },
    saved: link.specializations,
  });
  return (
    <Dialog title={t.contacts.someoneAt(link.contactName, link.accountName)} onClose={onClose}>
      <form
        noValidate
        className="stack tight"
        onSubmit={(event) => {
          event.preventDefault();
          if (update.isPending) return;
          update.mutate({ contactId: link.contactId, ...input, specializations: specialized.given });
        }}
      >
        <OfRecord kind={CONTACTS}>
          <TextInput
            label={jobTitleLabel()}
            optional
            value={jobTitle}
            onChange={setJobTitle}
            error={problemOf(update.error, "job_title")}
          />
          {added.inputs(update.error, input)}
        </OfRecord>
        <RowSpecializationParts of={specialized} refused={update.error} />
        {!isAboutAdded(update.error) && <ErrorNote error={update.error} />}
        <div className="row">
          <Button type="submit" primary busy={update.isPending}>
            {t.common.save}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </form>
    </Dialog>
  );
}

export function RemoveLink({ action, link, onClose }: LinkProps) {
  const { remove } = useLinks(action, onClose);
  // Already read by the page of the record.
  const schemas = useSchemas().data ?? [];
  const replacements = useReplacements({ target: LINKS, schemas, row: link, others: link.others });
  return (
    <Dialog title={t.contacts.removingLink} onClose={onClose}>
      <p>{t.contacts.removingLinkHelp(link.contactName, link.accountName)}</p>
      {replacements.inputs(remove.error)}
      {!replacements.tells(remove.error) && <ErrorNote error={remove.error} />}
      <div className="row">
        <Button primary busy={remove.isPending} onClick={() => remove.mutate({ ...link, query: replacements.query })}>
          {named(action.names)}
        </Button>
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

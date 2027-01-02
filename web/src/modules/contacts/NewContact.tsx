import { useRef, useState } from "react";
import { useSearchParams } from "react-router";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { ContactDetail } from "../../api/types/ContactDetail.ts";
import type { ContactInput } from "../../api/types/ContactInput.ts";
import type { ExtendedContact } from "../../api/types/ExtendedContact.ts";
import type { NewContact as Body } from "../../api/types/NewContact.ts";
import type { ReachInput } from "../../api/types/ReachInput.ts";
import type { ListValueDetail } from "../../api/types/ListValueDetail.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { useTenant } from "../../core/tenant.ts";
import {
  BackLink,
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  Select,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { ACCOUNTS } from "../accounts/kind.ts";
import { useAccount } from "../accounts/queries.ts";
import { ArchivedTwins, askedOf, CopiedNote, type Copied } from "../records/ArchivedTwins.tsx";
import { fieldsOf, readOf } from "../records/kind.ts";
import { type New, WithNew } from "../records/actions.tsx";
import { RecordLockNote } from "../records/lock.tsx";
import { useOwnerOptions } from "../records/owner.tsx";
import type { Choice } from "../records/Picker.tsx";
import { useRecordChange } from "../records/queries.ts";
import { Refusal, useFocusOnRefusal } from "../records/Refusal.tsx";
import {
  RowSpecializationParts,
  SpecializationParts,
  useNewSpecializations,
  useRowSpecializations,
  useSent,
} from "../records/specializations.tsx";
import { useIndustryNames } from "../accounts/industries.ts";
import { useAvailable } from "../presets/queries.ts";
import { presetsFor, useStart } from "../presets/useStart.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { activeOnly, valuesOf } from "../schemas/values.ts";
import { typeOptions, useTypes } from "../schemas/typeLists.ts";
import { AddingNote } from "../workflows/AddingNote.tsx";
import { useAdding } from "../workflows/adding.ts";
import {
  type Channel,
  CHANNELS,
  completedRows,
  EMAILS,
  filledRows,
  isTyped,
  newRow,
  PHONES,
  reachOf,
  type RowKind,
} from "./channels.ts";
import { ReachInputs } from "./ReachInputs.tsx";
import { CONTACTS, jobTitleLabel, LINKS, NAMES } from "./kind.ts";
import { AccountPicker } from "./LinkDialogs.tsx";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { tableName } from "../../i18n/names.ts";

/** From the menu, or from an account the contact works with. */
export function NewContact() {
  const accountId = useSearchParams()[0].get("compte");
  return accountId ? <OfAccount id={accountId} /> : <Page account={null} />;
}

function OfAccount({ id }: { id: string }) {
  const account = useAccount(id);
  const industryName = useIndustryNames().short;
  if (account.error) {
    return <LoadFailure error={account.error} retry={() => void account.refetch()} />;
  }
  if (!account.data) return <Loading />;
  const { name, industry } = account.data;
  return <Page account={{ id, name, note: industry && industryName(industry) }} />;
}

function Page({ account }: { account: Choice | null }) {
  usePageTitle(t.contacts.list.create);
  const { path } = useTenant();
  const schemas = useSchemas();
  const emails = useTypes(EMAILS.types);
  const phones = useTypes(PHONES.types);
  const presets = useAvailable();
  const read = [schemas, emails, phones];
  const error = read.map((query) => query.error).find(Boolean);
  const back = account ? path(`comptes/${account.id}`) : path("contacts");
  return (
    <div className="stack">
      <BackLink to={back}>{account?.name ?? tableName(CONTACTS.name)}</BackLink>
      <div className="page-title">
        <IconTile icon={CONTACTS.icon} color={CONTACTS.color} size="large" />
        <h1>{t.contacts.list.create}</h1>
      </div>
      {schemas.data && emails.data && phones.data && !presets.isPending ? (
        <WithNew kind={CONTACTS}>
          {(made) => (
            <Form
              schemas={schemas.data}
              types={{ emails: emails.data, phones: phones.data }}
              presets={presets.data ?? []}
              made={made}
              from={account}
              back={back}
            />
          )}
        </WithNew>
      ) : error ? (
        <LoadFailure
          error={error}
          retry={() => read.forEach((query) => query.error && void query.refetch())}
        />
      ) : (
        <Loading />
      )}
    </div>
  );
}

type Types = Record<Channel["name"], ListValueDetail[]>;

function Form({
  schemas,
  types,
  presets,
  made: { create: action, usual },
  from,
  back,
}: {
  schemas: ExtendedSchema[];
  types: Types;
  presets: AvailablePreset[];
  made: New;
  from: Choice | null;
  back: string;
}) {
  const { tenant, user, api, perform, can, path } = useTenant();
  const start = useStart({
    target: CONTACTS.name,
    schemas,
    presets: presetsFor(presets, CONTACTS.name),
    usual: { first_name: usual("first_name"), last_name: usual("last_name") },
  });
  const { draft, asked } = start;
  const [owner, setOwner] = useState(usual("assigned_user_id"));
  const owners = useOwnerOptions(CONTACTS, user.id);
  // Like the other fields, their rows start the same while someone types.
  const [rowKinds] = useState(() => {
    const kindOf = ({ name, table }: Channel): RowKind => ({
      type: typeOptions(types[name])[0]?.value ?? "",
      presets: presetsFor(presets, table),
      properties: activeOnly(fieldsOf(table, schemas)),
      schemas,
    });
    return { emails: kindOf(EMAILS), phones: kindOf(PHONES) };
  });
  const [reaches, setReaches] = useState(() => ({
    emails: [newRow(rowKinds.emails)],
    phones: [newRow(rowKinds.phones)],
  }));
  const [account, setAccount] = useState(from);
  const link = useStart({
    target: LINKS,
    schemas,
    presets: presetsFor(presets, LINKS),
    usual: { job_title: "" },
    label: `${t.presets.one} · ${tableName(LINKS)}`,
  });
  const input: ContactInput = {
    first_name: draft.first_name || null,
    last_name: draft.last_name,
    assigned_user_id: owner || null,
    extended: valuesOf(start.asked, start.extended, schemas),
    specializations: {},
  };
  const specialized = useNewSpecializations({ kind: CONTACTS, schemas, record: input });
  const linkInput = {
    job_title: link.draft.job_title || null,
    extended: valuesOf(link.asked, link.extended, schemas),
  };
  const ofLink = useRowSpecializations({
    target: LINKS,
    schemas,
    record: { ...linkInput, account_id: account?.id, record: input },
    isAsked: (_, field) => field.required,
    at: "account.",
  });
  const given = useSent();
  const sentRows = (channel: Channel) => {
    const of = rowKinds[channel.name];
    return Promise.all(
      filledRows(reaches[channel.name]).map(async (row): Promise<ReachInput> => {
        const reach = reachOf(row, of);
        const typed = { ...reach, record: input };
        return {
          ...reach,
          specializations: await given(channel.table, typed, row.specializations, schemas),
        };
      }),
    );
  };
  const form = useRef<HTMLFormElement>(null);
  const unsaved = useUnsavedChanges(
    start.typed ||
      specialized.typed ||
      link.typed ||
      CHANNELS.some(({ name }) => reaches[name].some((row) => isTyped(rowKinds[name], row))) ||
      account?.id !== from?.id,
    form,
  );
  const adding = useAdding(CONTACTS.one, action);
  const [copied, setCopied] = useState<Copied | null>(null);
  // Back where the contact was missing, or on to complete it.
  const leave = ({ id }: { id: string }, missing = from !== null) =>
    unsaved.leave(adding.back ?? (missing ? back : path(`contacts/${id}`)), { replace: true });
  const create = useRecordChange(
    CONTACTS,
    (asked: string) =>
      adding.create(async () => {
        const contact = await specialized.sent(input);
        const [emails, phones] = await Promise.all([sentRows(EMAILS), sentRows(PHONES)]);
        const body: Body = {
          contact,
          emails,
          phones,
          account: account && { account_id: account.id, ...(await ofLink.sent(linkInput)) },
        };
        return perform<ExtendedContact>(action, "POST", `/contacts${asked}`, body);
      }),
    (contact) => leave(contact),
    unsaved.release,
  );
  /** Its e-mails and its phones too: they are typed here. */
  async function copy(copied: Copied) {
    const { emails, phones } = await api<ContactDetail>("GET", `/contacts/${copied.twin.id}`);
    start.complete({ fields: copied.copy.values, extended: copied.copy.extended });
    specialized.complete(copied.copy);
    const offered = ({ name }: Channel) => typeOptions(types[name]).map(({ value }) => value);
    setReaches((now) => ({
      emails: completedRows(rowKinds.emails, now.emails, emails, offered(EMAILS)),
      phones: completedRows(rowKinds.phones, now.phones, phones, offered(PHONES)),
    }));
    const typed = CHANNELS.map(({ table }) => table as string);
    const parts = copied.copy.parts.filter(({ target }) => !typed.includes(target));
    setCopied({ ...copied, copy: { ...copied.copy, parts } });
  }
  useFocusOnRefusal(create.error, form);
  const locked = action.off !== null;
  return (
    <form
      ref={form}
      noValidate
      className="card form stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (create.isPending || locked) return;
        create.mutate(askedOf(copied));
      }}
    >
      {locked && <RecordLockNote what={t.contacts.toCreate} />}
      <AddingNote adding={adding} />
      <CopiedNote copied={copied} />
      {start.choice}
      {NAMES.map((key) => (
        <TextInput
          key={key}
          label={CONTACTS.labels[key]}
          optional={!CONTACTS.required.includes(key)}
          required={CONTACTS.required.includes(key)}
          value={draft[key]}
          onChange={(value) => start.set({ [key]: value })}
          error={problemOf(create.error, key)}
        />
      ))}
      <Select
        label={CONTACTS.labels.assigned_user_id}
        help={t.records.youByDefault}
        value={owner}
        onChange={setOwner}
        options={owners}
        error={problemOf(create.error, "assigned_user_id")}
      />
      {CHANNELS.map((channel) => (
        <ReachInputs
          key={channel.name}
          channel={channel}
          types={types[channel.name]}
          rows={reaches[channel.name]}
          onChange={(rows) => setReaches({ ...reaches, [channel.name]: rows })}
          error={create.error}
          of={rowKinds[channel.name]}
          contact={input}
        />
      ))}
      {can(readOf(ACCOUNTS)) && (
        <AccountPicker
          label={t.contacts.account}
          optional
          value={account}
          onChange={setAccount}
          error={problemOf(create.error, "account.account_id")}
        />
      )}
      {account && (
        <>
          {link.choice}
          <TextInput
            label={jobTitleLabel()}
            optional
            help={t.contacts.roleAt(account.name)}
            value={link.draft.job_title}
            onChange={(job_title) => link.set({ job_title })}
            error={problemOf(create.error, "account.job_title")}
          />
          <ExtendedInput
            fields={link.asked}
            drafts={link.extended}
            onChange={link.setExtended}
            schemas={schemas}
            error={create.error}
            path="account.extended"
          />
          <RowSpecializationParts of={ofLink} refused={create.error} />
        </>
      )}
      <ExtendedInput
        fields={asked}
        drafts={start.extended}
        onChange={start.setExtended}
        schemas={schemas}
        error={create.error}
        path="extended"
        help={t.contacts.askedForEach(tenant.name)}
      />
      <SpecializationParts of={specialized} refused={create.error} />
      <Refusal
        kind={CONTACTS}
        error={create.error}
        fields={asked}
        specializations={specialized.all}
        parts={{
          emails: { target: EMAILS.table, fields: rowKinds.emails.properties },
          phones: { target: PHONES.table, fields: rowKinds.phones.properties },
          account: { target: LINKS, fields: link.asked },
        }}
      />
      <div className="row">
        <Button type="submit" primary locked={locked} busy={create.isPending}>
          {t.contacts.create}
        </Button>
        <LinkButton to={adding.back ?? back}>{t.common.cancel}</LinkButton>
      </div>
      <ArchivedTwins
        kind={CONTACTS}
        error={create.error}
        onCreate={() => create.mutate("")}
        onCopy={copy}
        restored={adding.create}
        // Not linked to the account that it was missing from: its own page tells to which ones.
        onRestored={(contact) => {
          unsaved.release();
          leave(contact, false);
        }}
        onClose={create.reset}
      />
      {unsaved.dialog}
    </form>
  );
}

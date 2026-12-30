import { useState } from "react";
import { useSearchParams } from "react-router";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { ExtendedContact } from "../../api/types/ExtendedContact.ts";
import type { NewContact as Body } from "../../api/types/NewContact.ts";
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
import { fieldsOf, readOf } from "../records/kind.ts";
import { RecordLockNote, useRecordLock } from "../records/lock.tsx";
import { useOwnerOptions } from "../records/owner.tsx";
import type { Choice } from "../records/Picker.tsx";
import { useRecordChange } from "../records/queries.ts";
import { Refusal, useFocusOnRefusal } from "../records/Refusal.tsx";
import { useIndustryNames } from "../accounts/industries.ts";
import { useAvailable } from "../presets/queries.ts";
import { startWith } from "../presets/start.ts";
import { defaultOf, presetsFor, useStart } from "../presets/useStart.tsx";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { activeOnly, valuesOf } from "../schemas/values.ts";
import { typeOptions, useTypes } from "../schemas/typeLists.ts";
import {
  type Channel,
  CHANNELS,
  EMAILS,
  emptyRow,
  filledRows,
  PHONES,
  reachesOf,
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
        <Form
          schemas={schemas.data}
          types={{ emails: emails.data, phones: phones.data }}
          presets={presets.data ?? []}
          from={account}
          back={back}
        />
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
  from,
  back,
}: {
  schemas: ExtendedSchema[];
  types: Types;
  presets: AvailablePreset[];
  from: Choice | null;
  back: string;
}) {
  const { tenant, user, api, can, path } = useTenant();
  const start = useStart({
    target: CONTACTS.name,
    schemas,
    presets: presetsFor(presets, CONTACTS.name),
    usual: { first_name: "", last_name: "" },
  });
  const { draft, asked } = start;
  const [owner, setOwner] = useState(user.id);
  const owners = useOwnerOptions(CONTACTS, user.id);
  // Each row starts with the preset by default. The others are for its own form.
  const [rowStart] = useState(() => {
    const startOf = ({ name, table }: Channel) => {
      const usual = {
        fields: { kind: typeOptions(types[name])[0]?.value ?? "", value: "" },
        extended: {},
      };
      const preset = defaultOf(presetsFor(presets, table));
      const { fields, extended } = startWith(usual, preset, fieldsOf(table, schemas), schemas);
      return { ...fields, extended };
    };
    return { emails: startOf(EMAILS), phones: startOf(PHONES) };
  });
  const [reaches, setReaches] = useState(() => ({
    emails: [emptyRow(rowStart.emails)],
    phones: [emptyRow(rowStart.phones)],
  }));
  // The others are filled afterwards, on its page.
  const askedIn = ({ name, table }: Channel) =>
    activeOnly(fieldsOf(table, schemas)).filter(
      ({ key, required }) => required || key in rowStart[name].extended,
    );
  const [account, setAccount] = useState(from);
  const link = useStart({
    target: LINKS,
    schemas,
    presets: presetsFor(presets, LINKS),
    usual: { job_title: "" },
    label: `${t.presets.one} · ${tableName(LINKS)}`,
  });
  const unsaved = useUnsavedChanges(
    start.typed ||
      link.typed ||
      CHANNELS.some(({ name }) =>
        filledRows(reaches[name]).some(({ value }) => value !== rowStart[name].value),
      ) ||
      account?.id !== from?.id,
  );
  const create = useRecordChange(
    CONTACTS,
    (body: Body) => api<ExtendedContact>("POST", "/contacts", body),
    // Back where the contact was missing, or on to complete it.
    (contact) => unsaved.leave(from ? back : path(`contacts/${contact.id}`), { replace: true }),
    unsaved.release,
  );
  const form = useFocusOnRefusal(create.error);
  const locked = useRecordLock(CONTACTS);
  return (
    <form
      ref={form}
      noValidate
      className="card form stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (create.isPending || locked) return;
        create.mutate({
          contact: {
            first_name: draft.first_name || null,
            last_name: draft.last_name,
            assigned_user_id: owner || null,
            extended: valuesOf(asked, start.extended, schemas),
          },
          emails: reachesOf(reaches.emails, askedIn(EMAILS), schemas),
          phones: reachesOf(reaches.phones, askedIn(PHONES), schemas),
          account: account && {
            account_id: account.id,
            job_title: link.draft.job_title || null,
            extended: valuesOf(link.asked, link.extended, schemas),
          },
        });
      }}
    >
      {locked && <RecordLockNote what={t.contacts.toCreate} />}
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
          create={() => emptyRow(rowStart[channel.name])}
          fields={askedIn(channel)}
          schemas={schemas}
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
      <Refusal
        kind={CONTACTS}
        error={create.error}
        fields={asked}
        parts={{
          emails: { target: EMAILS.table, fields: askedIn(EMAILS) },
          phones: { target: PHONES.table, fields: askedIn(PHONES) },
          account: { target: LINKS, fields: link.asked },
        }}
      />
      <div className="row">
        <Button type="submit" primary locked={locked} busy={create.isPending}>
          {t.contacts.create}
        </Button>
        <LinkButton to={back}>{t.common.cancel}</LinkButton>
      </div>
      {unsaved.dialog}
    </form>
  );
}

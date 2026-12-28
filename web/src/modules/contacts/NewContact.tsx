import { useState } from "react";
import { useNavigate, useSearchParams } from "react-router";
import type { ExtendedContact } from "../../api/types/ExtendedContact.ts";
import type { NewContact as Body } from "../../api/types/NewContact.ts";
import type { RecordType } from "../../api/types/RecordType.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import { useTenant } from "../../core/tenant.ts";
import {
  BackLink,
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
  TextInput,
  usePageTitle,
  useUnsavedChanges,
} from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { ACCOUNTS } from "../accounts/kind.ts";
import { useAccount } from "../accounts/queries.ts";
import { keysOf, propertiesOf, readOf, writeOf } from "../records/kind.ts";
import type { Choice } from "../records/Picker.tsx";
import { useRecordChange } from "../records/queries.ts";
import { Refusal, useFocusOnRefusal } from "../records/Refusal.tsx";
import { useIndustryNames } from "../accounts/industries.ts";
import { ExtendedInput } from "../schemas/ExtendedInput.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { activeOnly, type DraftObject, valuesOf } from "../schemas/values.ts";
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
import { type ContactField, CONTACTS, jobTitleLabel } from "./kind.ts";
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
  const industry = useIndustryNames().short;
  if (account.error) {
    return <LoadFailure error={account.error} retry={() => void account.refetch()} />;
  }
  if (!account.data) return <Loading />;
  const { name, industry_id } = account.data;
  return <Page account={{ id, name, note: industry_id && industry(industry_id) }} />;
}

function Page({ account }: { account: Choice | null }) {
  usePageTitle(t.contacts.list.create);
  const { path } = useTenant();
  const schemas = useSchemas();
  const emails = useTypes(EMAILS.types);
  const phones = useTypes(PHONES.types);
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
      {schemas.data && emails.data && phones.data ? (
        <Form
          schemas={schemas.data}
          types={{ emails: emails.data, phones: phones.data }}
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

const EMPTY = { first_name: "", last_name: "" };

type Types = Record<Channel["name"], RecordType[]>;

function Form({
  schemas,
  types,
  from,
  back,
}: {
  schemas: SchemaDetail[];
  types: Types;
  from: Choice | null;
  back: string;
}) {
  const { tenant, api, can, path } = useTenant();
  const navigate = useNavigate();
  const [draft, setDraft] = useState<Record<ContactField, string>>(EMPTY);
  const [reaches, setReaches] = useState(() => ({
    emails: [emptyRow(typeOptions(types.emails)[0]?.value ?? "")],
    phones: [emptyRow(typeOptions(types.phones)[0]?.value ?? "")],
  }));
  const [account, setAccount] = useState(from);
  const [jobTitle, setJobTitle] = useState("");
  const [extended, setExtended] = useState<DraftObject>({});
  const required = activeOnly(propertiesOf(CONTACTS, schemas)).filter((field) => field.required);
  const unsaved = useUnsavedChanges(
    Object.values(draft).some(Boolean) ||
      Object.values(reaches).some((rows) => filledRows(rows).length > 0) ||
      account?.id !== from?.id ||
      jobTitle !== "" ||
      Object.keys(extended).length > 0,
  );
  const create = useRecordChange(
    CONTACTS,
    (body: Body) => api<ExtendedContact>("POST", "/contacts", body),
    (contact) => {
      unsaved.release();
      // Back where the contact was missing, or on to complete it.
      void navigate(from ? back : path(`contacts/${contact.id}`), { replace: true });
    },
  );
  const form = useFocusOnRefusal(create.error);
  const locked = !can(writeOf(CONTACTS));
  return (
    <form
      ref={form}
      className="card form stack"
      onSubmit={(event) => {
        event.preventDefault();
        if (create.isPending || locked) return;
        create.mutate({
          contact: {
            first_name: draft.first_name || null,
            last_name: draft.last_name,
            extended: valuesOf(required, extended, schemas),
          },
          emails: reachesOf(reaches.emails),
          phones: reachesOf(reaches.phones),
          account: account && { account_id: account.id, job_title: jobTitle || null },
        });
      }}
    >
      {locked && (
        <LockNote title={t.common.readOnly}>
          {t.common.askAccess(t.contacts.toCreate, tenant.name)}
        </LockNote>
      )}
      {keysOf(CONTACTS).map((key) => (
        <TextInput
          key={key}
          label={CONTACTS.labels[key]}
          optional={!CONTACTS.required.includes(key)}
          required={CONTACTS.required.includes(key)}
          value={draft[key]}
          onChange={(value) => setDraft({ ...draft, [key]: value })}
          error={problemOf(create.error, key)}
        />
      ))}
      {CHANNELS.map((channel) => (
        <ReachInputs
          key={channel.name}
          channel={channel}
          types={types[channel.name]}
          rows={reaches[channel.name]}
          onChange={(rows) => setReaches({ ...reaches, [channel.name]: rows })}
          error={create.error}
        />
      ))}
      {can(readOf(ACCOUNTS)) && (
        <AccountPicker
          label={t.contacts.account}
          optional
          value={account}
          onChange={setAccount}
          error={problemOf(create.error, "account_id")}
        />
      )}
      {account && (
        <TextInput
          label={jobTitleLabel()}
          optional
          help={t.contacts.roleAt(account.name)}
          value={jobTitle}
          onChange={setJobTitle}
          error={problemOf(create.error, "job_title")}
        />
      )}
      <ExtendedInput
        fields={required}
        drafts={extended}
        onChange={setExtended}
        schemas={schemas}
        error={create.error}
        path="extended"
        help={t.contacts.askedForEach(tenant.name)}
      />
      <Refusal kind={CONTACTS} error={create.error} fields={required} />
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

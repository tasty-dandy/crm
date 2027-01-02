import { useQueries } from "@tanstack/react-query";
import type { ContactDetail } from "../../api/types/ContactDetail.ts";
import type { Event } from "../../api/types/Event.ts";
import type { ToldProps } from "../../core/module.ts";
import { useBlockTitle } from "../../core/block.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { tableName } from "../../i18n/names.ts";
import { ACCOUNTS } from "../accounts/kind.ts";
import { useTablesOf } from "../linked/tables.ts";
import { rowOf } from "../records/changes.ts";
import { History } from "../records/History.tsx";
import { propertiesOf, readOf } from "../records/kind.ts";
import { OwnerCard, useMemberNames } from "../records/owner.tsx";
import { recordQuery, useHistory } from "../records/queries.ts";
import { RecordProperties } from "../records/RecordPage.tsx";
import { drawn, type OwnProps, suppliedBy } from "../records/supplied.tsx";
import { RecordRelations } from "../relations/RecordRelations.tsx";
import { useSchemas } from "../schemas/queries.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { RecordWorkflows } from "../workflows/RecordWorkflows.tsx";
import { Accounts } from "./Accounts.tsx";
import { describe, ownWords } from "./changes.ts";
import { CONTACTS, LINKS } from "./kind.ts";
import { Reaches, useNames } from "./Reach.tsx";

type Props = OwnProps<ContactDetail>;

const HowToReach = ({ record, schemas, frozen }: Props) => (
  <Reaches contact={record} frozen={frozen} schemas={schemas} />
);

function ItsAccounts({ record, schemas, frozen }: Props) {
  const { can } = useTenant();
  const title = useBlockTitle(tableName(ACCOUNTS.name));
  if (can(readOf(ACCOUNTS))) {
    return <Accounts contact={record} frozen={frozen} schemas={schemas} />;
  }
  // Only for who composes the page: the server does not put it on the page itself.
  return (
    <section className="card stack">
      <h2>{title}</h2>
      <p className="muted">{t.arrange.hiddenObject}</p>
    </section>
  );
}

const Properties = ({ record, schemas, frozen }: Props) => (
  <RecordProperties kind={CONTACTS} record={record} schemas={schemas} frozen={frozen} />
);

const Owner = ({ record }: Props) => (
  <OwnerCard label={CONTACTS.labels.assigned_user_id} id={record.assigned_user_id} />
);

/** How a line of the history of one of them is told. */
function useTelling(schemas: ExtendedSchema[], account: (id: string) => string) {
  const member = useMemberNames();
  const own = ownWords({ member });
  const linked = useTablesOf(CONTACTS);
  const words = { schemas, fields: propertiesOf(CONTACTS, schemas), linked, own, member };
  const typeNames = useNames();
  return (event: Event) => describe(event, words, { account, ...typeNames });
}

function Changes({ record, at, schemas }: Props) {
  // Whatever it shows, what it has of this contact is here too.
  const events = useHistory(CONTACTS, record.id, true).data?.pages.flat() ?? [];
  const own = events.filter(({ of }) => !of);
  const describe = useTelling(schemas, useAccountNames(own, record.accounts));
  return <History kind={CONTACTS} id={record.id} at={at} describe={describe} />;
}

const NONE: ExtendedSchema[] = [];

/** The same in the history of another record. */
export function Told({ event, children }: ToldProps) {
  const account = useAccountNames([event], []);
  return children(useTelling(useSchemas().data ?? NONE, account)(event));
}

/** Names of the accounts that these events of a contact are about: some are already known. */
function useAccountNames(events: Event[], known: ContactDetail["accounts"]): (id: string) => string {
  const { tenant, api } = useTenant();
  const names = new Map(known.map(({ account_id, name }) => [account_id, name]));
  const past = events.flatMap((event) => {
    const { before, after } = rowOf<{ account_id: string }>(event, LINKS);
    const id = (after ?? before)?.account_id;
    return id && !names.has(id) ? [id] : [];
  });
  const missing = [...new Set(past)];
  const found = useQueries({
    queries: missing.map((id) => recordQuery<{ name: string }>(ACCOUNTS, id, null, { tenant, api })),
  });
  missing.forEach((id, index) => {
    const name = found[index]?.data?.name;
    if (name) names.set(id, name);
  });
  return (id) => names.get(id) ?? "…";
}

const Relations = (props: Props) => <RecordRelations kind={CONTACTS} {...props} />;

const Workflows = (props: Props) => <RecordWorkflows kind={CONTACTS} {...props} />;

const OWN = {
  "contacts.reaches": HowToReach,
  "contacts.accounts": ItsAccounts,
  "contacts.properties": Properties,
  "contacts.owner": Owner,
  "contacts.history": Changes,
  "relations.contact": Relations,
  "workflows.contact": Workflows,
};

/** On the page of a contact, which has already read it. */
export const ownWidgets = (props: Props) => drawn(OWN, props);

export const supplied = suppliedBy(CONTACTS, OWN);

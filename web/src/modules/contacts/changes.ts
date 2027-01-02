import type { Event } from "../../api/types/Event.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { Reach } from "../../api/types/Reach.ts";
import { aboutOne, addedChanges, arrow, describeCommon, type Line, otherChanges, rowOf } from "../records/changes.ts";
import type { Words } from "../records/kind.ts";
import { CHANNELS } from "./channels.ts";
import { type ContactField, CONTACTS, jobTitleLabel, LINKS } from "./kind.ts";
import { t } from "../../i18n/index.ts";

interface Link {
  account_id: string;
  job_title: string | null;
}

/** Names of what is only known by its id or its key. */
export interface Names {
  account: (id: string) => string;
  emails: (kind: string) => string;
  phones: (kind: string) => string;
}

/** The values that are not shown as they are. */
export const ownWords =
  ({ member }: { member: (id: string) => string }) =>
  (key: ContactField, value: JsonValue) =>
    key === "assigned_user_id" ? member(String(value)) : undefined;

/** An event of the history of a contact, in plain words. */
export function describe(
  event: Event,
  words: Words<ContactField>,
  names: Names,
): Line {
  const channel = CHANNELS.find(({ event: name }) => event.kind.startsWith(`${name}_`));
  if (channel) {
    const { icon, color, texts, name } = channel;
    const { event: own, others } = aboutOne(event, channel.table, words);
    const { before, after } = rowOf<Reach>(own, channel.table);
    const what = event.kind.slice(channel.event.length + 1) as "added" | "updated" | "removed";
    const told = [before, after].flatMap((row) =>
      row ? [[row.value, names[name](row.kind)].filter(Boolean).join(", ")] : [],
    );
    // The same twice when only its properties changed.
    const details = told.length > 0 ? [[...new Set(told)].join(" → ")] : [];
    details.push(...addedChanges(own, channel.table, words));
    details.push(...otherChanges(others, channel.table, words, ({ value }) => String(value)));
    return { icon, color, verb: texts[what], details };
  }
  const { event: own, others } = aboutOne(event, LINKS, words);
  const { before, after } = rowOf<Link>(own, LINKS);
  const row = after ?? before;
  const line = (verb: string, details: string[]): Line => ({
    icon: "building",
    color: "blue",
    verb,
    // Nothing is sent to those who may not see accounts.
    details: row ? details : [],
  });
  const account = row ? names.account(row.account_id) : "";
  const linked = [row?.job_title ? `${account}, ${row.job_title}` : account];
  const moved = otherChanges(others, LINKS, words, ({ account_id }) => names.account(String(account_id)));
  switch (event.kind) {
    case "contact.anonymised":
      return { icon: "lock", color: "orange", verb: t.contacts.anonymising.told, details: [] };
    case "contact.kept":
      return { icon: "check", color: "green", verb: t.contacts.retention.kept, details: [] };
    case "contact.account_added":
      return line(t.contacts.accountAdded, [...linked, ...moved]);
    case "contact.account_removed":
      return line(t.contacts.accountRemoved, [...linked, ...moved]);
    case "contact.account_updated": {
      const added = [...addedChanges(own, LINKS, words), ...moved];
      const [old, current] = [before?.job_title ?? null, after?.job_title ?? null];
      const change = `${jobTitleLabel()}${t.common.colon}${arrow(old, current)}`;
      if (added.length === 0) return line(t.contacts.jobTitleChanged, [`${account}, ${change}`]);
      return line(t.contacts.linkChanged, [account, ...(old === current ? [] : [change]), ...added]);
    }
  }
  return describeCommon(CONTACTS, event, words);
}

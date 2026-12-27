import type { Event } from "../../api/types/Event.ts";
import { arrow, describeCommon, type Line, rowOf } from "../records/changes.ts";
import type { Words } from "../records/kind.ts";
import { type ContactField, CONTACTS, jobTitleLabel } from "./kind.ts";
import { t } from "../../i18n/index.ts";

interface Link {
  account_id: string;
  job_title: string | null;
}

/** An event of the history of a contact, in plain words. */
export function describe(
  event: Event,
  words: Words<ContactField>,
  accountName: (id: string) => string,
): Line {
  const { before, after } = rowOf<Link>(event, "contacts.links");
  const row = after ?? before;
  const line = (verb: string, details: string[]): Line => ({
    icon: "building",
    color: "blue",
    verb,
    // Nothing is sent to those who may not see accounts.
    details: row ? details : [],
  });
  const account = row ? accountName(row.account_id) : "";
  const linked = [row?.job_title ? `${account}, ${row.job_title}` : account];
  switch (event.kind) {
    case "contact.account_added":
      return line(t.contacts.accountAdded, linked);
    case "contact.account_removed":
      return line(t.contacts.accountRemoved, linked);
    case "contact.account_updated": {
      const change = arrow(before?.job_title ?? null, after?.job_title ?? null);
      return line(t.contacts.jobTitleChanged, [
        `${account}, ${jobTitleLabel()}${t.common.colon}${change}`,
      ]);
    }
  }
  return describeCommon(CONTACTS, event, words);
}

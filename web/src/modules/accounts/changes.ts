import type { Address } from "../../api/types/Address.ts";
import type { Event } from "../../api/types/Event.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { Status } from "../../api/types/Status.ts";
import { addedChanges, changedFields, describeCommon, type Line, rowOf } from "../records/changes.ts";
import type { Words } from "../records/kind.ts";
import { type AccountField, ACCOUNTS, ADDRESSES } from "./kind.ts";
import { t } from "../../i18n/index.ts";

/** Names of what is only known by its id. */
export interface Names {
  member: (id: string) => string;
  addressType: (key: string) => string;
  industry: (id: string) => string;
  country: (iso2: string) => string;
}

/** The values that are not shown as they are. */
export function ownWords({ member, industry, country }: Omit<Names, "addressType">) {
  return (key: AccountField, value: JsonValue) => {
    if (key === "status") return t.accounts.statuses[value as Status];
    if (key === "assigned_user_id") return member(String(value));
    if (key === "industry") return industry(String(value));
    if (key === "country") return country(String(value));
    return undefined;
  };
}

/** An event of the history of an account, in plain words. */
export function describe(event: Event, words: Words<AccountField>, names: Names): Line {
  const address = (verb: string): Line => {
    const { before, after } = rowOf<Address>(event, ADDRESSES);
    const row = after ?? before;
    const details = row ? [`${names.addressType(row.kind)}, ${row.city}`] : [];
    details.push(...addedChanges(event, ADDRESSES, words));
    return { icon: "pin", color: "pink", verb, details };
  };
  switch (event.kind) {
    case "account.address_added":
      return address(t.accounts.addressAdded);
    case "account.address_updated":
      return address(t.accounts.addressUpdated);
    case "account.address_removed":
      return address(t.accounts.addressRemoved);
    case "account.updated": {
      const [only, ...others] = changedFields(ACCOUNTS, event, words);
      if (only?.key === "status" && others.length === 0) {
        return {
          icon: "check",
          color: "green",
          verb: t.accounts.statusChanged,
          details: [only.text],
        };
      }
    }
  }
  return describeCommon(ACCOUNTS, event, words);
}

import type { Event } from "../../api/types/Event.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { Status } from "../../api/types/Status.ts";
import { aboutOne, addedChanges, changedFields, arrow, describeCommon, type Line, otherChanges } from "../records/changes.ts";
import type { Words } from "../records/kind.ts";
import type { Values } from "../schemas/values.ts";
import { type AccountField, ACCOUNTS, ADDRESSES } from "./kind.ts";
import { t } from "../../i18n/index.ts";
import { columnNames } from "../../i18n/names.ts";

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

/** Whether an address becomes the main one, or no longer is. Told too if it comes or goes as such. */
function primaryChange({ before, after }: { before?: Values; after?: Values }): string[] {
  // Those from before this field do not have it.
  const [was, is] = [Boolean(before?.is_primary), Boolean(after?.is_primary)];
  if (before && after ? was === is : !was && !is) return [];
  const { yes, no } = t.common;
  const text = before && after ? arrow(was ? yes : no, is ? yes : no) : yes;
  return [columnNames(ADDRESSES, ["is_primary"]).is_primary + t.common.colon + text];
}

/** Whether a service now knows an address: one that is new or withdrawn says nothing of it. */
const verifiedChange = ({ before, after }: { before?: Values; after?: Values }): string[] =>
  before && !before.is_verified && after?.is_verified ? [t.accounts.checking.verified] : [];

/** Whether an address is somewhere else on the map. */
function placeChange({ before, after }: { before?: Values; after?: Values }): string[] {
  const at = (values?: Values) => `${values?.latitude ?? ""},${values?.longitude ?? ""}`;
  if (!before || !after || at(before) === at(after)) return [];
  const { given, removed } = t.territories.position;
  return [after.latitude == null ? removed : given];
}

/** An event of the history of an account, in plain words. */
export function describe(event: Event, words: Words<AccountField>, names: Names): Line {
  const address = (verb: string): Line => {
    const { about, others, event: own } = aboutOne(event, ADDRESSES, words, ["is_primary"]);
    const told = ({ kind, city }: Values) => `${names.addressType(String(kind))}, ${String(city)}`;
    const details = about ? [told((about.after ?? about.before)!), ...primaryChange(about), ...verifiedChange(about), ...placeChange(about)] : [];
    details.push(...addedChanges(own, ADDRESSES, words));
    // The main address so far, when another one takes its place.
    const replaced = others.find(({ before, after }) => before?.is_primary && after && !after.is_primary);
    if (replaced) details.push(t.accounts.notPrimary(told(replaced.after!)));
    details.push(...otherChanges(others, ADDRESSES, words, told));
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

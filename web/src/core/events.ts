/** Events in plain words. */
import type { Field } from "../api/types/Field.ts";
import type { FieldChange } from "../api/types/FieldChange.ts";
import type { JournalEvent } from "../api/types/JournalEvent.ts";
import type { JsonValue } from "../api/types/serde_json/JsonValue.ts";
import type { Names } from "../api/types/Names.ts";
import type { Title } from "../api/types/Title.ts";
import type { ExtendedSchema } from "../modules/schemas/schema.ts";
import { t } from "../i18n/index.ts";
import { named, ownName, titleText } from "../i18n/names.ts";
import { countryName, cultureName, currencyName, number, type PermissionTexts } from "../i18n/words.ts";
import { calendarDate, moment } from "../ui/format.ts";
import type { SettingChange } from "../api/types/SettingChange.ts";
import { COMPANY_CONNECTIONS_PAGE } from "./apiAccess.ts";
import type { Changed, ObjectLook, ScreenModule } from "./module.ts";

/** What is about the company itself. */
const OWN: Record<string, ObjectLook> = {
  user: { icon: "person", color: "teal", path: () => "reglages/membres" },
  access: { icon: "key", color: "orange", path: () => "reglages/membres" },
  invitation: { icon: "mail", color: "pink", path: () => "reglages/membres" },
  profile: { icon: "person", color: "purple", path: (id) => `reglages/profils/${id}` },
  team: { icon: "person", color: "pink", path: (id) => `reglages/equipes/${id}` },
  role: { icon: "lock", color: "purple", path: (id) => `reglages/roles/${id}` },
  email_text: { icon: "mail", color: "purple", path: () => "reglages/emails" },
  email_look: { icon: "mail", color: "purple", path: () => "reglages/emails/apparence" },
  oidc_provider: { icon: "key", color: "blue", path: () => "reglages/connexion" },
  settings: { icon: "gear", color: "teal", path: () => "reglages" },
  tenant: { icon: "gear", color: "teal", path: () => "reglages" },
  token: { icon: "key", color: "orange" },
  access_profile: { icon: "key", color: "purple" },
  connection: {
    icon: "key",
    color: "purple",
    path: (id) => `${COMPANY_CONNECTIONS_PAGE}/${id}`,
  },
};
/** Of an object that no block shows. */
const UNKNOWN: ObjectLook = { icon: "box", color: "ink" };

export function lookOf(object: string, modules: ScreenModule[]): ObjectLook {
  const found = modules.find(({ objects }) => objects?.[object]);
  const look = found?.objects?.[object] ?? OWN[object] ?? UNKNOWN;
  return object === "role" ? { ...look, value: permissionText(modules) } : look;
}

/** Name of a setting that changes. */
export const titleIn = (look: ObjectLook, title: Title) =>
  (typeof title === "string" && look.title?.(title)) || titleText(title);

/** Where a setting that changed can be opened. Nothing for one that is gone. */
export function placeOfSetting(
  look: ObjectLook,
  { action, place, owner }: Pick<SettingChange, "action" | "place" | "owner">,
): string | undefined {
  if (action === "removed") return undefined;
  if (look.at) return look.at(place ?? {}, owner);
  // What only belongs to something else is on its page.
  const id = (owner as { id?: string } | null)?.id ?? place?.["id"];
  return id && look.path?.(id);
}

/** Names of permissions: those about the records of an object are also told by the menu. */
function permissionText(modules: ScreenModule[]) {
  const items = modules.flatMap(({ menu }) => menu());
  const nameOf = (permission: string) => {
    const known = t.permissions[permission as keyof PermissionTexts];
    if (known) return known;
    const [, record, action] = /^(.+)\.(read|write|archive|merge)$/.exec(permission) ?? [];
    const item = items.find((one) => one.permission === `${record}.read`);
    return item && action
      ? item.label + t.common.colon + t.roles[action as "read" | "write" | "archive" | "merge"]
      : permission;
  };
  return (field: string, value: JsonValue) => {
    if (field === "permissions" && typeof value === "string") return nameOf(value);
    if (field !== "scopes" || typeof value !== "object" || !value) return undefined;
    const scopes = Object.entries(value).map(([name, scope]) => {
      const which = t.roles.scopes[scope as keyof typeof t.roles.scopes];
      return nameOf(name) + t.common.colon + which;
    });
    return scopes.join(", ") || undefined;
  };
}

/** What is no longer installed only has its technical name. */
export const nameOr = (names: Names | null, technical: string) =>
  names ? ownName(names) : technical;

/** « Compte : modification ». */
export function eventName(
  event: Pick<
    JournalEvent,
    "event" | "event_names" | "event_labels" | "object_type" | "object_names"
  > &
    Partial<Pick<JournalEvent, "incoming">>,
): string {
  // The company made it: it is about nothing else than itself.
  if (event.event_labels) return named(event.event_labels);
  if (event.incoming) {
    const { method } = event.incoming;
    return method ? t.journal.received(method) : t.journal.receivedUnknown;
  }
  const object = nameOr(event.object_names, event.object_type);
  return `${object}${t.common.colon}${nameOr(event.event_names, event.event)}`;
}

/** A list of these is told as each one is. */
const ONE_OF: Record<string, string> = { cultures: "culture", currencies: "currency" };

const INSTANT = /^\d{4}-\d{2}-\d{2}T\d{2}:/;
const ID = /^[0-9a-f]{8}(-[0-9a-f]{4}){3}-[0-9a-f]{12}$/;

function text(
  field: string,
  value: JsonValue | undefined,
  look: ObjectLook,
  whole: Changed,
): string | null {
  if (value === null || value === undefined || value === "") return null;
  const own = look.value?.(field, value, whole);
  if (own) return own;
  if (typeof value === "boolean") return value ? t.common.yes : t.common.no;
  if (typeof value === "number") return number(value);
  if (typeof value === "string") {
    if (field === "culture") return cultureName(value);
    if (field === "country") return countryName(value);
    if (field === "currency") return currencyName(value);
    if (field === "away_until") return calendarDate(value);
    if (INSTANT.test(value)) return moment(value);
    // Means nothing to people.
    return ID.test(value) ? t.journal.hidden : value;
  }
  if (Array.isArray(value)) {
    const one = ONE_OF[field] ?? field;
    return value.map((item) => text(one, item, look, whole)).join(", ") || null;
  }
  // The other objects are names in several languages, alone or in what bears them.
  const labels = "labels" in value ? value["labels"] : value;
  return named(labels as Record<string, string>) || null;
}

export interface Told {
  label: string;
  before: string | null;
  after: string | null;
}

/**
 * A change of a field. `property` writes the values of custom ones, whose names
 * and types are only known by the schemas. `whole`: what this is a change of.
 */
export function told(
  change: FieldChange,
  look: ObjectLook,
  schemas: ExtendedSchema[],
  property: (field: Field, value: JsonValue) => string,
  whole: Changed = { title: null, fields: [change] },
): Told {
  if (change.extended) {
    const fields = schemas
      .filter((schema) => schema.target === change.extended)
      .flatMap((schema) => schema.fields);
    const field = fields.find(({ column_name }) => column_name === change.key);
    const write = (value: JsonValue) =>
      value === null ? null : field ? property(field, value) : t.journal.hidden;
    const name = field ? named(field.labels) : t.records.deletedProperty;
    return {
      label: change.part ? `${ownName(change.part)} · ${name}` : name,
      before: write(change.before),
      after: write(change.after),
    };
  }
  const name = nameOr(change.names, change.key);
  return {
    label: change.part ? `${ownName(change.part)} · ${name}` : name,
    before: change.before_title
      ? titleText(change.before_title)
      : text(change.key, change.before, look, whole),
    after: change.after_title
      ? titleText(change.after_title)
      : text(change.key, change.after, look, whole),
  };
}

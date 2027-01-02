import type { Field } from "../../api/types/Field.ts";
import type { LinkedTable } from "../../api/types/LinkedTable.ts";
import type { Specialization } from "../../api/types/Specialization.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import type { MenuItem } from "../../core/module.ts";
import type { IconName } from "../../ui/Icon.tsx";
import type { Color } from "../../ui/tiles.tsx";
import type { Values } from "../schemas/values.ts";
import { tableName } from "../../i18n/names.ts";

/**
 * A type of record: what the lists, forms and histories shared by all of them
 * need to know. `Key` are its own editable fields, which its properties extend.
 */
export interface RecordKind<Key extends string> {
  /**
   * Its name on the server: `/api/<name>`, its table, and its properties. Of an object that
   * the tenant made, only that of its events and of its permissions.
   */
  name: string;
  /** Name of one record in the events and in what is sent. */
  one: string;
  /** Address of its screens. */
  path: string;
  icon: IconName;
  color: Color;
  /** Own fields, in the order of the form. */
  fields: readonly Key[];
  /** Their names. As all texts here, in the language of the moment. */
  readonly labels: Record<Key, string>;
  /** The name that one has in this record, when it depends on what is there. */
  labelIn?: (key: string, record: Values) => string | undefined;
  required: Key[];
  /** Those whose value means nothing to people. */
  opaque?: Key[];
  /** Of an object that the tenant made. */
  made?: {
    /** After `/api/`, and name of a record in what is sent there. */
    api: string;
    body: string;
    /** Its table, and its properties. */
    table: string;
    /** Several of them. */
    title: string;
    /** Key of its module. */
    module: string;
  };
  readonly texts: {
    edit: string;
    /** « Pour modifier… », before saying whom to ask. */
    toEdit: string;
    archived: string;
    nowArchived: string;
    nowRestored: string;
    unknown: string;
    unknownHelp: string;
  };
}

/** What the server sends for every type of record. */
export interface AnyRecord {
  id: string;
  version: number;
  updated_at: string;
  archived_at: string | null;
  /** When its personal data was emptied, for good, for the types of record that say it so. */
  anonymised_at?: string | null;
  extended: Values;
  /** What only some records of its object have. Of this one, even those that it does not. */
  specializations?: Specialization[];
}

/** What is needed to put names on the data of a record. */
export interface Words<Key extends string> {
  schemas: ExtendedSchema[];
  /** Its properties, archived ones included. */
  fields: Field[];
  /** The tables that the tenant linked to it. */
  linked?: LinkedTable[];
  /** A value of one of its own fields, when it is not shown as it is. */
  own?: (key: Key, value: JsonValue) => string | undefined;
  /** Name of a member. */
  member?: (id: string) => string;
}

/** Name of a field in this record. */
export const labelOf = <Key extends string>(kind: RecordKind<Key>, key: Key, record: Values) =>
  kind.labelIn?.(key, record) ?? kind.labels[key];

export function keysOf<Key extends string>(kind: RecordKind<Key>): readonly Key[] {
  return kind.fields;
}

/** Every property of a table, archived ones included. */
export function fieldsOf(target: string, schemas: ExtendedSchema[]): Field[] {
  return schemas.find((schema) => schema.target === target && !schema.archived_at)?.fields ?? [];
}

/** The same for a type of record. */
export const propertiesOf = (kind: RecordKind<string>, schemas: ExtendedSchema[]) =>
  fieldsOf(targetOf(kind), schemas);

/** Address of its records on the server, after `/api`. */
export const apiOf = ({ name, made }: Pick<RecordKind<string>, "name" | "made">) => `/${made?.api ?? name}`;
/** Name of its properties in the schemas. */
export const targetOf = ({ name, made }: RecordKind<string>) => made?.table ?? name;
/** Several of them, at the top of their list. */
export const titleOf = ({ name, made }: RecordKind<string>) => made?.title ?? tableName(name);

export const readOf = (kind: RecordKind<string>) => `${kind.name}.read`;
export const writeOf = (kind: Pick<RecordKind<string>, "name">) => `${kind.name}.write`;

export function menuItemOf(kind: RecordKind<string>): MenuItem {
  const { one, path, icon, color } = kind;
  return { path, label: titleOf(kind), icon, color, permission: readOf(kind), name: one };
}

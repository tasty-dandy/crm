import type { Field } from "../../api/types/Field.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { MenuItem } from "../../core/module.ts";
import type { IconName } from "../../ui/Icon.tsx";
import type { Color } from "../../ui/tiles.tsx";
import type { Values } from "../schemas/values.ts";

/**
 * A type of record: what the lists, forms and histories shared by all of them
 * need to know. `Key` are its own editable fields, which its properties extend.
 */
export interface RecordKind<Key extends string> {
  /** Its name on the server: `/api/<name>`, its table, and its properties. */
  name: string;
  /** Name of one record in the events and in what is sent. */
  one: string;
  /** Table of the values of its properties. */
  values: string;
  /** Address of its screens. */
  path: string;
  icon: IconName;
  color: Color;
  /** Own fields, in the order of the form. */
  labels: Record<Key, string>;
  required: Key[];
  /** Those whose value means nothing to people. */
  opaque?: Key[];
  /** Fields that no longer exist, still found in the history. */
  past?: Record<string, string>;
  texts: {
    /** Title of the list, and of the link back to it. */
    all: string;
    edit: string;
    readOnly: string;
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
  extended: Values;
}

/** What is needed to put names on the data of a record. */
export interface Words<Key extends string> {
  schemas: SchemaDetail[];
  /** Its properties, archived ones included. */
  fields: Field[];
  /** A value of one of its own fields, when it is not shown as it is. */
  own?: (key: Key, value: JsonValue) => string | undefined;
}

export function keysOf<Key extends string>(kind: RecordKind<Key>): Key[] {
  return Object.keys(kind.labels) as Key[];
}

/** Every property of a type of record, archived ones included. */
export function propertiesOf(kind: RecordKind<string>, schemas: SchemaDetail[]): Field[] {
  return schemas.find((schema) => schema.target === kind.name && !schema.archived_at)?.fields ?? [];
}

export const readOf = (kind: RecordKind<string>) => `${kind.name}.read`;
export const writeOf = (kind: RecordKind<string>) => `${kind.name}.write`;
export const archiveOf = (kind: RecordKind<string>) => `${kind.name}.archive`;

export function menuItemOf(kind: RecordKind<string>): MenuItem {
  const { path, icon, color, texts } = kind;
  return { path, label: texts.all, icon, color, permission: readOf(kind) };
}

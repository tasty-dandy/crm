import type { Field } from "../../../api/types/Field.ts";
import type { Names } from "../../../api/types/Names.ts";
import type { NativeField } from "../../../api/types/NativeField.ts";
import type { PersonalFields } from "../../../api/types/PersonalFields.ts";
import type { SearchableFields } from "../../../api/types/SearchableFields.ts";
import type { ExtendedSchema } from "../schema.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import type { StructureLink } from "../../../api/types/StructureLink.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import type { ValueList } from "../../../api/types/ValueList.ts";
import type { DiagramLink, DiagramTable,
  DiagramTexts, Selection } from "../../../diagram/index.ts";
import { culture, languageOf, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { isOwnTarget } from "../keys.ts";
import { TEAM, USER } from "../people.ts";
import { activeFields } from "../values.ts";
import { isOwn, withOwnLists } from "./ownLists.ts";
import type { Place } from "./place.ts";

/** An object: its table, what is linked to it, and the fields added by the tenant. */
export interface Scope {
  structure: Structure;
  schemas: ExtendedSchema[];
  /** All those that the tenant made, whatever uses them. */
  ownLists: ValueList[];
  /** That of the object. */
  main: StructureTable;
  /** Those of the diagram, in its order. */
  tables: StructureTable[];
  /** Between these tables, and from one of them to itself. */
  links: StructureLink[];
  /** Objects only shown for a while, to point at one of them. */
  passing?: StructureTable[];
  /** What some of these links hold: drawn in the table that they start from. */
  relations: StructureTable[];
}

/** Here and not with the screens: the menu needs it, without their styles. */
export const objectsOf = ({ tables }: Structure) => tables.filter(({ kind }) => kind === "object");

/** `null` for an object that does not exist. Leaves out the lists that cannot be read. */
export function scopeOf(
  known: Structure,
  schemas: ExtendedSchema[],
  lists: ValueList[],
  object: string,
  can: (permission: string) => boolean,
): Scope | null {
  const ownLists = lists.filter(({ own }) => own);
  const structure = withOwnLists(known, schemas, ownLists);
  const all = structure.tables.filter(
    (table) => table.kind !== "list" || isOwn(table) || can(table.read),
  );
  const main = all.find((table) => table.kind === "object" && table.object === object);
  if (!main) return null;
  const linked = (from: StructureTable, kind: StructureTable["kind"]) =>
    all.filter(
      (table) =>
        table.kind === kind &&
        structure.links.some(
          (link) =>
            (link.from === from.key && link.to === table.key) ||
            (link.to === from.key && link.from === table.key),
        ),
    );
  /** What only some of its rows have. */
  const specializing = ({ key }: StructureTable) =>
    all.filter((table) =>
      structure.links.some(
        ({ kind, from, to }) => kind === "specialization" && from === table.key && to === key,
      ),
    );
  const parts = linked(main, "part").flatMap((part) => [part, ...specializing(part)]);
  // Those of a link are shown on both sides of it.
  const ends = structure.links.filter(({ from, to }) => [from, to].includes(main.key));
  const held = all.filter(({ kind, key }) => kind === "relation" && ends.some((link) => link.key === key));
  const tables = new Set([
    main,
    ...linked(main, "object"),
    ...[...parts, ...held.flatMap(specializing)].flatMap((part) => [
      part,
      ...linked(part, "list"),
      ...linked(part, "object"),
    ]),
    ...linked(main, "list"),
    // Those of its module that no field has yet, to be given to one.
    ...all.filter(({ key }) => ownLists.some((list) => list.key === key && isFree(list))),
  ]);
  const shown = (key: string) => [...tables, ...held].some((table) => table.key === key);
  const links = structure.links.filter(
    ({ from, to }) => shown(from) && shown(to) && [from, to].some((key) => isAbout(key)),
  );
  return {
    structure,
    schemas,
    ownLists,
    main,
    tables: [...tables],
    links,
    relations: all.filter(
      (table) => table.kind === "relation" && links.some(({ key }) => key === table.key),
    ),
  };

  function isFree({ key, module }: ValueList) {
    const home = isOwnTarget(main!.target ?? "") ? main!.block : null;
    return module === home && !schemas.some(({ fields }) => fields.some(({ list }) => list === key));
  }

  /** Not the links that another object has with itself. */
  function isAbout(key: string) {
    return key === main!.key || [...tables].some((one) => one.key === key && one.kind !== "object");
  }
}

export const tableOf = ({ tables, relations }: Scope, key: string) =>
  [...tables, ...relations].find((one) => one.key === key);

/** The link that a table of its own describes, e.g. between contacts and accounts. */
export const linkOf = ({ links }: Scope, { kind, key }: StructureTable) =>
  kind === "relation" ? links.find((link) => link.key === key) : undefined;

/** What the links that start from this table hold. */
const relationsOf = (scope: Scope, { key }: StructureTable) =>
  scope.relations.filter((relation) => linkOf(scope, relation)!.from === key);

/** What to show for one of its tables: a list that only other objects use is alone. */
export function scopeFor(scope: Scope, key: string): Scope {
  if (tableOf(scope, key)) return scope;
  const list = scope.structure.tables.find((table) => table.key === key && isOwn(table));
  return list ? { ...scope, tables: [list], links: [], relations: [] } : scope;
}

/** A field, and the table it belongs to, unless it is in a group that none has. */
export interface FieldUser {
  field: Field;
  table: StructureTable | undefined;
}

/** All those with a list, even archived or in a group. */
export const listUsers = (scope: Scope, list: string) =>
  fieldsWhere(scope, (field) => field.list === list);

/** The same with a norm. */
export const normUsers = (scope: Scope, norm: string) =>
  fieldsWhere(scope, (field) => field.norm === norm);

function fieldsWhere(scope: Scope, wanted: (field: Field) => boolean): FieldUser[] {
  const fields = scope.schemas.flatMap((schema) => schema.fields);
  return fields
    .filter(wanted)
    .map((field) => ({
      field,
      table: scope.structure.tables.find(
        (table) => schemaOf(scope, table)?.id === rootOf(scope, field).schema_id,
      ),
    }));
}

/** « Comptes, Origine du contact », or the group of fields when no table has it. */
export function userName(scope: Scope, { field, table }: FieldUser): string {
  const group = scope.schemas.find(({ id }) => id === field.schema_id)!;
  const name = `${table ? ownName(table.names) : group.name}, ${named(field.labels)}`;
  return isArchived(scope, field) ? t.objects.archivedUser(name) : name;
}

/** The object that a table is a part of, or is itself. */
export const ownerOf = ({ structure }: Scope, { object }: StructureTable) =>
  structure.tables.find((table) => table.kind === "object" && table.object === object);

/** The table whose rows have it, for what only some of them have. */
export function hostOf({ structure }: Scope, { key }: StructureTable): StructureTable | undefined {
  const link = structure.links.find(({ kind, from }) => kind === "specialization" && from === key);
  const host = structure.tables.find((table) => table.key === link?.to);
  return host?.kind === "object" ? undefined : host;
}

/** Whether it belongs to an object of another module than the one on the screen: it is only shown. */
export function isElsewhere(scope: Scope, table: StructureTable): boolean {
  const owner = ownerOf(scope, table);
  return table.kind !== "list" && owner !== undefined && owner.block !== scope.main.block;
}

/** The object where to see a list of the tenant: this one, unless only another uses it. */
export function objectOf(scope: Scope, list: string): string {
  if (tableOf(scope, list)) return scope.main.object;
  const { links, tables } = scope.structure;
  const link = links.find(({ to }) => to === list);
  const user = link
    ? tables.find(({ key }) => key === link.from)
    : listUsers(scope, list).find(({ table }) => table)?.table;
  return (user ?? scope.main).object;
}

/** The lists of the tenant that no field uses any more once this one is deleted. */
export function listsLeftBy(scope: Scope, deleted: Field): ValueList[] {
  let left = scope.schemas.flatMap(({ fields }) => fields);
  const drop = (field: Field) => {
    left = left.filter((one) => one.id !== field.id);
    const nested = field.nested_schema_id;
    // A group used elsewhere stays.
    if (!nested || left.some((one) => one.nested_schema_id === nested)) return;
    for (const inner of left.filter((one) => one.schema_id === nested)) drop(inner);
  };
  drop(deleted);
  return scope.ownLists.filter(
    ({ key }) => listUsers(scope, key).length > 0 && !left.some(({ list }) => list === key),
  );
}

export const schemaOf = (scope: Scope, { target }: StructureTable) =>
  scope.schemas.find((schema) => target !== null && schema.target === target);

/** Those of the CRM, with what its relations hold, e.g. what a contact does in an account. */
export function nativeFields(scope: Scope, table: StructureTable) {
  const own = linkOf(scope, table);
  return [
    ...table.fields.map((field) => ({
      field,
      /** Key of the table that has it. */
      home: table.key,
      link:
        own ?? scope.links.find((link) => link.from === table.key && link.field === field.key),
    })),
    ...relationsOf(scope, table).flatMap((relation) =>
      relation.fields.map((field) => ({
        field,
        home: relation.key,
        link: linkOf(scope, relation),
      })),
    ),
  ];
}

/** Those that the tenant added, in the same order. */
export const addedFields = (scope: Scope, table: StructureTable) =>
  [table, ...relationsOf(scope, table)].flatMap((one) => activeFields(schemaOf(scope, one)));

/** A list says that its values are chosen, whatever is in it. */
export function nativeType({ kind, target }: NativeField): string {
  return kind === "object" ? ownName(target!) : t.objects.kinds[kind];
}

/** A link says where it leads. */
export function addedType({ structure }: Scope, { type, target }: Pick<Field, "type" | "target">) {
  if (type === "object") return t.objects.kinds.group;
  if (type === "link") {
    if (target === USER) return t.schemas.people.member;
    if (target === TEAM) return t.schemas.people.team;
    const object = objectsOf(structure).find((table) => table.target === target);
    return object ? ownName(object.one) : t.schemas.types.link;
  }
  return t.objects.kinds[type === "list" ? "value" : type];
}

/** The added field that this link comes from, if it is one. */
export const linkedField = ({ schemas }: Scope, { key }: StructureLink) =>
  schemas.flatMap(({ fields }) => fields).find(({ id }) => id === key);

/** Whether each record can lead to several rows. */
export const isMany = (scope: Scope, link: StructureLink) =>
  link.kind === "relation" || Boolean(linkedField(scope, link)?.multiple);

/** The group that holds this field, if it is in one. */
export const groupOf = ({ schemas }: Scope, { schema_id }: Field) =>
  schemas.flatMap(({ fields }) => fields).find((field) => field.nested_schema_id === schema_id);

/** The field of the table itself that this one is in, however deep. */
export function rootOf(scope: Scope, field: Field): Field {
  const group = groupOf(scope, field);
  return group ? rootOf(scope, group) : field;
}

/** Whether the forms leave it out, itself or with a group that it is in. */
export function isArchived(scope: Scope, field: Field): boolean {
  const group = groupOf(scope, field);
  return field.archived_at !== null || (group !== undefined && isArchived(scope, group));
}

/** An added field, if it is drawn in this table. `table`: the one that really has it. */
export function addedField(
  scope: Scope,
  table: StructureTable,
  id: string,
): { field: Field; table: StructureTable } | undefined {
  const field = scope.schemas.flatMap(({ fields }) => fields).find((field) => field.id === id);
  if (!field) return undefined;
  const schema = rootOf(scope, field).schema_id;
  const owner = [table, ...relationsOf(scope, table)].find(
    (one) => schemaOf(scope, one)?.id === schema,
  );
  return owner && { field, table: owner };
}

export function linkName(scope: Scope, { from, to }: StructureLink): string {
  const name = (key: string) => ownName(tableOf(scope, key)!.names);
  return `${name(from)} → ${name(to)}`;
}

/** For the middle of a sentence. German keeps its capitals. */
export function inText(names: Names): string {
  const name = ownName(names);
  return languageOf(culture) === "de" ? name : name.toLocaleLowerCase(culture);
}

/** « 38 comptes ». */
export const countOf = (count: number, { one, names }: StructureTable) =>
  t.objects.count(count, inText(one), inText(names));

/** Keys of the tables that only some records have. */
export const specializationsIn = ({ links }: Pick<Structure, "links">) =>
  new Set(links.filter(({ kind }) => kind === "specialization").map(({ from }) => from));

/** With all the objects that a field can lead to, even those that nothing links yet. */
export function withTargets(scope: Scope, targets: string[]): Scope {
  const passing = objectsOf(scope.structure).filter(
    (table) =>
      table.target && targets.includes(table.target) && !scope.tables.some(({ key }) => key === table.key),
  );
  return { ...scope, tables: [...scope.tables, ...passing], passing };
}

/** `personal`, `searchable`: marks the fields that tell who someone is, and those that are searched. */
export function diagramOf(
  scope: Scope,
  personal?: PersonalFields,
  /** Name of the guard of each specialization that has one, by key of its table. */
  guards?: ReadonlyMap<string, string>,
  searchable?: SearchableFields,
): { tables: DiagramTable[]; links: DiagramLink[] } {
  const mark = (is: boolean | undefined) => is && { mark: t.schemas.personalShort };
  const sign = (is: boolean | undefined) => is && { searched: t.schemas.searchable };
  const kinds = {
    object: t.objects.object,
    part: t.objects.part,
    relation: t.objects.link,
    list: t.objects.list,
  };
  const specialized = specializationsIn(scope);
  const tones = { object: "main", part: "linked", relation: "linked", list: "list" } as const;
  const tables = scope.tables.map(
    (table): DiagramTable => ({
      key: table.key,
      title: ownName(table.names),
      tone: tones[table.kind],
      label: [
        ownName(table.names),
        specialized.has(table.key) ? t.linked.specialization : kinds[table.kind],
        ...(isElsewhere(scope, table) ? [t.links.ofAnother] : []),
      ].join(", "),
      ...(isElsewhere(scope, table) && { dotted: true }),
      ...(scope.passing?.includes(table) && { passing: true }),
      column: table.kind === "object" || scope.tables.length === 1 ? "left" : "right",
      fields: [
        ...nativeFields(scope, table).map(({ field, home }) => ({
          key: field.key,
          label: ownName(field.names),
          detail: nativeType(field),
          ...mark(personal?.supplied[home]?.[field.key]?.personal),
          ...sign(searchable?.supplied[home]?.[field.key]?.searchable),
        })),
        ...addedFields(scope, table).map((field) => ({
          key: field.id,
          label: named(field.labels),
          detail: addedType(scope, field),
          added: true,
          ...mark(personal?.added.includes(field.id)),
          ...sign(searchable?.added.includes(field.id)),
        })),
      ],
    }),
  );
  const links = scope.links.map((link): DiagramLink => {
    const guard = link.kind === "specialization" ? guards?.get(link.from) : undefined;
    const note = guard && t.linked.onlyIf(guard);
    return {
      key: link.key,
      label: [linkName(scope, link), ...(note ? [note] : [])].join(", "),
      from: { table: link.from, ...(link.field && { field: link.field }) },
      // What a link has is drawn in the table that it starts from.
      to: scope.links.find(({ key, kind }) => kind === "relation" && key === link.to)?.from ?? link.to,
      ends: [
        link.kind === "specialization" ? t.objects.one : t.objects.manyShort,
        isMany(scope, link) ? t.objects.manyShort : t.objects.one,
      ],
      ...(link.kind === "specialization" && { dashed: true }),
      ...(note && { note }),
    };
  });
  return { tables, links };
}

/** What to highlight in the diagram, for what is in the grid. */
export function selectionOf(scope: Scope, place: Place): Selection | null {
  if (place.kind === "link") return { kind: "link", link: place.link };
  if (!("table" in place)) return null;
  const own = tableOf(scope, place.table)!;
  const link = linkOf(scope, own);
  const table = link?.from ?? own.key;
  const id = place.kind === "field" ? place.field : place.kind === "newField" ? place.group : null;
  if (!id) return link ? { kind: "link", link: link.key } : { kind: "table", table };
  const added = addedField(scope, own, id);
  return { kind: "field", table, field: added ? rootOf(scope, added.field).id : id };
}

/** What the diagram says, besides what is in it. */
export const diagramTexts = (title: string): DiagramTexts => ({
  title,
  tableHelp: t.objects.tableHelp,
  linkHelp: t.objects.linkHelp,
  link: t.objects.link,
  zoomIn: t.objects.zoomIn,
  zoomOut: t.objects.zoomOut,
  zoom: t.objects.zoom,
  fit: t.objects.fit,
  focus: t.objects.focus,
  tidy: t.objects.tidy,
  fieldName: t.objects.newFieldName,
  rename: t.objects.rename,
});

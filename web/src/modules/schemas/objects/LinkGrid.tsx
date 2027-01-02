import { useRef, useState } from "react";
import type { FieldUpdate } from "../../../api/types/FieldUpdate.ts";
import type { StructureLink } from "../../../api/types/StructureLink.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import { Button, SaveButton, useUnsavedChanges } from "../../../ui/controls.tsx";
import { useTyped } from "../../../ui/typing.ts";
import { useSchemaChange } from "../queries.ts";
import { errorsOf, Grid, OtherError } from "./Grid.tsx";
import { type LinkGuards, NO_GUARDS, useLinkGuards, useResumed } from "./linkGuards.ts";
import {
  addedFields,
  addedType,
  inText,
  isMany,
  linkedField,
  linkName,
  nativeType,
  tableOf,
} from "./model.ts";
import type { Place } from "./place.ts";
import { useObject } from "./scope.ts";
import { TableActions } from "./TableActions.tsx";
import { AddFieldButton, archivedGroup, useModuleName, useTableLock } from "./TableGrid.tsx";

/** How two tables are linked, which the CRM decides, and the fields added to this link. */
export function LinkGrid({ link }: { link: StructureLink }) {
  const { api } = useTenant();
  const { scope, arrival, open } = useObject();
  const relation = scope.relations.find(({ key }) => key === link.key);
  const extendable = Boolean(relation?.target);
  const from = tableOf(scope, link.from)!;
  const tableLock = useTableLock(relation ?? from);
  const to = tableOf(scope, link.to)!;
  const module = useModuleName(from);
  const added = linkedField(scope, link);
  /** A field of the tenant that leads to a record, and not to a value of a list. */
  const guarded = added?.type === "link" && !added.archived_at ? added : null;
  const lock = (extendable || guarded) && tableLock;
  const place: Place = { kind: "link", link: link.key };
  const saved: LinkGuards = guarded
    ? { guard: guarded.guard, search_guard: guarded.search_guard }
    : NO_GUARDS;
  const { typed, draft, setTyped, sends, keeps } = useTyped<LinkGuards>(
    saved,
    useResumed<LinkGuards>(place),
  );
  const [done, setDone] = useState(arrival.notice ?? null);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(typed !== null, toSave);
  const guards = useLinkGuards({
    place,
    from: linkName(scope, link),
    target: guarded?.target ?? "",
    group: "rules",
    draft,
    changed: typed !== null,
    change(changes) {
      setTyped({ ...draft, ...changes });
      setDone(null);
    },
    locked: Boolean(lock),
    leaving,
  });
  const save = useSchemaChange(
    (entered: LinkGuards) => {
      sends(entered);
      const { schema_id, id, labels, required, multiple, position } = guarded!;
      const input: FieldUpdate = { labels, required, multiple, position, ...entered };
      return api("PUT", `/schemas/${schema_id}/fields/${id}`, input);
    },
    () => {
      setDone(keeps() ? t.objects.saved : null);
    },
  );
  const native = from.fields.find(({ key }) => key === link.field);
  const field = added
    ? { key: added.id, name: named(added.labels) }
    : native && { key: native.key, name: ownName(native.names) };
  const many = isMany(scope, link);
  const isList = to.kind === "list";
  const readOnly = { readOnly: true, type: "text" } as const;
  const properties: Property[] = [
    ...(field
      ? [
          {
            ...readOnly,
            key: "field",
            label: t.objects.field,
            group: "general",
            onOpen: () => open({ kind: "field", table: from.key, field: field.key }),
          },
        ]
      : []),
    {
      ...readOnly,
      key: "to",
      label: t.objects.to,
      group: "general",
      onOpen: () => open({ kind: "table", table: to.key }),
    },
    { ...readOnly, key: "module", label: t.objects.module, group: "general" },
    { ...readOnly, key: "from", label: t.objects.per(inText(from.one)), group: "rules" },
    { ...readOnly, key: "back", label: t.objects.per(inText(to.one)), group: "rules" },
    { ...readOnly, key: "required", label: t.common.required, group: "rules", type: "boolean" },
    ...guards.properties,
  ];
  if (from === to) {
    // Both ends have the same name: the field tells them apart.
    properties.splice(properties.findIndex(({ key }) => key === "back"), 1);
  }
  if (isList) {
    properties.push(
      { ...readOnly, key: "list", label: t.objects.onLists, group: "removal" },
      { ...readOnly, key: "records", label: t.objects.onRecords, group: "removal" },
    );
  }
  return (
    <>
      <Grid
        form={toSave}
        subject={link.key}
        kind={t.objects.link}
        title={linkName(scope, link)}
        lock={lock}
        done={done}
        groups={[
          { key: "general", label: t.objects.general },
          { key: "rules", label: t.objects.rules },
          ...(relation
            ? [
                {
                  key: "fields",
                  label: t.objects.fields,
                  rows: {
                    items: [
                      ...relation.fields.map((own) => ({
                        key: own.key,
                        label: ownName(own.names),
                        detail: nativeType(own),
                      })),
                      ...addedFields(scope, relation).map((own) => ({
                        key: own.id,
                        label: named(own.labels),
                        detail: addedType(scope, own),
                      })),
                    ],
                    empty: "",
                    onOpen: (key: string) => open({ kind: "field", table: relation.key, field: key }),
                  },
                },
                ...archivedGroup(scope, relation, open),
              ]
            : []),
          ...(isList ? [{ key: "removal", label: t.objects.removal }] : []),
        ]}
        properties={properties}
        values={{
          field: field?.name ?? null,
          to: ownName(to.names),
          module,
          from: many
            ? t.objects.many(inText(to.names))
            : link.required
              ? t.objects.exactlyOne(inText(to.one))
              : t.objects.oneAtMost(inText(to.one)),
          back: t.objects.many(inText(from.names)),
          required: link.required,
          list: t.objects.leftOut,
          records: t.objects.keptThere,
          ...guards.values,
        }}
        {...(relation && extendable && !tableLock && { actions: <TableActions table={relation.key} /> })}
        errors={errorsOf(save.error, properties)}
        {...(guarded &&
          !lock && {
            onSubmit: () => {
              if (!save.isPending) save.mutate(draft);
            },
          })}
        footer={
          <>
            <OtherError error={save.error} properties={properties} />
            {guarded && (
              <SaveButton
                changed={typed !== null}
                busy={save.isPending}
                locked={Boolean(lock)}
              />
            )}
            {relation && extendable && <AddFieldButton table={relation} />}
            <Button onClick={() => open({ kind: "table", table: to.key })}>
              {t.objects.open(ownName(to.names))}
            </Button>
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}

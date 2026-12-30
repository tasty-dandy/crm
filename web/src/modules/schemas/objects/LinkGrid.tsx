import type { StructureLink } from "../../../api/types/StructureLink.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import { Button } from "../../../ui/controls.tsx";
import { Grid, useFieldLock } from "./Grid.tsx";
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
import { useObject } from "./scope.ts";
import { AddFieldButton, archivedGroup, blockName } from "./TableGrid.tsx";

/** How two tables are linked, which the CRM decides, and the fields added to this link. */
export function LinkGrid({ link }: { link: StructureLink }) {
  const { scope, arrival, open } = useObject();
  const fieldLock = useFieldLock();
  const relation = scope.relations.find(({ key }) => key === link.key);
  const extendable = Boolean(relation?.target);
  const lock = extendable && fieldLock;
  const from = tableOf(scope, link.from)!;
  const to = tableOf(scope, link.to)!;
  const added = linkedField(scope, link);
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
  ];
  if (from === to) {
    // Both ends have the same name: the field tells them apart.
    properties.splice(properties.findIndex(({ key }) => key === "back"), 1);
  }
  if (isList) {
    properties.push(
      { ...readOnly, key: "used", label: t.objects.whenUsed, group: "removal" },
      { ...readOnly, key: "unused", label: t.objects.whenUnused, group: "removal" },
    );
  }
  return (
    <Grid
      subject={link.key}
      kind={t.objects.link}
      title={linkName(scope, link)}
      lock={lock}
      done={arrival.notice}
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
                      detail: addedType(own.type),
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
        module: blockName(scope, from),
        from: many
          ? t.objects.many(inText(to.names))
          : link.required
            ? t.objects.exactlyOne(inText(to.one))
            : t.objects.oneAtMost(inText(to.one)),
        back: t.objects.many(inText(from.names)),
        required: link.required,
        used: t.objects.isArchived,
        unused: t.objects.isDeleted,
      }}
      footer={
        <>
          {relation && extendable && <AddFieldButton table={relation} locked={Boolean(lock)} />}
          <Button onClick={() => open({ kind: "table", table: to.key })}>
            {t.objects.open(ownName(to.names))}
          </Button>
        </>
      }
    />
  );
}

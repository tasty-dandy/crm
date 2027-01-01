import { useRef, useState } from "react";
import { ApiError } from "../../../api/error.ts";
import type { Labels } from "../../../api/types/Labels.ts";
import type { MadeList } from "../../../api/types/MadeList.ts";
import type { NewValueList } from "../../../api/types/NewValueList.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import type { Property } from "../../../property-grid/index.ts";
import { Button, useUnsavedChanges } from "../../../ui/controls.tsx";
import { listKeyFor } from "../keys.ts";
import { useLists, useOwnModules, useSchemaChange } from "../queries.ts";
import { CancelButton, useArrivals } from "./FieldGrid.tsx";
import {
  errorsOf,
  Grid,
  LABELS,
  nameValues,
  newNameProperties,
  newTranslations,
  OtherError,
  renamed,
  useListLocks,
} from "./Grid.tsx";
import { READ_ONLY, useElsewhere } from "./ListGrid.tsx";
import { keyOf, namesToSend } from "./naming.ts";
import { pathTo } from "./place.ts";
import { useObject } from "./scope.ts";

/** A list of values that no field has yet, in the module of the object on the screen. */
export function NewListGrid() {
  const { tenant, api } = useTenant();
  const { main } = useObject().scope;
  const lists = useLists().data ?? [];
  const own = (useOwnModules().data ?? []).some(({ key }) => key === main.block);
  const { own: why } = useListLocks();
  const lock = useElsewhere() ? t.objects.changeInCopy : why;
  const locked = Boolean(lock);
  const [labels, setLabels] = useState<Labels>({});
  const [tree, setTree] = useState(false);
  const [touched, setTouched] = useState(false);
  const toSave = useRef<HTMLFormElement>(null);
  const leaving = useUnsavedChanges(touched, toSave);
  const goTo = useArrivals(leaving.leave);
  const key = keyOf(labels, lists.map((list) => list.key), listKeyFor);
  const add = useSchemaChange(
    () =>
      api<MadeList>("POST", "/schemas/lists", {
        ...(own && { module: main.block }),
        list: { ...(key && { key }), labels: namesToSend(tenant, labels, LABELS), tree },
      } satisfies NewValueList),
    (made) => {
      leaving.release();
      const place = { kind: "table", table: made.key } as const;
      goTo(pathTo(main.object, place), { notice: t.objects.listMade });
    },
  );
  const properties: Property[] = [
    ...newNameProperties(tenant, locked, t.objects.listExample),
    { ...READ_ONLY, key: "key", label: t.objects.key, help: t.objects.keyHelp },
    {
      key: "tree",
      label: t.objects.tree,
      group: "general",
      type: "boolean",
      readOnly: locked,
      help: t.objects.treeHelp,
    },
  ];
  const errors = errorsOf(add.error, properties);
  if (add.error instanceof ApiError && add.error.field) {
    const { field, reason } = add.error;
    if (reason?.reason === "list_exists") errors[field] = t.objects.listNameTaken(reason.name);
  }
  return (
    <>
      <Grid
        form={toSave}
        subject="new list"
        making
        kind={t.objects.list}
        title={t.objects.newList}
        lock={lock}
        groups={[{ key: "general", label: t.objects.general }, ...newTranslations(tenant)]}
        properties={properties}
        values={{ ...nameValues(labels), key, tree }}
        onChange={(property, value) => {
          if (property === "tree") setTree(value === true);
          else setLabels(renamed(labels, property, value) ?? labels);
          setTouched(true);
        }}
        errors={errors}
        onSubmit={() => !add.isPending && !locked && add.mutate(undefined)}
        footer={
          <>
            <OtherError error={add.error} properties={properties} />
            <Button type="submit" primary locked={locked} busy={add.isPending}>
              {t.objects.createList}
            </Button>
            <CancelButton to={{ kind: "table", table: main.key }} />
          </>
        }
      />
      {leaving.dialog}
    </>
  );
}

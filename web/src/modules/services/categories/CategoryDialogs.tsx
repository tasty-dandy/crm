import { type ReactNode, useState } from "react";
import type { Labels } from "../../../api/types/Labels.ts";
import type { ServiceCategories } from "../../../api/types/ServiceCategories.ts";
import type { ServiceCategory } from "../../../api/types/ServiceCategory.ts";
import type { ServiceCategoryInput } from "../../../api/types/ServiceCategoryInput.ts";
import type { ServiceCategoryUpdate } from "../../../api/types/ServiceCategoryUpdate.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { Group, Property } from "../../../property-grid/index.ts";
import { Button, Dialog } from "../../../ui/controls.tsx";
import { categoryKeyFor } from "../../schemas/keys.ts";
import {
  Deletion,
  errorsOf,
  Grid,
  LABELS,
  nameProperties,
  nameValues,
  newNameProperties,
  newTranslations,
  OtherError,
  renamed,
  translations,
} from "../../schemas/objects/Grid.tsx";
import { READ_ONLY } from "../../schemas/objects/ListGrid.tsx";
import { namesToSend } from "../../schemas/objects/naming.ts";
import { CATEGORIES, categoryAddress, useCategoryChange } from "./queries.ts";

/** Its names, and the key that programs know it by. */
function Names({
  subject,
  making = false,
  labels,
  categoryKey,
  properties,
  groups,
  error,
  busy,
  submit,
  onChange,
  onSubmit,
  onClose,
}: {
  subject: string;
  making?: boolean;
  labels: Labels;
  categoryKey: string;
  /** Of its names. */
  properties: Property[];
  groups: Group[];
  error: unknown;
  busy: boolean;
  submit: ReactNode;
  onChange: (labels: Labels) => void;
  onSubmit: () => void;
  onClose: () => void;
}) {
  const all: Property[] = [
    ...properties,
    { ...READ_ONLY, key: "key", label: t.objects.key, help: t.categories.keyHelp },
  ];
  return (
    <Grid
      subject={subject}
      making={making}
      title={t.categories.one}
      groups={[{ key: "general", label: t.objects.general }, ...groups]}
      properties={all}
      values={{ ...nameValues(labels), key: categoryKey }}
      errors={errorsOf(error, all)}
      onChange={(property, value) => {
        const next = renamed(labels, property, value);
        if (next) onChange(next);
      }}
      onSubmit={() => !busy && onSubmit()}
      footer={
        <>
          <OtherError error={error} properties={all} />
          <Button type="submit" primary busy={busy}>
            {submit}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </>
      }
    />
  );
}

/** Above whatever asks for it: nothing that is being typed there is lost. */
export function NewCategory({
  action,
  onClose,
  onDone,
}: {
  action: ServiceCategories["add"];
  onClose: () => void;
  onDone: (made: ServiceCategory) => void;
}) {
  const { tenant } = useTenant();
  const [labels, setLabels] = useState<Labels>({});
  const key = labels.en?.trim() ? categoryKeyFor(labels.en) : "";
  const add = useCategoryChange<void, ServiceCategory>(async ({ perform }) => {
    const input: ServiceCategoryInput = {
      labels: namesToSend(tenant, labels, LABELS),
      ...(key && { key }),
    };
    return perform(action, "POST", CATEGORIES, input);
  }, onDone);
  return (
    <Dialog title={t.categories.create} onClose={onClose}>
      <Names
        subject="new"
        making
        labels={labels}
        categoryKey={key}
        properties={newNameProperties(tenant, false)}
        groups={newTranslations(tenant)}
        error={add.error}
        busy={add.isPending}
        submit={t.categories.submit}
        onChange={setLabels}
        onSubmit={() => add.mutate()}
        onClose={onClose}
      />
    </Dialog>
  );
}

export function RenameCategory({
  category,
  onClose,
  onDone,
}: {
  category: ServiceCategory;
  onClose: () => void;
  onDone: () => void;
}) {
  const { tenant } = useTenant();
  const [labels, setLabels] = useState(category.labels);
  const save = useCategoryChange<ServiceCategoryUpdate>(
    ({ perform }, input) => perform(category.rename, "PUT", categoryAddress(category.id), input),
    onDone,
  );
  return (
    <Dialog title={t.categories.renaming(named(category.labels))} onClose={onClose}>
      <Names
        subject={category.id}
        labels={labels}
        categoryKey={category.key}
        properties={nameProperties(tenant, false)}
        groups={translations(tenant)}
        error={save.error}
        busy={save.isPending}
        submit={t.common.save}
        onChange={setLabels}
        onSubmit={() => save.mutate({ labels })}
        onClose={onClose}
      />
    </Dialog>
  );
}

/** One that has contracts stays: they are named. */
export function DeleteCategory({
  category,
  onClose,
  onDone,
}: {
  category: ServiceCategory;
  onClose: () => void;
  onDone: () => void;
}) {
  const remove = useCategoryChange<void>(
    ({ perform }) => perform(category.delete, "DELETE", categoryAddress(category.id)),
    onDone,
  );
  return (
    <Deletion
      name={named(category.labels)}
      what={t.categories.delete}
      off={category.delete.off}
      error={remove.error}
      busy={remove.isPending}
      onConfirm={() => remove.mutate()}
      onClose={onClose}
    >
      {t.categories.unused}
    </Deletion>
  );
}

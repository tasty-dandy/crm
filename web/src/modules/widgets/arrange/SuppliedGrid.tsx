import type { WidgetSize } from "../../../api/types/WidgetSize.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import {
  Grid,
  nameProperties,
  nameValues,
  renamed,
  translations,
} from "../../schemas/objects/Grid.tsx";
import { activeOnly } from "../../schemas/values.ts";
import { Several } from "../Several.tsx";
import { nameOf } from "./Canvas.tsx";
import { sorted, useEditor } from "./editor.ts";
import {
  choices,
  Moves,
  moveInto,
  Others,
  resize,
  sizeProperty,
  whenGroup,
  whenProperty,
  withinProperty,
} from "./grids.tsx";
import { useFieldsOf } from "./queries.ts";
import { edit, type Found, type Supplied } from "./sections.ts";

/** What a module supplies: its title, when it shows, and its fields when it has some. */
export function SuppliedGrid({ supplied, found }: { supplied: Supplied; found: Found }) {
  const editor = useEditor();
  const { tenant } = useTenant();
  const fieldsOf = useFieldsOf();
  const { data, draft } = editor;
  const { key, size, labels = {}, guard, fields } = supplied;
  const target = data.screen.supplied.find((one) => one.key === key)?.fields;
  const all = target ? fieldsOf(target) : [];
  const usual = activeOnly(all);

  const change = (apply: (supplied: Supplied) => void) => {
    const sections = edit(draft.sections, key, (element) => {
      if (element.type === "supplied") apply(element.supplied);
    });
    editor.setDraft({ ...draft, sections });
  };
  const choose = (next: string[] | undefined) =>
    change((one) => {
      if (next) one.fields = next;
      else delete one.fields;
    });

  const shown: Property[] = !target
    ? []
    : [
        {
          key: "which",
          label: t.arrange.whichFields,
          group: "fields",
          type: "choice",
          required: true,
          choices: choices(t.arrange.fieldChoices),
        },
        ...(fields
          ? [
              {
                key: "fields",
                label: t.arrange.chosenFields,
                group: "fields",
                type: "custom",
                render: (control) => (
                  <Several
                    control={control}
                    list={fields}
                    codeOf={(one) => one}
                    nameOf={(one) => named(all.find((field) => field.key === one)?.labels ?? {}) || one}
                    add={t.arrange.addField}
                    offered={usual.map((field) => ({
                      value: field.key,
                      label: named(field.labels),
                    }))}
                    onAdd={(one) => choose([...fields, one])}
                    onChange={choose}
                  />
                ),
              } satisfies Property,
            ]
          : []),
      ];
  const properties: Property[] = [
    // None at all leaves the one that it has by itself.
    ...nameProperties(tenant, false, t.arrange.suppliedNameHelp).map((one) => ({
      ...one,
      required: false,
    })),
    ...shown,
    ...whenProperty(editor, key, guard),
    ...sizeProperty(editor, found),
    withinProperty(editor, key),
  ];
  const { placed, others } = sorted(editor.errors, properties);

  function onChange(name: string, value: Value) {
    if (name === "within") return moveInto(editor, key, value);
    if (name === "size") return resize(editor, key, value as WidgetSize);
    // From what is shown already: it is shorter to take some away.
    if (name === "which") {
      return choose(value === "chosen" ? usual.map((field) => field.key) : undefined);
    }
    const texts = renamed(labels, name, value);
    if (!texts) return;
    change((one) => {
      delete one.labels;
      if (Object.values(texts).some((text) => text?.trim())) one.labels = texts;
    });
  }

  return (
    <Grid
      subject={key}
      kind={t.arrange.supplied}
      title={nameOf({ type: "supplied", supplied }, editor)}
      groups={[
        { key: "general", label: t.objects.general },
        ...translations(tenant),
        ...(target ? [{ key: "fields", label: t.arrange.fields, help: t.arrange.fieldsHelp }] : []),
        ...(data.screen.object === null ? [] : [whenGroup()]),
        { key: "position", label: t.arrange.position },
      ]}
      properties={properties}
      values={{
        ...nameValues(labels),
        which: fields ? "chosen" : "all",
        size,
        within: found.within ?? "",
      }}
      errors={placed}
      onChange={onChange}
      footer={
        <>
          <Others texts={others} />
          <Moves of={key} />
        </>
      }
    />
  );
}

import type { PlacedWidget } from "../../../api/types/PlacedWidget.ts";
import type { WidgetDefinition } from "../../../api/types/WidgetDefinition.ts";
import type { WidgetSize } from "../../../api/types/WidgetSize.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import { Grid } from "../../schemas/objects/Grid.tsx";
import { nodesOf, told } from "../tree/paths.ts";
import { componentOf, type Editor, objectOf, sorted, useEditor, wayOf } from "./editor.ts";
import {
  Moves,
  moveInto,
  Others,
  resize,
  sizeProperty,
  whenGroup,
  whenProperty,
  withinProperty,
} from "./grids.tsx";
import { each, edit, type Found } from "./sections.ts";

const TAB = "tabs.";

/** Where a widget is placed, and when it shows. What it shows is set in « Modules ». */
export function PlacedGrid({ placed, found }: { placed: PlacedWidget; found: Found }) {
  const editor = useEditor();
  const { data, draft } = editor;
  const { key, size, guard } = placed;
  const widget = data.widgets.find((one) => one.key === placed.widget);
  const seen = widget && objectOf(data, widget);
  // Otherwise it can still be moved, or taken away.
  const set = widget && seen ? widget : null;
  const way = wayOf(data, placed);
  const nodes = set && nodesOf(data.objects, way, data.screen.object === null);
  const tabs = set ? tabProperties(editor, set.definition) : [];
  const properties: Property[] = [
    ...(set
      ? [
          {
            key: "path",
            label: t.arrange.path,
            group: "position",
            type: "text",
            readOnly: true,
            onOpen: () => editor.setPanel({ type: "path", key, way }),
          } satisfies Property,
        ]
      : []),
    ...sizeProperty(editor, found),
    withinProperty(editor, key),
    ...whenProperty(editor, key, guard),
    ...(set
      ? [
          {
            key: "hide_when_empty",
            label: t.arrange.whenEmpty,
            group: "when",
            type: "choice",
            required: true,
            choices: [
              { value: "hide", label: t.arrange.hideIt },
              { value: "show", label: t.arrange.showIt },
            ],
          } satisfies Property,
        ]
      : []),
    ...tabs,
  ];
  const { placed: errors, others } = sorted(editor.errors, properties);

  function change(apply: (placed: PlacedWidget) => void) {
    const sections = edit(draft.sections, key, (element) => {
      if (element.type === "widget") apply(element.placed);
    });
    editor.setDraft({ ...draft, sections });
  }
  function onChange(name: string, value: Value) {
    if (name === "within") return moveInto(editor, key, value);
    if (name === "size") return resize(editor, key, value as WidgetSize);
    change((one) => {
      if (name === "hide_when_empty") {
        delete one.hide_when_empty;
        if (value === "hide") one.hide_when_empty = true;
      } else if (name.startsWith(TAB)) {
        const step = name.slice(TAB.length);
        const { [step]: _, ...rest } = one.tabs ?? {};
        one.tabs = { ...rest, ...(value && { [step]: String(value) }) };
      }
    });
  }

  return (
    <Grid
      subject={key}
      {...(set && { kind: ownName(componentOf(data, set.component).names) })}
      title={widget ? named(widget.labels) : placed.widget}
      warning={!widget ? t.arrange.goneWidget : seen ? undefined : t.arrange.hiddenObject}
      groups={[
        { key: "position", label: t.arrange.position },
        whenGroup(),
        ...(tabs.length > 0 ? [{ key: "tabs", label: t.arrange.opensTab }] : []),
      ]}
      properties={properties}
      values={{
        path: nodes ? told(nodes) : placed.path.join(" › "),
        size,
        within: found.within ?? "",
        hide_when_empty: placed.hide_when_empty ? "hide" : "show",
        ...Object.fromEntries(tabs.map((one) => [one.key, placed.tabs?.[one.key.slice(TAB.length)] ?? ""])),
      }}
      errors={errors}
      onChange={onChange}
      footer={
        <>
          <Others texts={others} />
          <Moves of={key} />
          {widget && (
            <button
              type="button"
              className="link arrange-elsewhere"
              onClick={() => editor.toWidget(widget.id)}
            >
              {t.building.change}
            </button>
          )}
        </>
      }
    />
  );
}

/** The tab that each step opens: those of this screen. */
function tabProperties({ draft }: Editor, { steps }: WidgetDefinition): Property[] {
  const tabs = [{ value: "", label: t.arrange.noTab }];
  each(draft.sections, (key, { element }) => {
    if (element.type === "tab") {
      tabs.push({ value: key, label: named(element.tab.labels) || t.arrange.tab });
    }
  });
  if (steps?.type !== "guards" || tabs.length === 1) return [];
  return steps.steps.map(({ key, labels }) => ({
    key: TAB + key,
    label: named(labels),
    group: "tabs",
    type: "choice",
    required: true,
    choices: tabs,
  }));
}

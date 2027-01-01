import type { PlacedWidget } from "../../../api/types/PlacedWidget.ts";
import type { WidgetDefinition } from "../../../api/types/WidgetDefinition.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import type { WidgetSize } from "../../../api/types/WidgetSize.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import { Grid } from "../../schemas/objects/Grid.tsx";
import { REPORTS } from "../address.ts";
import { nodesOf, told } from "../tree/paths.ts";
import { nameOf } from "./Canvas.tsx";
import { componentOf, type Editor, objectOf, sorted, useEditor, wayOf } from "./editor.ts";
import {
  Actions,
  moveInto,
  Others,
  resize,
  sizeProperty,
  whenGroup,
  whenProperty,
  withinProperty,
} from "./grids.tsx";
import { each, edit, type Found } from "./sections.ts";
import { type Content, useContent } from "./useContent.ts";

const TAB = "tabs.";

interface Props {
  placed: PlacedWidget;
  found: Found;
}

/** What a widget shows, where it is placed, and when it shows. */
export function PlacedGrid(props: Props) {
  const { data } = useEditor();
  const widget = data.widgets.find((one) => one.key === props.placed.widget);
  // Otherwise it can still be moved, or taken away.
  if (!widget || !objectOf(data, widget)) return <Placing {...props} widget={widget} content={null} />;
  return <WithContent {...props} widget={widget} />;
}

function WithContent({ widget, ...props }: Props & { widget: WidgetDetail }) {
  return <Placing {...props} widget={widget} content={useContent(widget, props.placed)} />;
}

function Placing({
  placed,
  found,
  widget,
  content,
}: Props & { widget: WidgetDetail | undefined; content: Content | null }) {
  const editor = useEditor();
  const { data, draft } = editor;
  const { key, size, guard } = placed;
  const set = content && widget;
  const way = wayOf(data, placed);
  const nodes = set && nodesOf(data.objects, way, data.screen.object === null);
  const tabs = set ? tabProperties(editor, set.definition) : [];
  // All the records of a report are there, page by page, and it always is.
  const isReport = data.screen.key === REPORTS;
  const properties: Property[] = [
    ...(content?.properties ?? []).filter(({ key }) => !isReport || key !== "definition.limit"),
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
    ...(set && !isReport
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
    if (content?.change(name, value)) return;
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
      {...(set && { kind: named(componentOf(data, set.component).names) })}
      title={nameOf({ type: "widget", placed }, editor)}
      warning={!widget ? t.arrange.goneWidget : content ? content.warning : t.arrange.hiddenObject}
      groups={[
        ...(content?.groups ?? []),
        ...(isReport ? [] : [whenGroup()]),
        ...(tabs.length > 0 ? [{ key: "tabs", label: t.arrange.opensTab }] : []),
        { key: "position", label: t.arrange.position },
      ]}
      properties={properties}
      values={{
        ...content?.values,
        path: nodes ? told(nodes) : placed.path.join(" › "),
        size,
        within: found.within ?? "",
        hide_when_empty: placed.hide_when_empty ? "hide" : "show",
        ...Object.fromEntries(tabs.map((one) => [one.key, placed.tabs?.[one.key.slice(TAB.length)] ?? ""])),
      }}
      errors={errors}
      onChange={onChange}
      actions={
        <Actions
          of={key}
          more={
            widget
              ? [
                  {
                    key: "widget",
                    label: t.building.change,
                    // What is changed here would be read there without it.
                    disabled: Boolean(draft.widgets?.[widget.key]),
                    onSelect: () => editor.toWidget(widget.id),
                  },
                ]
              : []
          }
        />
      }
      footer={
        others.length > 0 ? (
          <Others texts={others} />
        ) : (
          widget && draft.widgets?.[widget.key] && <p className="muted">{t.arrange.saveFirst}</p>
        )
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

import type { PlacedWidget } from "../../../api/types/PlacedWidget.ts";
import type { WidgetDefinition } from "../../../api/types/WidgetDefinition.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import type { WidgetSize } from "../../../api/types/WidgetSize.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import { useRoles } from "../../../core/queries.ts";
import { roleProperties, roleValues, rolesWith } from "../../buttons/rights.ts";
import { Grid, nameValues, renamed } from "../../schemas/objects/Grid.tsx";
import { REPORTS } from "../address.ts";
import { guardProperty } from "../../guards/guardProperty.tsx";
import { capital, languageName } from "../../../i18n/words.ts";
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
  withGuardOf,
  withinProperty,
} from "./grids.tsx";
import { each, edit, type Found } from "./sections.ts";
import { type Content, useContent } from "./useContent.ts";

const TAB = "tabs.";
/** Before each language of what its add button says while it does nothing. */
const ADD_OTHERWISE = "add_otherwise.";

interface Props {
  placed: PlacedWidget;
  found: Found;
}

/** When its button that makes one more record does something: on the page of a record. */
function addProperties(editor: Editor, key: string, { add_guard: value }: PlacedWidget): Property[] {
  const { data, draft } = editor;
  const { object } = data.screen;
  if (object === null) return [];
  const { addIf: label, always: none } = t.arrange;
  const source = withGuardOf(editor, key, (guard) => {
    const sections = edit(draft.sections, key, (element) => {
      if (element.type !== "widget") return;
      delete element.placed.add_guard;
      if (guard) element.placed.add_guard = guard;
      else delete element.placed.add_otherwise;
    });
    editor.setDraft({ ...draft, sections });
  });
  return [
    guardProperty(source, { property: "add_guard", group: "adds", label, object, value, none }),
    ...(value
      ? editor.languages.map(
          (language, rank): Property => ({
            key: ADD_OTHERWISE + language,
            label: rank === 0 ? t.buttons.otherwise : `${t.buttons.otherwise} (${capital(languageName(language))})`,
            group: "adds",
            type: "text",
            required: rank === 0,
          }),
        )
      : []),
  ];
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
  const isButton = Boolean(widget?.definition.button);
  const roles = useRoles();
  const who = isButton || !set ? [] : roleProperties(roles.data ?? [], placed.roles ?? [], "who");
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
    ...(isButton && data.screen.object !== null
      ? [
          {
            key: "awaited",
            label: t.arrange.visible,
            group: "when",
            type: "choice",
            required: true,
            choices: [
              { value: "awaited", label: t.arrange.ifAwaited },
              { value: "always", label: t.arrange.always },
            ],
            help: t.arrange.ifAwaitedHelp,
          } satisfies Property,
        ]
      : []),
    ...whenProperty(editor, key, guard),
    ...(set && !isReport && !isButton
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
    ...(set?.definition.adds ? addProperties(editor, key, placed) : []),
    ...who,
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
    const given = rolesWith(placed.roles ?? [], name, value);
    const texts = renamed(placed.add_otherwise ?? {}, name, value, ADD_OTHERWISE);
    change((one) => {
      if (given) {
        delete one.roles;
        if (given.length > 0) one.roles = given;
      } else if (texts) one.add_otherwise = texts;
      else if (name === "awaited") {
        delete one.awaited;
        if (value === "awaited") one.awaited = true;
      } else if (name === "hide_when_empty") {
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
        ...(set?.definition.adds ? [{ key: "adds", label: t.arrange.addGroup }] : []),
        ...(who.length > 0
          ? [{ key: "who", label: t.arrange.seenBy, help: t.arrange.seenByHelp }]
          : []),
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
        awaited: placed.awaited ? "awaited" : "always",
        ...roleValues(who, placed.roles ?? []),
        ...nameValues(placed.add_otherwise ?? {}, ADD_OTHERWISE),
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

/** Adding a widget: its form, its data, then what it shows, which are its settings. */
import { useState } from "react";
import type { Labels } from "../../../api/types/Labels.ts";
import type { PlacedWidget } from "../../../api/types/PlacedWidget.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { enumeration } from "../../../i18n/words.ts";
import type { Property } from "../../../property-grid/index.ts";
import { Button, Dialog } from "../../../ui/controls.tsx";
import { Deletion, Grid } from "../../schemas/objects/Grid.tsx";
import { DataTree } from "../tree/DataTree.tsx";
import { type Node, nodesOf, reached, told, type Way } from "../tree/paths.ts";
import {
  emptied,
  isEmptied,
  needsOne,
  newWidgetKey,
  problemsOf,
  reshaped,
  showsOne,
  widgetOf,
  type WidgetState,
  withWidget,
} from "./draft.ts";
import {
  byName,
  type Choice,
  componentOf,
  type Editor,
  elsewhere,
  objectOf,
  type Panel,
  rootsOf,
  startOf,
  useEditor,
} from "./editor.ts";
import { nameOf } from "./Canvas.tsx";
import { useScreenChange } from "./queries.ts";
import { edit, find, freeKey, insert, placedIn } from "./sections.ts";
import { useRecordCount } from "./WidgetGrid.tsx";

const codeOf = (choice: Choice) => JSON.stringify(choice);

interface Known {
  key: string;
  state: WidgetState;
  screens: string[];
  ways: Node[];
}

/** The widgets that can go on this screen, saved or not. */
function knownOf({ data, draft, language }: Editor): Known[] {
  const all = reached(data.objects, rootsOf(data));
  const keys = [...new Set([...data.widgets.map(({ key }) => key), ...Object.keys(draft.widgets)])];
  const placed = placedIn(draft.sections).map(({ widget }) => widget);
  return keys
    .flatMap((key) => {
      const state = widgetOf(draft, data.widgets, key)!;
      const component = componentOf(data, state.component);
      if (Object.keys(problemsOf(state, component, language)).length > 0) return [];
      const one = showsOne(state, component);
      const ways = all.filter(({ object, many }) => object === state.object && !(one && many));
      const here = placed.includes(key) ? [named(data.screen.names)] : [];
      return ways.length > 0
        ? [{ key, state, ways, screens: [...here, ...elsewhere(data, key)] }]
        : [];
    })
    .toSorted((a, b) => byName(named(a.state.labels), named(b.state.labels)));
}

type FormPanel = Extract<Panel, { type: "form" }>;

export function FormGrid({ panel }: { panel: FormPanel }) {
  const editor = useEditor();
  const { data, draft, setPanel } = editor;
  const { container, choice } = panel;
  const [asked, setAsked] = useState(false);
  const [deleting, setDeleting] = useState<Known | null>(null);
  const known = knownOf(editor);
  const section = nameOf(find(draft.sections, container)!.element, editor);
  const choose = (next: Choice) => setPanel({ ...panel, choice: next });
  const card = (value: Choice, name: string, detail?: string) => (
    <label key={codeOf(value)}>
      <input
        type="radio"
        name="arrange-form"
        checked={choice !== null && codeOf(choice) === codeOf(value)}
        onChange={() => choose(value)}
      />
      <span>
        <strong>{name}</strong>
        {detail && <small>{detail}</small>}
      </span>
    </label>
  );
  const removed = data.screen.supplied.filter(({ key }) => draft.removed.includes(key));
  const picked =
    choice && "widget" in choice ? known.find(({ key }) => key === choice.widget) : undefined;
  const properties: Property[] = [
    ...(known.length + removed.length > 0
      ? [
          {
            key: "known",
            label: t.arrange.alreadySet,
            group: "known",
            type: "custom",
            render: ({ "aria-labelledby": label }) => (
              <div className="wide arrange-cards" role="radiogroup" aria-labelledby={label}>
                {known.map(({ key, state, screens }) =>
                  card(
                    { widget: key },
                    named(state.labels),
                    [
                      ownName(componentOf(data, state.component).names),
                      screens.length > 0
                        ? t.arrange.usedOn(enumeration(screens))
                        : t.arrange.notUsed,
                    ].join(" · "),
                  ),
                )}
                {removed.map(({ key, names }) =>
                  card({ supplied: key }, named(names), t.arrange.supplied),
                )}
              </div>
            ),
          } satisfies Property,
        ]
      : []),
    {
      key: "new",
      label: t.arrange.new,
      group: "new",
      type: "custom",
      render: ({ "aria-labelledby": label }) => (
        <div className="wide arrange-cards two" role="radiogroup" aria-labelledby={label}>
          {data.components.map(({ key, names }) => card({ component: key }, ownName(names)))}
        </div>
      ),
    },
  ];
  const next = () => {
    if (!choice) return setAsked(true);
    if ("supplied" in choice) return placeSupplied(editor, container, choice.supplied);
    if (picked) {
      const [way, ...others] = picked.ways;
      if (others.length === 0) return place(editor, container, picked.key, way!);
      return setPanel({ type: "data", container, choice: { widget: picked.key }, way: way! });
    }
    if (!("component" in choice)) return;
    const [root, ...others] = rootsOf(data);
    const alone = needsOne(componentOf(data, choice.component)) && others.length === 0;
    setPanel({ type: "data", container, choice, way: alone ? root! : null });
  };
  return (
    <>
      <Grid
        subject="form"
        kind={t.arrange.addTo(section)}
        title={t.arrange.addWidget}
        groups={[
          {
            key: "known",
            label: t.arrange.alreadySet,
            ...(properties.length === 1 && { help: t.arrange.noneSet }),
          },
          { key: "new", label: t.arrange.new },
        ]}
        properties={properties}
        values={{}}
        errors={asked && !choice ? { new: t.arrange.chooseForm } : {}}
        footer={
          <>
            <Button primary onClick={next}>
              {t.arrange.next}
            </Button>
            <Button onClick={() => editor.select(container)}>{t.common.cancel}</Button>
            {picked && !picked.screens.includes(named(data.screen.names)) && (
              <Button onClick={() => setDeleting(picked)}>{t.arrange.deleteWidget}</Button>
            )}
          </>
        }
      />
      {deleting && (
        <DeleteWidget
          known={deleting}
          onClose={() => setDeleting(null)}
          onDone={() => {
            const { [deleting.key]: _, ...widgets } = draft.widgets;
            editor.setDraft({ ...draft, widgets });
            setPanel({ ...panel, choice: null });
            setDeleting(null);
          }}
        />
      )}
    </>
  );
}

/** For good, unlike what leaves a screen. The server tells where it still is. */
function DeleteWidget({
  known: { state },
  onClose,
  onDone,
}: {
  known: Known;
  onClose: () => void;
  onDone: () => void;
}) {
  const { id } = state;
  const remove = useScreenChange<void>(
    // One that nobody saved is only here.
    (api) => (id === null ? Promise.resolve() : api("DELETE", `/widgets/${id}`)),
    { onDone },
  );
  return (
    <Deletion
      name={named(state.labels)}
      what={t.arrange.deleteWidget}
      error={remove.error}
      busy={remove.isPending}
      onConfirm={() => remove.mutate()}
      onClose={onClose}
    >
      {t.arrange.deleteHelp}
    </Deletion>
  );
}

/** At the end of a section, then selected: its settings are the last step. */
function place(editor: Editor, container: string, widget: string, way: Way, state?: WidgetState) {
  const { draft, data } = editor;
  const component = (state ?? widgetOf(draft, data.widgets, widget))!.component;
  const placed: PlacedWidget = {
    key: freeKey(draft.sections, "widget"),
    widget,
    ...startOf(data, way),
    size: component === "number" ? "small" : "medium",
  };
  const sections = insert(draft.sections, container, { type: "widget", placed });
  editor.setDraft({
    ...draft,
    sections,
    widgets: { ...draft.widgets, ...(state && { [widget]: state }) },
  });
  editor.select(placed.key);
}

function placeSupplied(editor: Editor, container: string, key: string) {
  const { draft } = editor;
  const supplied = { type: "supplied" as const, key, size: "medium" as const };
  editor.setDraft({
    ...draft,
    sections: insert(draft.sections, container, { type: "supplied", supplied }),
    removed: draft.removed.filter((one) => one !== key),
  });
  editor.select(key);
}

/** Named after its data until someone finds better. */
function titleOf({ data, languages }: Editor, node: Node): Labels {
  const object = data.objects.find((one) => one.object === node.object)!;
  const names = node.many ? object.names : object.one;
  const labels = Object.fromEntries(
    languages.flatMap((language) => (names[language] ? [[language, names[language]]] : [])),
  );
  return { [languages[0]!]: named(names), ...labels };
}

type DataPanel = Extract<Panel, { type: "data" | "path" }>;

/** Where the records of a widget are, from the one of the screen. */
export function DataGrid({ panel }: { panel: DataPanel }) {
  const editor = useEditor();
  const { data, draft, setPanel, example, shown } = editor;
  const [asked, setAsked] = useState(false);
  const [changing, setChanging] = useState<Node | null>(null);
  const placed =
    panel.type === "path" ? findPlaced(editor, panel.key) : null;
  const key =
    placed?.widget ??
    (panel.type === "data" && "widget" in panel.choice ? panel.choice.widget : null);
  const state = key === null ? null : widgetOf(draft, data.widgets, key);
  const component = componentOf(
    data,
    state?.component ?? (panel.type === "data" && "component" in panel.choice ? panel.choice.component : ""),
  );
  const single = state ? showsOne(state, component) : needsOne(component);
  // It would show something else on the other screens.
  const others = key === null ? [] : elsewhere(data, key);
  // One that is only placed here can be about anything: its settings follow.
  const fixed = state && (panel.type === "data" || others.length > 0) ? state.object : null;
  const roots = rootsOf(data);
  const { way } = panel;
  const nodes = way && nodesOf(data.objects, way, data.screen.object === null);
  const end = nodes?.at(-1) ?? null;
  const nobody = data.screen.object !== null && shown.record === null;
  const count = useRecordCount(
    editor,
    end && !nobody ? { object: end.object, ...startOf(data, end) } : null,
  );
  const properties: Property[] = [
    {
      key: "tree",
      label: t.arrange.relatedObjects,
      group: "data",
      type: "custom",
      render: () => (
        <div className="wide">
          <DataTree
            label={t.arrange.relatedObjects}
            objects={data.objects}
            roots={roots}
            value={way}
            onChoose={({ from, path }) => setPanel({ ...panel, way: { from, path } })}
            leaveOut={({ many }) => single && many}
            {...(fixed !== null && { canChoose: ({ object }: Node) => object === fixed })}
          />
        </div>
      ),
    },
    {
      key: "path",
      label: t.arrange.path,
      group: "data",
      type: "custom",
      render: () => (
        <output className="lines">
          {nodes && end && (
            <>
              <strong>{told(nodes)}</strong>
              {count !== null && (
                <span>
                  {example === null
                    ? t.arrange.foundInAll(end.label, count)
                    : t.arrange.found(end.label, count, example)}
                </span>
              )}
            </>
          )}
        </output>
      ),
    },
  ];
  const help =
    fixed !== null && others.length > 0
      ? t.arrange.keepsObject(enumeration(others))
      : single
        ? t.arrange.singleOnly
        : undefined;

  function apply(node: Node, clear: boolean) {
    if (panel.type !== "path" || !placed) return;
    const sections = edit(draft.sections, panel.key, (element) => {
      if (element.type !== "widget") return;
      delete element.placed.from;
      Object.assign(element.placed, startOf(data, node));
    });
    const moved = { ...draft, sections };
    const next = clear
      ? withWidget(moved, data.widgets, placed.widget, (widget) => {
          const { information } = objectOf(data, node)!;
          const definition = emptied(widget.definition);
          return {
            ...widget,
            object: node.object,
            definition: reshaped(definition, component, information, node.many),
          };
        })
      : moved;
    editor.setDraft(next);
    editor.select(panel.key);
  }

  function next() {
    if (!end) return setAsked(true);
    if (panel.type === "path") {
      if (!state) return;
      if (state.object === end.object) return apply(end, false);
      if (isEmptied(state.definition)) return apply(end, true);
      return setChanging(end);
    }
    if (key !== null) return place(editor, panel.container, key, end);
    const { information } = objectOf(data, end)!;
    place(editor, panel.container, newWidgetKey(draft, data.widgets), end, {
      id: null,
      version: "",
      labels: titleOf(editor, end),
      component: component.key,
      object: end.object,
      definition: {
        ...reshaped({}, component, information, end.many),
        ...(component.opens && { opens: true }),
      },
    });
  }
  return (
    <>
      <Grid
        subject="data"
        kind={ownName(component.names)}
        title={state ? named(state.labels) : t.arrange.newWidget}
        groups={[{ key: "data", label: t.arrange.data, ...(help && { help }) }]}
        properties={properties}
        values={{}}
        errors={asked && !end ? { tree: t.arrange.chooseObject } : {}}
        footer={
          <>
            <Button primary onClick={next}>
              {t.arrange.next}
            </Button>
            <Button
              onClick={() => editor.select(panel.type === "path" ? panel.key : panel.container)}
            >
              {t.common.cancel}
            </Button>
          </>
        }
      />
      {changing && (
        <Dialog title={t.arrange.changeObject} onClose={() => setChanging(null)}>
          <p>{t.arrange.changeObjectHelp}</p>
          <div className="row">
            <Button primary onClick={() => apply(changing, true)}>
              {t.arrange.changeObjectConfirm}
            </Button>
            <Button onClick={() => setChanging(null)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
    </>
  );
}

function findPlaced({ draft }: Editor, key: string): PlacedWidget | null {
  const element = find(draft.sections, key)?.element;
  return element?.type === "widget" ? element.placed : null;
}


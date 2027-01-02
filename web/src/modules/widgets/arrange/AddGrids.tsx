/** Placing a widget: which one, and how its records are related to the one of the screen. Or a link. */
import { useState } from "react";
import type { PlacedWidget } from "../../../api/types/PlacedWidget.ts";
import type { WidgetDetail } from "../../../api/types/WidgetDetail.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import { Button } from "../../../ui/controls.tsx";
import type { IconName } from "../../../ui/Icon.tsx";
import type { MenuItem } from "../../../ui/Menu.tsx";
import { Grid } from "../../schemas/objects/Grid.tsx";
import { blockOf } from "../blocks.ts";
import { showsOne } from "../definition.ts";
import { DataTree } from "../tree/DataTree.tsx";
import { nodesOf, told, type Way } from "../tree/paths.ts";
import {
  byName,
  type Choice,
  componentOf,
  type Editor,
  homeOf,
  listedOn,
  objectOf,
  objectsOn,
  pagesFrom,
  type Panel,
  rootsOf,
  startOf,
  textsOf,
  useEditor,
} from "./editor.ts";
import { iconOf } from "../icons.ts";
import { type Adding, nameOf } from "./Canvas.tsx";
import type { Draft } from "./draft.ts";
import { type Arrangement, useRecordCount } from "./queries.ts";
import { canAddSection, edit, find, freeKey, insert } from "./sections.ts";
import { type Refusal, refusedOn, waysTo } from "./ways.ts";

type RefusedPanel = Extract<Panel, { type: "refused" }>;

/** What the « + » of a section offers: another section, then the widgets by module, and the rest. */
export function addingTo(editor: Editor, container: string): Adding {
  const { data, draft } = editor;
  const add = (choice: Choice) => {
    const placed =
      "supplied" in choice
        ? withSupplied(draft, container, choice.supplied)
        : "list" in choice
          ? withList(draft, container, choice.list)
          : withPlaced(data, draft, container, choice.widget);
    // Someone deleted it meanwhile.
    if (!placed) return;
    editor.setDraft(placed.draft);
    editor.select(placed.key);
  };
  const item = (
    value: Choice,
    icon: IconName,
    group: string,
    label: string,
    detail?: string,
  ): MenuItem => ({
    key: JSON.stringify(value),
    icon,
    group,
    label,
    ...(detail && { detail }),
    onSelect: () => add(value),
  });
  const known = data.widgets
    .filter((widget) => waysTo(data, widget).length > 0)
    .toSorted((a, b) => byName(named(a.labels), named(b.labels)));
  const listed = listedOn(data);
  const widgets = [
    ...data.structure.blocks.map(({ key, names }) => ({ key, label: ownName(names) })),
    ...data.modules
      .map(({ key, labels }) => ({ key, label: named(labels) }))
      .toSorted((a, b) => byName(a.label, b.label)),
  ].flatMap(({ key, label }) => [
    // There from the start: nobody has to make them.
    ...listed
      .filter(({ object }) => blockOf(data.structure, object) === key)
      .map(({ object, names }) =>
        item({ list: object }, "records", label, t.pages.listOf(named(names)), t.pages.listDetail),
      ),
    ...known
      .filter(({ object }) => blockOf(data.structure, object) === key)
      .map(({ key: widget, labels, component }) =>
        item(
          { widget },
          iconOf(component),
          label,
          named(labels),
          named(componentOf(data, component).names),
        ),
      ),
  ]);
  const supplied = data.screen.supplied
    .filter(({ key }) => draft.removed.includes(key))
    .map(({ key, names }) => item({ supplied: key }, "box", t.arrange.supplied, named(names)));
  const offered = [...widgets, ...supplied];
  const refused = refusedOn(data).length;
  return {
    title: t.arrange.addTo(nameIn(editor, container)),
    items: [
      ...(canAddSection(draft.sections, container)
        ? [
            {
              key: "section",
              icon: "section" as const,
              label: t.arrange.section,
              onSelect: () => editor.addSection(container),
            },
          ]
        : []),
      ...offered,
      {
        key: "new",
        icon: "plus",
        label: t.building.create,
        apart: true,
        onSelect: () => editor.toNewWidget(container, nameIn(editor, container)),
      },
      ...(pagesFrom(data).length > 0
        ? [
            {
              key: "link",
              icon: "link" as const,
              label: t.pages.linkTo,
              onSelect: () => editor.setPanel({ type: "link", container, page: null }),
            },
          ]
        : []),
      ...(refused > 0
        ? [
            {
              key: "refused",
              icon: "eyeOff" as const,
              label: textsOf(data).refused,
              detail: `(${refused})`,
              onSelect: () => editor.setPanel({ type: "refused", container }),
            },
          ]
        : []),
    ],
    note: offered.length === 0 ? textsOf(data).noneSet : undefined,
  };
}

const nameIn = (editor: Editor, key: string) =>
  nameOf(find(editor.draft.sections, key)!.element, editor);

/** The widgets that cannot go on this screen, each with what keeps it away. */
export function RefusedGrid({ panel }: { panel: RefusedPanel }) {
  const editor = useEditor();
  const { data } = editor;
  const label = textsOf(data).refused;
  const refused = refusedOn(data).toSorted((a, b) =>
    byName(named(a.widget.labels), named(b.widget.labels)),
  );
  return (
    <Grid
      subject="refused"
      kind={t.arrange.addTo(nameIn(editor, panel.container))}
      title={t.arrange.addWidget}
      groups={[{ key: "refused", label }]}
      properties={[
        {
          key: "refused",
          label,
          group: "refused",
          type: "custom",
          render: ({ "aria-labelledby": labelled }) => (
            <ul className="wide arrange-refused" aria-labelledby={labelled}>
              {refused.map(({ widget, refusal }) => (
                <li key={widget.key}>
                  <strong>{named(widget.labels)}</strong>
                  <small>{reasonOf(data, widget, refusal)}</small>
                </li>
              ))}
            </ul>
          ),
        },
      ]}
      values={{}}
      footer={<Button onClick={() => editor.select(panel.container)}>{t.common.close}</Button>}
    />
  );
}

/** What keeps a widget away from the screen, and what to do about it if something can be done. */
function reasonOf(data: Arrangement, widget: WidgetDetail, refusal: Refusal): string {
  const texts = textsOf(data).refusals;
  switch (refusal.why) {
    case "object":
    case "form":
      return texts[refusal.why](moduleName(data, refusal.module), moduleName(data, homeOf(data)));
    case "apart": {
      const object = objectOf(data, widget);
      return texts.apart(object ? named(object.names) : widget.object);
    }
    case "report":
      return t.reports.arrange.refusals.report;
    default:
      return texts[refusal.why];
  }
}

function moduleName({ structure, modules }: Arrangement, key: string | null): string {
  const own = modules.find((one) => one.key === key);
  if (own) return named(own.labels);
  const block = structure.blocks.find((one) => one.key === key);
  return block ? ownName(block.names) : (key ?? "");
}

/** With a widget at the end of a section. `null` when nothing leads to its records. */
export function withPlaced(data: Arrangement, draft: Draft, container: string, key: string) {
  const widget = data.widgets.find((one) => one.key === key);
  const way = widget && waysTo(data, widget)[0];
  if (!way || !find(draft.sections, container)) return null;
  const placed: PlacedWidget = {
    key: freeKey(draft.sections, "widget"),
    widget: key,
    ...startOf(data, way),
    size: widget.component === "number" ? "small" : "medium",
    // A button is there when its event is of use, until someone says otherwise.
    ...(widget.definition.button && data.screen.object !== null && { awaited: true }),
  };
  const sections = insert(draft.sections, container, { type: "widget", placed });
  return { key: placed.key, draft: { ...draft, sections } };
}

function withSupplied(draft: Draft, container: string, key: string) {
  const supplied = { type: "supplied" as const, key, size: "medium" as const };
  const sections = insert(draft.sections, container, { type: "supplied", supplied });
  const removed = draft.removed.filter((one) => one !== key);
  return { key, draft: { ...draft, sections, removed } };
}

function withList(draft: Draft, container: string, object: string) {
  const list = { type: "list" as const, key: freeKey(draft.sections, "list"), object };
  const sections = insert(draft.sections, container, { type: "list", list });
  return { key: list.key, draft: { ...draft, sections } };
}

function withLink(draft: Draft, container: string, page: string) {
  const link = { type: "link" as const, key: freeKey(draft.sections, "link"), page };
  const sections = insert(draft.sections, container, { type: "link", link });
  return { key: link.key, draft: { ...draft, sections } };
}

type LinkPanel = Extract<Panel, { type: "link" }>;

/** The other pages of the tenant, for a link to one of them. */
export function AddLinkGrid({ panel }: { panel: LinkPanel }) {
  const editor = useEditor();
  const { data, draft, setPanel } = editor;
  const { container, page } = panel;
  const [asked, setAsked] = useState(false);
  const add = () => {
    if (page === null) return setAsked(true);
    const placed = withLink(draft, container, page);
    editor.setDraft(placed.draft);
    editor.select(placed.key);
  };
  return (
    <Grid
      subject="link"
      kind={t.arrange.addTo(nameOf(find(draft.sections, container)!.element, editor))}
      title={t.pages.linkTo}
      groups={[{ key: "page", label: t.pages.target }]}
      properties={[
        {
          key: "page",
          label: t.pages.target,
          group: "page",
          type: "custom",
          render: ({ "aria-labelledby": labelled }) => (
            <div className="wide arrange-cards known" role="radiogroup" aria-labelledby={labelled}>
              {pagesFrom(data).map(({ value, label }) => (
                <label key={value}>
                  <input
                    type="radio"
                    name="arrange-link"
                    aria-label={label}
                    checked={page === value}
                    onChange={() => setPanel({ ...panel, page: value })}
                  />
                  <span>
                    <strong>{label}</strong>
                  </span>
                </label>
              ))}
            </div>
          ),
        },
      ]}
      values={{}}
      errors={asked && page === null ? { page: t.pages.chooseTarget } : {}}
      footer={
        <>
          <Button primary onClick={add}>
            {textsOf(data).addHere}
          </Button>
          <Button onClick={() => editor.select(container)}>{t.common.cancel}</Button>
        </>
      }
    />
  );
}

type PathPanel = Extract<Panel, { type: "path" }>;

/** Where the records of a widget are, from the one of the screen. */
export function PathGrid({ panel }: { panel: PathPanel }) {
  const editor = useEditor();
  const { data, draft, example, shown } = editor;
  const { key } = panel;
  // Nothing changes before it is confirmed.
  const [way, setWay] = useState<Way>(panel.way);
  const [asked, setAsked] = useState(false);
  const element = find(draft.sections, key)?.element;
  const widget =
    element?.type === "widget"
      ? data.widgets.find((one) => one.key === element.placed.widget)
      : undefined;
  const component = widget && componentOf(data, widget.component);
  const single = widget && component ? showsOne(widget, component) : false;
  const end = nodesOf(data.objects, way, data.screen.object === null)?.at(-1) ?? null;
  const suited = end !== null && end.object === widget?.object;
  const nobody = data.screen.object !== null && shown.record === null;
  const count = useRecordCount(
    nobody ? null : shown,
    end && { object: end.object, ...startOf(data, end) },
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
            objects={objectsOn(data)}
            roots={rootsOf(data)}
            value={way}
            onChoose={({ from, path }) => setWay({ from, path })}
            leaveOut={({ many }) => single && many}
            canChoose={({ object }) => object === widget?.object}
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
          {end && (
            <>
              <strong>
                {told(nodesOf(data.objects, way, data.screen.object === null) ?? [])}
              </strong>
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
  const apply = () => {
    if (!suited) return setAsked(true);
    const sections = edit(draft.sections, key, (one) => {
      if (one.type !== "widget") return;
      delete one.placed.from;
      Object.assign(one.placed, startOf(data, way));
    });
    editor.setDraft({ ...draft, sections });
    editor.select(key);
  };
  return (
    <Grid
      subject="path"
      {...(component && { kind: named(component.names) })}
      title={widget ? named(widget.labels) : t.arrange.path}
      groups={[
        {
          key: "data",
          label: t.arrange.data,
          ...(single && { help: t.arrange.singleOnly }),
        },
      ]}
      properties={properties}
      values={{}}
      errors={asked && !suited ? { tree: t.arrange.chooseObject } : {}}
      footer={
        <>
          <Button primary onClick={apply}>
            {t.arrange.next}
          </Button>
          <Button onClick={() => editor.select(key)}>{t.common.cancel}</Button>
        </>
      }
    />
  );
}

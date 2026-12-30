import type { PlacedWidget } from "../../../api/types/PlacedWidget.ts";
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import type { WidgetDefinition } from "../../../api/types/WidgetDefinition.ts";
import type { WidgetDraft } from "../../../api/types/WidgetDraft.ts";
import type { WidgetInformation } from "../../../api/types/WidgetInformation.ts";
import type { WidgetPlace } from "../../../api/types/WidgetPlace.ts";
import type { WidgetPlug } from "../../../api/types/WidgetPlug.ts";
import type { WidgetSize } from "../../../api/types/WidgetSize.ts";
import type { WidgetStep } from "../../../api/types/WidgetStep.ts";
import { languagesOf } from "../../../core/languages.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { capital, enumeration, languageName } from "../../../i18n/words.ts";
import type { Choice, Control, Property, Value } from "../../../property-grid/index.ts";
import { Button } from "../../../ui/controls.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import {
  Grid,
  LABELS,
  nameProperties,
  nameValues,
  renamed,
  translations,
} from "../../schemas/objects/Grid.tsx";
import { nodesOf, told } from "../tree/paths.ts";
import {
  codeOf,
  MAX_STEPS,
  needsOne,
  plugOf,
  plugsFor,
  problemsOf,
  reshaped,
  sortable,
  widgetOf,
  type WidgetState,
  withWidget,
} from "./draft.ts";
import { componentOf, type Editor, elsewhere, objectOf, sorted, useEditor, wayOf } from "./editor.ts";
import {
  guardProperty,
  Moves,
  moveInto,
  Others,
  resize,
  sizeProperty,
  whenGroup,
  whenProperty,
  withinProperty,
} from "./grids.tsx";
import { usePreview } from "./queries.ts";
import { each, edit, type Found } from "./sections.ts";

const COUNT: WidgetPlug[] = [{ type: "calculation", calculation: "count" }];

/** How many records a path leads to, of those that meet a guard if there is one. */
export function useRecordCount(
  { shown }: Pick<Editor, "shown">,
  asked: Pick<WidgetDraft, "object" | "path" | "from"> | null,
  guard?: string,
): number | null {
  const definition = { places: { value: COUNT }, ...(guard && { guard }) };
  const { data } = usePreview(shown, asked && { ...asked, component: "number", definition });
  const value = asked && data?.type === "rows" ? data.rows[0]?.values[0] : null;
  return typeof value === "number" ? value : null;
}

/** The settings of a widget, and of where it is placed. */
export function WidgetGrid({ placed, found }: { placed: PlacedWidget; found: Found }) {
  const editor = useEditor();
  const { data, draft } = editor;
  const widget = widgetOf(draft, data.widgets, placed.widget);
  const object = widget && objectOf(data, widget);
  const props = { placed, found, editor };
  // It can still be moved, or taken away.
  if (!widget || !object) {
    return <PlacedOnly {...props} note={widget ? t.arrange.hiddenObject : t.arrange.goneWidget} />;
  }
  return <Settings {...props} widget={widget} information={object.information} />;
}

interface Props {
  placed: PlacedWidget;
  found: Found;
  editor: Editor;
}

function PlacedOnly({ placed, found, editor, note }: Props & { note: string }) {
  const { data, draft } = editor;
  const { key, size, guard } = placed;
  const widget = widgetOf(draft, data.widgets, placed.widget);
  const properties = [
    ...sizeProperty(editor, found),
    withinProperty(editor, key),
    ...whenProperty(editor, key, guard),
  ];
  const { placed: errors, others } = sorted(editor.errors, properties);
  return (
    <Grid
      subject={key}
      title={widget ? named(widget.labels) : placed.widget}
      warning={note}
      groups={[{ key: "position", label: t.arrange.position }, whenGroup()]}
      properties={properties}
      values={{ size, within: found.within ?? "" }}
      errors={errors}
      onChange={(name, value) => {
        if (name === "within") moveInto(editor, key, value);
        else resize(editor, key, value as WidgetSize);
      }}
      footer={
        <>
          <Others texts={others} />
          <Moves of={key} />
        </>
      }
    />
  );
}

const PLACES = "definition.places.";
const STEPS = "definition.steps";
const PER_GUARD = "guards";

function Settings({
  placed,
  found,
  editor,
  widget,
  information,
}: Props & { widget: WidgetState; information: WidgetInformation[] }) {
  const { tenant } = useTenant();
  const { data, draft, setDraft, language } = editor;
  const { key } = placed;
  const component = componentOf(data, widget.component);
  const way = wayOf(data, placed);
  const nodes = nodesOf(data.objects, way, data.screen.object === null);
  const several = nodes?.at(-1)?.many ?? false;
  const { definition } = widget;
  const nobody = data.screen.object !== null && editor.shown.record === null;
  const asked = nobody || !nodes ? null : { ...placed, object: widget.object };
  const total = useRecordCount(editor, asked && pathOnly(asked));
  const met = useRecordCount(
    editor,
    asked && definition.guard ? pathOnly(asked) : null,
    definition.guard,
  );

  const update = (change: (widget: WidgetState) => WidgetState) =>
    setDraft(withWidget(draft, data.widgets, placed.widget, change));
  const define = (more: Partial<Record<keyof WidgetDefinition, unknown>>) =>
    update((one) => {
      const next = { ...one.definition, ...more };
      const kept = Object.entries(next).filter(([, value]) => value !== undefined);
      return { ...one, definition: Object.fromEntries(kept) as unknown as WidgetDefinition };
    });
  const fill = (place: string, plugs: WidgetPlug[]) =>
    define({ places: { ...definition.places, [place]: plugs } });

  const uses = elsewhere(data, placed.widget);
  const problems = editor.told ? problemsOf(widget, component, language) : {};
  const missing = Object.fromEntries(
    Object.entries(problems).map(([path, problem]) => [
      path,
      problem === "place" && path === `${PLACES}title`
        ? t.arrange.titleNeeded
        : t.arrange.problems[problem],
    ]),
  );
  const filling: Filling = { component, information, several, definition, fill, editor };
  const rail = component.reading === "steps";
  const many = component.reading === "many";
  const properties: Property[] = [
    ...nameProperties(tenant, false).map((property) =>
      property.key === LABELS + language ? { ...property, label: t.arrange.title } : property,
    ),
    {
      key: "component",
      label: t.arrange.form,
      group: "general",
      type: "choice",
      required: true,
      choices: data.components
        .filter((one) => one.key === component.key || !(several && needsOne(one)))
        .map((one) => ({ value: one.key, label: ownName(one.names) })),
    },
    {
      key: "path",
      label: t.arrange.path,
      group: "general",
      type: "text",
      readOnly: true,
      onOpen: () => editor.setPanel({ type: "path", key, way }),
    },
    ...component.places.flatMap((place) => placeProperties(place, filling, languagesOf(tenant))),
    ...(component.opens
      ? [
          {
            key: "definition.opens",
            label: t.arrange.onClick,
            group: "what",
            type: "choice",
            required: true,
            choices: [
              { value: "opens", label: t.arrange.openRecord },
              { value: "nothing", label: t.arrange.nothing },
            ],
          } satisfies Property,
        ]
      : []),
    ...(rail
      ? stepsProperties({ editor, placed, widget, information, define })
      : [
          guardProperty(editor, key, {
            place: { type: "widget" },
            property: "definition.guard",
            group: "which",
            label: t.arrange.onlyIf,
            object: widget.object,
            value: definition.guard,
            none: t.arrange.all,
            status:
              definition.guard && met !== null && total !== null
                ? t.arrange.met(met, total)
                : undefined,
          }),
        ]),
    ...(many ? listProperties(information, definition) : []),
    ...sizeProperty(editor, found),
    withinProperty(editor, key),
    ...whenProperty(editor, key, placed.guard),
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
    },
  ];
  const { placed: errors, others } = sorted({ ...missing, ...editor.errors }, properties);

  function onChange(name: string, value: Value) {
    const labels = renamed(widget.labels, name, value);
    if (labels) return update((one) => ({ ...one, labels }));
    const text = String(value ?? "");
    switch (name) {
      case "component": {
        const form = componentOf(data, text);
        const next = reshaped(definition, form, information, several);
        // There as soon as someone chooses this form, as for a new widget.
        return update((one) => ({ ...one, component: text, definition: next }));
      }
      case "definition.opens":
        return define({ opens: value === "opens" || undefined });
      case "definition.sort":
        return define({ sort: sortOf(text) });
      case "definition.limit":
        return define({ limit: value ?? undefined });
      case "within":
        return moveInto(editor, key, value);
      case "size":
        return resize(editor, key, value as WidgetSize);
      case "hide_when_empty":
        return change((one) => {
          delete one.hide_when_empty;
          if (value === "hide") one.hide_when_empty = true;
        });
      case STEPS:
        return define({
          steps:
            text === PER_GUARD
              ? { type: "guards", in_order: true, steps: [] }
              : { type: "choice", information: text },
        });
      case `${STEPS}.in_order`:
        if (definition.steps?.type !== "guards") return;
        return define({ steps: { ...definition.steps, in_order: value === true } });
    }
    const words = /^text (\w+) (\w+)$/.exec(name);
    if (words) {
      const [, place, of] = words as unknown as [string, string, string];
      const plug = definition.places?.[place]?.[0];
      if (plug?.type === "text") fill(place, [{ type: "text", labels: { ...plug.labels, [of]: text } }]);
      return;
    }
    if (name.startsWith(PLACES)) {
      const place = name.slice(PLACES.length);
      const before = definition.places?.[place]?.[0];
      if (before && codeOf(before) === text) return;
      fill(place, text ? [plugOf(text)] : []);
    }
  }
  function change(apply: (placed: PlacedWidget) => void) {
    const sections = edit(draft.sections, key, (element) => {
      if (element.type === "widget") apply(element.placed);
    });
    setDraft({ ...draft, sections });
  }

  return (
    <Grid
      subject={key}
      kind={[ownName(component.names), nodes && told(nodes)].filter(Boolean).join(" · ")}
      title={named(widget.labels) || t.arrange.newWidget}
      warning={
        uses.length > 0 && t.arrange.alsoOn(named(widget.labels), enumeration(uses))
      }
      groups={[
        { key: "general", label: t.objects.general },
        ...translations(tenant),
        ...(rail
          ? [{ key: "steps", label: t.arrange.steps }]
          : [
              { key: "what", label: t.arrange.what },
              { key: "which", label: t.arrange.which },
            ]),
        whenGroup(),
        { key: "position", label: t.arrange.position },
      ]}
      properties={properties}
      values={{
        ...nameValues(widget.labels),
        component: component.key,
        path: nodes ? told(nodes) : placed.path.join(" › "),
        ...placeValues(component, definition),
        "definition.opens": definition.opens ? "opens" : "nothing",
        "definition.sort": definition.sort ? codeOfSort(definition.sort) : "",
        "definition.limit": definition.limit ?? null,
        ...stepsValues(definition),
        size: placed.size,
        within: found.within ?? "",
        hide_when_empty: placed.hide_when_empty ? "hide" : "show",
      }}
      errors={errors}
      onChange={onChange}
      footer={
        <>
          <Others texts={others} />
          <Button
            primary
            onClick={() => {
              const wrong = Object.keys(problemsOf(widget, component, language)).length > 0;
              if (wrong) editor.tell();
              else editor.select(null);
            }}
          >
            {t.arrange.done}
          </Button>
          <Moves of={key} />
        </>
      }
    />
  );
}

const pathOnly = ({ object, path, from }: PlacedWidget & { object: string }) => ({
  object,
  path,
  ...(from && { from }),
});

interface Filling {
  component: WidgetComponent;
  information: WidgetInformation[];
  several: boolean;
  definition: WidgetDefinition;
  fill: (place: string, plugs: WidgetPlug[]) => void;
  editor: Editor;
}

/** Only what suits a place can go there. What is there already stays in sight. */
function choicesFor(place: WidgetPlace, { component, information, several }: Filling): Choice[] {
  const offered = plugsFor(place, information, component, several);
  return [
    ...offered.information
      .filter(({ archived }) => !archived)
      .map(({ key, labels }) => ({
        value: codeOf({ type: "information", key }),
        label: named(labels),
        group: t.arrange.information,
      })),
    ...(offered.counts
      ? [{ value: "count", label: t.arrange.count, group: t.arrange.calculations }]
      : []),
    ...offered.totals.map(({ calculation, of }) => ({
      value: `${calculation} ${of.key}`,
      label: t.arrange[calculation](named(of.labels)),
      group: t.arrange.calculations,
    })),
    ...(offered.text ? [{ value: "text", label: t.arrange.words }] : []),
  ];
}

const nameOfPlug = (plug: WidgetPlug, information: WidgetInformation[]) => {
  const key = plug.type === "information" ? plug.key : plug.type === "calculation" ? plug.of : "";
  const found = information.find((one) => one.key === key);
  return found ? named(found.labels) : (key ?? "");
};

function placeProperties(
  place: WidgetPlace,
  filling: Filling,
  languages: ReturnType<typeof languagesOf>,
): Property[] {
  const { definition, information, fill } = filling;
  const label = ownName(place.names);
  const plugs = definition.places?.[place.key] ?? [];
  const key = PLACES + place.key;
  const offered = choicesFor(place, filling);
  if (place.most > 1) {
    return [
      {
        key,
        label,
        group: "what",
        type: "custom",
        render: (control) => (
          <Several
            control={control}
            plugs={plugs}
            nameOf={(plug) => nameOfPlug(plug, information)}
            offered={plugs.length < place.most ? offered : []}
            onChange={(next) => fill(place.key, next)}
          />
        ),
      },
    ];
  }
  const [plug] = plugs;
  const gone = plug && !offered.some(({ value }) => value === codeOf(plug));
  const choices = [
    ...(place.least === 0 ? [{ value: "", label: t.arrange.nothing }] : []),
    ...(gone ? [{ value: codeOf(plug), label: nameOfPlug(plug, information) }] : []),
    ...offered,
  ];
  const [own, ...others] = languages;
  return [
    { key, label, group: "what", type: "choice", required: true, choices },
    ...(plug?.type === "text"
      ? [own, ...others].map(
          (language): Property => ({
            key: `text ${place.key} ${language}`,
            label: `${t.arrange.words}${language === own ? "" : ` · ${capital(languageName(language))}`}`,
            group: "what",
            type: "text",
            required: language === own,
          }),
        )
      : []),
  ];
}

function placeValues({ places }: WidgetComponent, definition: WidgetDefinition) {
  const values: Record<string, Value> = {};
  for (const { key, least } of places) {
    const plug = definition.places?.[key]?.[0];
    values[PLACES + key] = plug ? codeOf(plug) : least === 0 ? "" : null;
    if (plug?.type !== "text") continue;
    for (const [language, text] of Object.entries(plug.labels)) {
      values[`text ${key} ${language}`] = text;
    }
  }
  return values;
}

/** Several of them in a place, in an order that people choose. */
function Several({
  control,
  plugs,
  nameOf,
  offered,
  onChange,
}: {
  control: Control;
  plugs: WidgetPlug[];
  nameOf: (plug: WidgetPlug) => string;
  offered: Choice[];
  onChange: (plugs: WidgetPlug[]) => void;
}) {
  const { "aria-labelledby": label, ...tied } = control;
  const codes = plugs.map(codeOf);
  const left = offered.filter(({ value }) => !codes.includes(value));
  return (
    <div className="arrange-several">
      {plugs.length > 0 && (
        <ul aria-labelledby={label}>
          {plugs.map((plug, index) => (
            <li key={codeOf(plug)}>
              <span>{nameOf(plug)}</span>
              <Order
                name={nameOf(plug)}
                index={index}
                list={plugs}
                onChange={onChange}
              />
            </li>
          ))}
        </ul>
      )}
      {left.length > 0 && (
        <select
          {...tied}
          className="pg-input"
          value=""
          onChange={({ target }) => onChange([...plugs, plugOf(target.value)])}
        >
          <option value="">{t.arrange.addInformation}</option>
          {left.map(({ value, label: name }) => (
            <option key={value} value={value}>
              {name}
            </option>
          ))}
        </select>
      )}
    </div>
  );
}

/** Up, down and away, for a line of a list. */
function Order<T>({
  name,
  index,
  list,
  onChange,
}: {
  name: string;
  index: number;
  list: T[];
  onChange: (list: T[]) => void;
}) {
  const swap = (to: number) => {
    const next = list.toSpliced(index, 1);
    next.splice(to, 0, list[index]!);
    onChange(next);
  };
  const moves = [
    { to: index - 1, label: t.arrange.upThis(name), icon: "arrowUp" },
    { to: index + 1, label: t.arrange.downThis(name), icon: "arrowDown" },
  ] as const;
  return (
    <span className="arrange-order">
      {moves.map(({ to, label, icon }) => (
        <button
          key={icon}
          type="button"
          aria-label={label}
          aria-disabled={to < 0 || to >= list.length || undefined}
          onClick={() => to >= 0 && to < list.length && swap(to)}
        >
          <Icon name={icon} size={16} />
        </button>
      ))}
      <button
        type="button"
        aria-label={t.common.removeThis(name)}
        onClick={() => onChange(list.toSpliced(index, 1))}
      >
        ×
      </button>
    </span>
  );
}

type Sort = NonNullable<WidgetDefinition["sort"]>;

const codeOfSort = ({ information, descending }: Sort) => `${descending ? "-" : "+"}${information}`;
const sortOf = (code: string): Sort | undefined =>
  code ? { information: code.slice(1), descending: code.startsWith("-") } : undefined;

function listProperties(information: WidgetInformation[], definition: WidgetDefinition): Property[] {
  const orders = information
    .filter((one) => sortable(one) || one.key === definition.sort?.information)
    .flatMap(({ key, labels, kind }) => {
      const texts = t.arrange.orders[kind as keyof typeof t.arrange.orders] ?? t.arrange.orders.text;
      return texts.map((text, index) => ({
        value: codeOfSort({ information: key, descending: index === 1 }),
        label: text!(named(labels)),
      }));
    });
  return [
    {
      key: "definition.sort",
      label: t.arrange.sort,
      group: "which",
      type: "choice",
      required: true,
      choices: [{ value: "", label: t.arrange.usualOrder }, ...orders],
    },
    {
      key: "definition.limit",
      label: t.arrange.limit,
      group: "which",
      type: "number",
      help: t.arrange.limitHelp,
    },
  ];
}

/** One guard for each step, or the values of a list. */
function stepsProperties({
  editor,
  placed,
  widget,
  information,
  define,
}: {
  editor: Editor;
  placed: PlacedWidget;
  widget: WidgetState;
  information: WidgetInformation[];
  define: (more: { steps: WidgetDefinition["steps"] }) => void;
}): Property[] {
  const { steps } = widget.definition;
  const lists = information.filter(
    ({ kind, several, archived }) => !several && !archived && ["choice", "list"].includes(kind),
  );
  const from: Property = {
    key: STEPS,
    label: t.arrange.comeFrom,
    group: "steps",
    type: "choice",
    required: true,
    choices: [
      { value: PER_GUARD, label: t.arrange.perGuard },
      ...lists.map(({ key, labels }) => ({
        value: key,
        label: t.arrange.valuesOf(named(labels)),
      })),
    ],
  };
  if (steps?.type !== "guards") return [from];
  const set = (next: WidgetStep[]) => define({ steps: { ...steps, steps: next } });
  const { sections } = editor.draft;
  const tabs: Choice[] = [{ value: "", label: t.arrange.noTab }];
  each(sections, (key, { element }) => {
    if (element.type === "tab") tabs.push({ value: key, label: named(element.tab.labels) });
  });
  const { language } = editor;
  return [
    from,
    ...steps.steps.flatMap((step, index): Property[] => {
      const path = `${STEPS}.steps[${index}]`;
      const place = t.arrange.step(index + 1);
      return [
        {
          key: `${path}.labels`,
          label: place,
          group: "steps",
          type: "custom",
          render: (control) => (
            <div className="arrange-step">
              <input
                {...control}
                className="pg-input"
                value={step.labels[language] ?? ""}
                onChange={({ target }) =>
                  set(
                    steps.steps.with(index, {
                      ...step,
                      labels: { ...step.labels, [language]: target.value },
                    }),
                  )
                }
              />
              <Order name={place} index={index} list={steps.steps} onChange={set} />
            </div>
          ),
        },
        ...editor.languages.slice(1).map(
          (other): Property => ({
            key: `${path}.labels.${other}`,
            label: capital(languageName(other)),
            group: "steps",
            type: "custom",
            render: (control) => (
              <input
                {...control}
                className="pg-input"
                value={step.labels[other] ?? ""}
                onChange={({ target }) =>
                  set(
                    steps.steps.with(index, {
                      ...step,
                      labels: { ...step.labels, [other]: target.value },
                    }),
                  )
                }
              />
            ),
          }),
        ),
        guardProperty(editor, placed.key, {
          place: { type: "step", step: step.key },
          property: `${path}.guard`,
          group: "steps",
          label: t.arrange.doneIf,
          object: widget.object,
          value: step.guard || undefined,
          none: t.objects.choose,
        }),
        ...(tabs.length > 1
          ? [
              {
                key: `tabs.${step.key}`,
                label: t.arrange.opensTab,
                group: "steps",
                type: "custom",
                render: (control) => (
                  <select
                    {...control}
                    className="pg-input"
                    value={placed.tabs?.[step.key] ?? ""}
                    onChange={({ target }) => {
                      const next = edit(sections, placed.key, (element) => {
                        if (element.type !== "widget") return;
                        const { [step.key]: _, ...others } = element.placed.tabs ?? {};
                        element.placed.tabs = {
                          ...others,
                          ...(target.value && { [step.key]: target.value }),
                        };
                      });
                      editor.setDraft({ ...editor.draft, sections: next });
                    }}
                  >
                    {tabs.map(({ value, label }) => (
                      <option key={value} value={value}>
                        {label}
                      </option>
                    ))}
                  </select>
                ),
              } satisfies Property,
            ]
          : []),
      ];
    }),
    ...(steps.steps.length < MAX_STEPS
      ? [
          {
            key: "add_step",
            label: t.arrange.addStep,
            group: "steps",
            type: "custom",
            render: ({ id }) => (
              <Button id={id} onClick={() => set([...steps.steps, newStep(steps.steps)])}>
                <Icon name="plus" size={16} /> {t.arrange.addStep}
              </Button>
            ),
          } satisfies Property,
        ]
      : []),
    {
      key: `${STEPS}.in_order`,
      label: t.arrange.inOrder,
      group: "steps",
      type: "boolean",
      required: true,
      help: t.arrange.inOrderHelp,
    },
  ];
}

function newStep(steps: WidgetStep[]): WidgetStep {
  let n = steps.length + 1;
  while (steps.some(({ key }) => key === `step_${n}`)) n++;
  return { key: `step_${n}`, labels: {}, guard: "" };
}

function stepsValues({ steps }: WidgetDefinition): Record<string, Value> {
  if (!steps) return {};
  if (steps.type === "choice") return { [STEPS]: steps.information };
  return { [STEPS]: PER_GUARD, [`${STEPS}.in_order`]: steps.in_order };
}


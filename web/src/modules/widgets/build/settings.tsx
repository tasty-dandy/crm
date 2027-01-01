/** What a widget is and shows, as properties of a grid. The server tells what suits each form. */
import type { BusinessEvent } from "../../../api/types/BusinessEvent.ts";
import type { GuardDetail } from "../../../api/types/GuardDetail.ts";
import type { Language } from "../../../api/types/Language.ts";
import type { WidgetButton } from "../../../api/types/WidgetButton.ts";
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import type { WidgetDefinition } from "../../../api/types/WidgetDefinition.ts";
import type { WidgetInformation } from "../../../api/types/WidgetInformation.ts";
import type { WidgetPlace } from "../../../api/types/WidgetPlace.ts";
import type { WidgetPlug } from "../../../api/types/WidgetPlug.ts";
import type { WidgetStep } from "../../../api/types/WidgetStep.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { capital, languageName } from "../../../i18n/words.ts";
import type { Choice, Property, Value } from "../../../property-grid/index.ts";
import { Button } from "../../../ui/controls.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import {
  canAdd,
  codeOf,
  type GuardPlace,
  MAX_STEPS,
  needsOne,
  plugOf,
  plugsFor,
  ordersOf,
  type Settings,
  sortable,
  withGuard,
} from "../definition.ts";
import { formInReach } from "../arrange/editor.ts";
import type { Columns } from "../Arranging.tsx";
import { Order, Several } from "../Several.tsx";
import { targetOf } from "../../buttons/effect.ts";
import { guardProperty } from "../../guards/guardProperty.tsx";
import { nameValues, renamed } from "../../schemas/objects/Grid.tsx";

const PLACES = "definition.places.";
const STEPS = "definition.steps";
const BUTTON = "definition.button.";
const ADDS = "definition.adds";
const PER_GUARD = "guards";

export interface Filling {
  settings: Settings;
  component: WidgetComponent;
  /** Of its object. */
  information: WidgetInformation[];
  /** Whether it shows several records where it is placed. */
  several: boolean;
  /** Those of the company, the main one first. */
  languages: Language[];
  guards: GuardDetail[];
  /** Those that a button of this object can send, by key of module. */
  events: { module: string; events: BusinessEvent[] }[];
  readOnly: boolean;
  /** « 1 sur 2. », for its guard. */
  met: string | undefined;
  change: (settings: Settings) => void;
  /** Where a guard made on the way leads back, and its name. */
  back: string;
  from: string;
  /** Goes to the page of a guard, which leads back to this place. */
  toGuard: (path: string, place: GuardPlace) => void;
}

/** Its form, among those that suit its object and the screen it goes to, if there is one. */
export function formProperty(
  data: Parameters<typeof formInReach>[0] & { components: WidgetComponent[] },
  { component, several, readOnly }: Filling,
  object: string,
): Property {
  return {
    key: "component",
    label: t.arrange.form,
    group: "general",
    type: "choice",
    ...(component.form && { help: t.forms.changeCode }),
    required: true,
    readOnly,
    choices: data.components
      .filter(
        (one) =>
          one.key === component.key ||
          (!(several && needsOne(one)) && formInReach(data, one, object)),
      )
      .map((one) => {
        const module = data.modules.find(({ key }) => key === one.form?.module);
        return {
          value: one.key,
          label: named(one.names),
          // Those of the company come under their module.
          ...(module && { group: named(module.labels) }),
        };
      }),
  };
}

/** The same settings with another definition. What is `undefined` goes. */
function defined(settings: Settings, more: { [key in keyof WidgetDefinition]?: unknown }): Settings {
  const next = { ...settings.definition, ...more };
  const kept = Object.entries(next).filter(([, value]) => value !== undefined);
  return { ...settings, definition: Object.fromEntries(kept) as WidgetDefinition };
}

const filled = (settings: Settings, place: string, plugs: WidgetPlug[]) =>
  defined(settings, { places: { ...settings.definition.places, [place]: plugs } });

export const withButton = (settings: Settings, button: WidgetButton): Settings =>
  defined(settings, { button });

const nameOfGuard = (guards: GuardDetail[], key: string) => {
  const found = guards.find((one) => one.key === key);
  return found ? named(found.labels) : key;
};

export function definitionGroups({ component }: Filling) {
  if (component.reading === "button") return [{ key: "button", label: t.buttons.does }];
  return component.reading === "steps"
    ? [{ key: "steps", label: t.arrange.steps }]
    : [{ key: "what", label: t.arrange.what }];
}

/** Those about its records are in the group « Données ». */
export function definitionProperties(filling: Filling): Property[] {
  const { component, settings, readOnly } = filling;
  const { definition } = settings;
  if (component.reading === "button") {
    const properties = buttonProperties(filling);
    return readOnly ? properties.flatMap(shown) : properties;
  }
  const rail = component.reading === "steps";
  const properties: Property[] = [
    ...(rail
      ? []
      : [
          guardOf(filling, { type: "widget" }, {
            property: "definition.guard",
            group: "data",
            label: t.arrange.onlyIf,
            value: definition.guard,
            none: t.arrange.all,
            status: filling.met,
          }),
        ]),
    ...(component.reading === "many" ? listProperties(filling) : []),
    ...component.places.flatMap((place) => placeProperties(place, filling)),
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
    ...addsProperties(filling),
    ...(rail ? stepsProperties(filling) : []),
  ];
  return readOnly ? properties.flatMap(shown) : properties;
}

/** The button that makes one more record, for the objects of the modules of the company. */
function addsProperties({ component, settings, languages }: Filling): Property[] {
  if (!canAdd(component, settings.object)) return [];
  return [
    {
      key: ADDS,
      label: t.arrange.adds,
      group: "what",
      type: "boolean",
      required: true,
      help: t.arrange.addsHelp,
    },
    ...(settings.definition.adds
      ? languages.map(
          (language, index): Property => ({
            key: `${ADDS}.labels.${language}`,
            label: index === 0 ? t.arrange.addsText : capital(languageName(language)),
            group: "what",
            type: "text",
            required: index === 0,
            ...(index === 0 && { help: t.arrange.addsExample }),
          }),
        )
      : []),
  ];
}

/** Told as a text when it has an input of its own. Its value is there for that. */
function shown(property: Property): Property[] {
  if (property.key === "add_step") return [];
  if (property.type === "check") return [property];
  if (property.type !== "custom") {
    const { help: _, ...rest } = property;
    return [{ ...rest, readOnly: true }];
  }
  const { key, label, group } = property;
  return [{ key, label, group, type: "text", readOnly: true }];
}

function guardOf(
  { settings, guards, back, from, change, toGuard }: Filling,
  place: GuardPlace,
  options: Omit<Parameters<typeof guardProperty>[1], "object">,
): Property {
  const source = {
    guards,
    back,
    from,
    onChange: (guard: string | null) => change(withGuard(settings, place, guard)),
    onLeave: (path: string) => toGuard(path, place),
  };
  return guardProperty(source, { ...options, object: settings.object });
}

export function definitionValues(filling: Filling): Record<string, Value> {
  const { component, information, settings, guards, languages } = filling;
  const { places, guard, opens, adds, sort, limit, steps, button } = settings.definition;
  if (component.reading === "button" && button) {
    return {
      [`${BUTTON}event`]: button.event || null,
      [`${BUTTON}guard`]: button.guard
        ? nameOfGuard(guards, button.guard)
        : t.buttons.noCondition,
      ...nameValues(button.otherwise ?? {}, `${BUTTON}otherwise.`),
    };
  }
  const values: Record<string, Value> = {
    "definition.guard": guard ? nameOfGuard(guards, guard) : t.arrange.all,
    "definition.opens": opens ? "opens" : "nothing",
    [ADDS]: Boolean(adds),
    ...nameValues(adds?.labels ?? {}, `${ADDS}.labels.`),
    [SORT]: sort?.information ?? "",
    [DIRECTION]: sort?.descending ? "descending" : "ascending",
    "definition.limit": limit ?? null,
  };
  for (const { key, least, most } of component.places) {
    const plugs = places?.[key] ?? [];
    const [plug] = plugs;
    if (most > 1) {
      values[PLACES + key] = plugs.map((one) => nameOfPlug(one, information)).join(", ");
      continue;
    }
    values[PLACES + key] = plug ? codeOf(plug) : least === 0 ? "" : null;
    if (plug?.type !== "text") continue;
    for (const [language, text] of Object.entries(plug.labels)) {
      values[`text ${key} ${language}`] = text;
    }
  }
  if (steps?.type === "choice") values[STEPS] = steps.information;
  if (steps?.type === "guards") {
    values[STEPS] = PER_GUARD;
    values[`${STEPS}.in_order`] = steps.in_order;
    steps.steps.forEach((step, index) => {
      const path = `${STEPS}.steps[${index}]`;
      const [own, ...others] = languages;
      values[`${path}.labels`] = step.labels[own!] ?? named(step.labels);
      for (const other of others) values[`${path}.labels.${other}`] = step.labels[other] ?? "";
      values[`${path}.guard`] = nameOfGuard(guards, step.guard);
    });
  }
  return values;
}

/** The settings once a property is changed. */
export function redefined(settings: Settings, name: string, value: Value): Settings {
  const { places, sort, steps, button, adds } = settings.definition;
  const text = String(value ?? "");
  if (button && name === `${BUTTON}event`) {
    // Nothing of what the other one was given means anything.
    const { values: _, ...rest } = button;
    return withButton(settings, { ...rest, event: text });
  }
  const otherwise = button && renamed(button.otherwise ?? {}, name, value, `${BUTTON}otherwise.`);
  if (otherwise) return withButton(settings, { ...button, otherwise });
  const labels = adds && renamed(adds.labels, name, value, `${ADDS}.labels.`);
  if (labels) return defined(settings, { adds: { labels } });
  switch (name) {
    case ADDS:
      return defined(settings, { adds: value === true ? { labels: {} } : undefined });
    case "definition.opens":
      return defined(settings, { opens: value === "opens" || undefined });
    case SORT:
      // Another column starts in its first direction.
      return defined(settings, {
        sort: text ? { information: text, descending: false } : undefined,
      });
    case DIRECTION:
      return sort
        ? defined(settings, { sort: { ...sort, descending: text === "descending" } })
        : settings;
    case "definition.limit":
      return defined(settings, { limit: value ?? undefined });
    case STEPS:
      return defined(settings, {
        steps:
          text === PER_GUARD
            ? { type: "guards", in_order: true, steps: [] }
            : { type: "choice", information: text },
      });
    case `${STEPS}.in_order`:
      if (steps?.type !== "guards") return settings;
      return defined(settings, { steps: { ...steps, in_order: value === true } });
  }
  const words = /^text (\w+) (\w+)$/.exec(name);
  if (words) {
    const [, place, language] = words as unknown as [string, string, string];
    const plug = places?.[place]?.[0];
    if (plug?.type !== "text") return settings;
    return filled(settings, place, [
      { type: "text", labels: { ...plug.labels, [language]: text } },
    ]);
  }
  if (!name.startsWith(PLACES)) return settings;
  const place = name.slice(PLACES.length);
  const before = places?.[place]?.[0];
  if (before && codeOf(before) === text) return settings;
  return filled(settings, place, text ? [plugOf(text)] : []);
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

function nameOfPlug(plug: WidgetPlug, information: WidgetInformation[]): string {
  if (plug.type === "text") return named(plug.labels);
  const key = plug.type === "information" ? plug.key : (plug.of ?? "");
  const found = information.find((one) => one.key === key);
  const name = found ? named(found.labels) : key;
  if (plug.type === "information") return name;
  return plug.calculation === "count" ? t.arrange.count : t.arrange[plug.calculation](name);
}

/** The place that holds several things, if the form has one, to arrange it where it is seen. */
export function columnsOf(filling: Filling): Columns | null {
  const { component, settings, information, change } = filling;
  const place = component.places.find(({ most }) => most > 1);
  if (!place) return null;
  const plugs = settings.definition.places?.[place.key] ?? [];
  const list = plugs.map((plug) => ({ code: codeOf(plug), name: nameOfPlug(plug, information) }));
  const offered = choicesFor(place, filling).map(({ value, label }) => ({ code: value, name: label }));
  // What is no longer offered stays until someone unchecks it.
  const gone = list.filter(({ code }) => !offered.some((one) => one.code === code));
  return {
    name: named(place.names),
    list,
    offered: [...gone, ...offered],
    most: place.most,
    onChange: (codes) =>
      change(
        filled(
          settings,
          place.key,
          codes.map((code) => plugs.find((plug) => codeOf(plug) === code) ?? plugOf(code)),
        ),
      ),
  };
}

function placeProperties(place: WidgetPlace, filling: Filling): Property[] {
  const { settings, information, languages, change } = filling;
  const { definition } = settings;
  const label = named(place.names);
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
            list={plugs}
            codeOf={codeOf}
            nameOf={(plug) => nameOfPlug(plug, information)}
            add={t.arrange.addInformation}
            offered={plugs.length < place.most ? offered : []}
            onAdd={(code) => change(filled(settings, place.key, [...plugs, plugOf(code)]))}
            onChange={(next) => change(filled(settings, place.key, next))}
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
    return [
    { key, label, group: "what", type: "choice", required: true, choices },
    ...(plug?.type === "text"
      ? languages.map(
          (language, index): Property => ({
            key: `text ${place.key} ${language}`,
            label: `${t.arrange.words}${index === 0 ? "" : ` · ${capital(languageName(language))}`}`,
            group: "what",
            type: "text",
            required: index === 0,
          }),
        )
      : []),
  ];
}

const SORT = "definition.sort";
/** On the server it is a part of the order. */
const DIRECTION = "definition.sort.descending";

/** What a list follows when nothing is chosen. The same on the server. */
function usualOrder(component: WidgetComponent, all: WidgetInformation[], definition: WidgetDefinition) {
  const plug = component.sorted && definition.places?.[component.sorted.place]?.[0];
  const key = plug?.type === "information" ? plug.key : undefined;
  return all.find((one) => one.key === key) ?? all[0];
}

function listProperties({ information, component, settings }: Filling): Property[] {
  const { sort } = settings.definition;
  const columns = information.filter((one) => sortable(one) || one.key === sort?.information);
  const chosen = columns.find(({ key }) => key === sort?.information);
  const usual = usualOrder(component, information, settings.definition);
  return [
    {
      key: SORT,
      label: t.arrange.sort,
      group: "data",
      type: "choice",
      required: true,
      choices: [
        { value: "", label: t.arrange.usualOrder },
        ...columns.map(({ key, labels }) => ({ value: key, label: named(labels) })),
      ],
      ...(!sort && usual && { help: t.arrange.usualOrderHelp(named(usual.labels)) }),
    },
    ...(sort
      ? [
          {
            key: DIRECTION,
            label: t.arrange.direction,
            group: "data",
            type: "choice",
            required: true,
            choices: ordersOf(chosen?.kind).map((text, index) => ({
              value: index === 0 ? "ascending" : "descending",
              label: capital(text),
            })),
          } satisfies Property,
        ]
      : []),
    {
      key: "definition.limit",
      label: t.arrange.limit,
      group: "data",
      type: "number",
      help: t.arrange.limitHelp,
    },
  ];
}

/** What it sends, and when. The rest needs more room: it is in the middle. */
function buttonProperties(filling: Filling): Property[] {
  const { settings, events, languages, readOnly } = filling;
  const { event = "", guard } = settings.definition.button ?? {};
  const texts = t.buttons;
  const choices = events.flatMap(({ module, events }) =>
    events.map((one) => ({ value: targetOf(one), label: named(one.labels), group: module })),
  );
  const known = !event || choices.some(({ value }) => value === event);
  return [
    {
      key: `${BUTTON}event`,
      label: texts.event,
      group: "button",
      type: "choice",
      required: true,
      ...(choices.length === 0 && !readOnly && { help: texts.noEvent }),
      choices: known ? choices : [...choices, { value: event, label: event, withdrawn: true }],
    },
    guardOf(filling, { type: "button" }, {
      property: `${BUTTON}guard`,
      group: "button",
      label: texts.condition,
      value: guard,
      none: texts.noCondition,
      status: filling.met,
    }),
    ...(guard
      ? languages.map(
          (language, index): Property => ({
            key: `${BUTTON}otherwise.${language}`,
            label: index === 0 ? texts.otherwise : capital(languageName(language)),
            group: "button",
            type: "text",
            required: index === 0,
            ...(index === 0 && { help: texts.otherwiseHelp }),
          }),
        )
      : []),
  ];
}

/** One guard for each step, or the values of a list. */
function stepsProperties(filling: Filling): Property[] {
  const { settings, information, languages, change } = filling;
  const { steps } = settings.definition;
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
  const set = (next: WidgetStep[]) => change(defined(settings, { steps: { ...steps, steps: next } }));
  const [language, ...others] = languages as [Language, ...Language[]];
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
        ...others.map(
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
        guardOf(filling, { type: "step", step: step.key }, {
          property: `${path}.guard`,
          group: "steps",
          label: t.arrange.doneIf,
          value: step.guard || undefined,
          none: t.objects.choose,
        }),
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

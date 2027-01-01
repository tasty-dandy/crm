/**
 * What a widget is and shows, as properties of a grid. The server tells them all, and a program is
 * asked for the same: here are only those that are not a mere input.
 */
import type { ActionForm } from "../../../api/types/ActionForm.ts";
import type { GuardDetail } from "../../../api/types/GuardDetail.ts";
import type { Language } from "../../../api/types/Language.ts";
import type { Parameter } from "../../../api/types/Parameter.ts";
import type { WidgetButton } from "../../../api/types/WidgetButton.ts";
import type { WidgetComponent } from "../../../api/types/WidgetComponent.ts";
import type { WidgetDefinition } from "../../../api/types/WidgetDefinition.ts";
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
  codeOf,
  type GuardPlace,
  MAX_STEPS,
  needsOne,
  plugOf,
  type Settings,
  withGuard,
} from "../definition.ts";
import { formInReach } from "../arrange/editor.ts";
import type { Columns } from "../Arranging.tsx";
import { Order, Several } from "../Several.tsx";
import { guardProperty } from "../../guards/guardProperty.tsx";
import { nameValues, renamed } from "../../schemas/objects/Grid.tsx";
import { groupsIn, propertyOf } from "../../schemas/objects/parameters.ts";

const PLACES = "definition.places.";
const STEPS = "definition.steps";
const BUTTON = "definition.button.";
const ADDS = "definition.adds";
const PER_GUARD = "guards";
const SORT = "definition.sort";
/** On the server it is a part of the order. */
const DIRECTION = "definition.sort.descending";
/** Told in the middle, where there is more room. */
const APART = ["values.", "confirm", "question", "roles."].map((key) => BUTTON + key);
const GROUPS = ["data", "what", "steps", "button"];

export interface Filling {
  settings: Settings;
  component: WidgetComponent;
  /** What its settings are, as the server tells it. None until it does. */
  form: ActionForm | undefined;
  /** Whether it shows several records where it is placed. */
  several: boolean;
  /** Those of the company, the main one first. */
  languages: Language[];
  guards: GuardDetail[];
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

const asked = ({ form }: Filling, key: string) =>
  form?.parameters.find((one) => one.key === key);

/** Its form, among those that suit its object and the screen it goes to, if there is one. */
export function formProperty(
  data: Parameters<typeof formInReach>[0] & { components: WidgetComponent[] },
  filling: Filling,
  object: string,
): Property[] {
  const { component, several, readOnly } = filling;
  const parameter = asked(filling, "component");
  if (!parameter) return [];
  const goes = (key: string) => {
    if (key === component.key) return true;
    const one = data.components.find((one) => one.key === key);
    return one && !(several && needsOne(one)) && formInReach(data, one, object);
  };
  const choices = parameter.choices.filter(({ value }) => goes(value));
  return [propertyOf({ ...parameter, choices }, readOnly, component.key)];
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

/** Those that it has properties in. */
export const definitionGroups = ({ form }: Filling) =>
  form ? GROUPS.flatMap((key) => groupsIn(form, key)) : [];

export function definitionProperties(filling: Filling): Property[] {
  const { form, readOnly } = filling;
  const values = definitionValues(filling);
  const properties = (form?.parameters ?? [])
    .filter(({ key }) => key.startsWith("definition."))
    .filter(({ key }) => !APART.some((one) => key.startsWith(one)))
    .flatMap((one) => propertiesOf(one, filling, values[one.key] ?? null));
  return readOnly ? properties.flatMap(shown) : properties;
}

function propertiesOf(one: Parameter, filling: Filling, value: Value): Property[] {
  const { component, settings, met } = filling;
  const { definition } = settings;
  const { key, group } = one;
  const about = { property: key, group, label: named(one.names), status: met };
  switch (key) {
    case "definition.guard":
      return [
        guardOf(filling, { type: "widget" }, {
          ...about,
          value: definition.guard,
          none: t.arrange.all,
        }),
      ];
    case `${BUTTON}guard`:
      return [
        guardOf(filling, { type: "button" }, {
          ...about,
          value: definition.button?.guard,
          none: t.buttons.noCondition,
        }),
      ];
    case STEPS:
      return [choiceOf(one, value), ...stepsProperties(one, filling)];
  }
  const place = component.places.find((place) => PLACES + place.key === key);
  if (place && place.most > 1) return [severalProperty(one, place, filling)];
  return [choiceOf(place ? { ...one, choices: suited(one, filling) } : one, value)];
}

/** An input, which tells what choosing nothing means when it is a list. */
function choiceOf(one: Parameter, value: Value): Property {
  const property = propertyOf(one, false, value);
  if (property.type !== "choice") return property;
  const gone = value !== null && !property.choices.some((choice) => choice.value === value);
  return {
    ...property,
    // It always has one.
    ...(one.key === DIRECTION && { required: true }),
    none: one.key === SORT ? t.arrange.usualOrder : t.arrange.nothing,
    ...(gone && {
      choices: [...property.choices, { value: String(value), label: String(value), withdrawn: true }],
    }),
  };
}

/** Where it shows several records, it does not read one of them. */
const suited = ({ choices }: Parameter, { component, several }: Filling) =>
  choices.filter(
    ({ value }) => !(several && component.reading === "one" && value.startsWith("information ")),
  );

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
  const { component, settings, guards, languages } = filling;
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
    [SORT]: sort?.information ?? null,
    [DIRECTION]: sort?.descending ? "descending" : "ascending",
    "definition.limit": limit ?? null,
  };
  for (const { key, most } of component.places) {
    const plugs = places?.[key] ?? [];
    const [plug] = plugs;
    if (most > 1) {
      values[PLACES + key] = plugs
        .map((one) => nameOfPlug(one, asked(filling, PLACES + key)))
        .join(", ");
      continue;
    }
    values[PLACES + key] = plug ? codeOf(plug) : null;
    if (plug?.type !== "text") continue;
    for (const [language, text] of Object.entries(plug.labels)) {
      values[`${PLACES}${key}.labels.${language}`] = text;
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
  const words = /^definition\.places\.(\w+)\.labels\.(\w+)$/.exec(name);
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

/** As it is called among what goes there. */
function nameOfPlug(plug: WidgetPlug, place: Parameter | undefined): string {
  if (plug.type === "text") return named(plug.labels);
  const code = codeOf(plug);
  const choice = place?.choices.find(({ value }) => value === code);
  return choice ? named(choice.names) : code;
}

const choicesFor = (one: Parameter, filling: Filling): Choice[] =>
  suited(one, filling).map(({ value, names, group }) => ({
    value,
    label: named(names),
    ...(group && { group: named(group) }),
  }));

/** The place that holds several things, if the form has one, to arrange it where it is seen. */
export function columnsOf(filling: Filling): Columns | null {
  const { component, settings, change } = filling;
  const place = component.places.find(({ most }) => most > 1);
  const parameter = place && asked(filling, PLACES + place.key);
  if (!parameter) return null;
  const plugs = settings.definition.places?.[place.key] ?? [];
  const list = plugs.map((plug) => ({ code: codeOf(plug), name: nameOfPlug(plug, parameter) }));
  const offered = choicesFor(parameter, filling).map(({ value, label }) => ({ code: value, name: label }));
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

function severalProperty(one: Parameter, place: WidgetPlace, filling: Filling): Property {
  const { settings, change } = filling;
  const plugs = settings.definition.places?.[place.key] ?? [];
  return {
    key: one.key,
    label: named(one.names),
    group: one.group,
    type: "custom",
    render: (control) => (
      <Several
        control={control}
        list={plugs}
        codeOf={codeOf}
        nameOf={(plug) => nameOfPlug(plug, one)}
        add={t.arrange.addInformation}
        offered={plugs.length < place.most ? choicesFor(one, filling) : []}
        onAdd={(code) => change(filled(settings, place.key, [...plugs, plugOf(code)]))}
        onChange={(next) => change(filled(settings, place.key, next))}
      />
    ),
  };
}

/** Each step has its guard. They are in one list on the server. */
function stepsProperties({ group }: Parameter, filling: Filling): Property[] {
  const { settings, languages, change } = filling;
  const { steps } = settings.definition;
  if (steps?.type !== "guards") return [];
  const set = (next: WidgetStep[]) => change(defined(settings, { steps: { ...steps, steps: next } }));
  const [language, ...others] = languages as [Language, ...Language[]];
  return [
    ...steps.steps.flatMap((step, index): Property[] => {
      const path = `${STEPS}.steps[${index}]`;
      const place = t.arrange.step(index + 1);
      return [
        {
          key: `${path}.labels`,
          label: place,
          group,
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
            group,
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
          group,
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
            group,
            type: "custom",
            render: ({ id }) => (
              <Button id={id} onClick={() => set([...steps.steps, newStep(steps.steps)])}>
                <Icon name="plus" size={16} /> {t.arrange.addStep}
              </Button>
            ),
          } satisfies Property,
        ]
      : []),
  ];
}

function newStep(steps: WidgetStep[]): WidgetStep {
  let n = steps.length + 1;
  while (steps.some(({ key }) => key === `step_${n}`)) n++;
  return { key: `step_${n}`, labels: {}, guard: "" };
}

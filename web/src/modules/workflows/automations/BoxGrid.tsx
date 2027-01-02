/** On the right of an automation: one of its boxes, or the one being added. */
import { type ReactNode, useState } from "react";
import type { AutomationBox } from "../../../api/types/AutomationBox.ts";
import type { PresetFill } from "../../../api/types/PresetFill.ts";
import type { ServiceField } from "../../../api/types/ServiceField.ts";
import type { WorkflowEvent } from "../../../api/types/WorkflowEvent.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import type { Property } from "../../../property-grid/index.ts";
import { Button } from "../../../ui/controls.tsx";
import type { GuardSubject } from "../../guards/GuardChoice.tsx";
import { Grid } from "../../schemas/objects/Grid.tsx";
import { offersOf } from "../../services/offers.ts";
import type { Building } from "../../widgets/arrange/queries.ts";
import { FieldFill } from "../ActionFields.tsx";
import { countedBy, CREATE, datesOf, FOLLOWED, insertablesOf, isMissing, isOutside, SEND, sourcesOf } from "../actions.ts";
import type { DraftStart } from "../draft.ts";
import { actionPart } from "../grids.tsx";
import { usePersonFields, useRelations, useServiceFields } from "../queries.ts";
import type { Sendable } from "../sending.ts";
import { changedBox, freeOutcome, type Outcome, unsureOf } from "./graph.ts";
import { NOWHERE, waysPart } from "./parts.ts";
import { servicesOf } from "./queries.ts";
import type { Startable } from "./starting.ts";
import { actionOf, boxText, type Names, placesFor, providerText, serviceName } from "./words.ts";

const AFTER = "after";

/** Which service, and what it comes after. */
export function NewBox({
  names,
  module,
  onAdd,
  onClose,
}: {
  names: Names;
  module: string;
  onAdd: (service: string, after: { box: string; outcome: Outcome } | null) => void;
  onClose: () => void;
}) {
  const texts = t.automations;
  const { boxes, offers } = names;
  const free = boxes.flatMap((box) =>
    (["succeeded", "failed", "started"] as const)
      .filter((outcome) => !box[outcome])
      .map((outcome) => ({
        value: `${box.key}.${outcome}`,
        box: box.key,
        outcome,
        label: texts.goes(boxText(names, box.key), texts.outcomes[outcome]),
      })),
  );
  // After the last one, unless it already leads everywhere.
  const last = boxes.at(-1);
  const usual = last && freeOutcome(last);
  const [after, setAfter] = useState(usual ? `${last.key}.${usual}` : NOWHERE);
  const isFirst = boxes.length === 0;
  return (
    <Grid
      subject="new box"
      title={texts.newBox}
      groups={[
        ...(isFirst ? [] : [{ key: "general", label: t.objects.general }]),
        {
          key: "services",
          label: texts.chooseService,
          rows: {
            items: offersOf(offers, module).map(({ name }) => ({
              key: name,
              label: serviceName(names, name),
              detail: providerText(names, name),
            })),
            empty: "",
            onOpen: (service) => onAdd(service, free.find(({ value }) => value === after) ?? null),
          },
        },
      ]}
      properties={
        isFirst
          ? []
          : [
              {
                key: AFTER,
                label: texts.after,
                group: "general",
                type: "choice",
                required: true,
                choices: [
                  ...free.map(({ value, label }) => ({ value, label })),
                  { value: NOWHERE, label: texts.afterNothing },
                ],
              },
            ]
      }
      values={{ [AFTER]: after }}
      onChange={(_key, value) => setAfter(String(value ?? NOWHERE))}
      footer={<Button onClick={onClose}>{t.common.cancel}</Button>}
    />
  );
}

/** A box: its service, what it is given, and what comes next. */
export function BoxGrid({
  common,
  names,
  box,
  module,
  object,
  starts,
  events,
  possible,
  sendable,
  startable,
  guards,
  readOnly,
  told,
  problem,
  onChange,
  onLeave,
  footer,
}: {
  common: Pick<Parameters<typeof Grid>[0], "form" | "lock" | "done" | "onSubmit">;
  names: Names;
  box: AutomationBox;
  /** Key of the module of the automation. */
  module: string;
  /** Type of the records that it is about. */
  object: string;
  starts: DraftStart[];
  events: WorkflowEvent[];
  /** Types of records that it can make. */
  possible: string[];
  /** Events that it can send. */
  sendable: Sendable[];
  /** Automations that it can start. */
  startable: Startable[];
  guards: { guards: Building["guards"]; back: string; from: string; also: GuardSubject[] };
  readOnly: boolean;
  told: (properties: Property[]) => { placed: Record<string, string>; others: string[] };
  /** Why the server refuses something, by its whole path. */
  problem: (field: string) => string | null;
  onChange: (boxes: AutomationBox[]) => void;
  /** Goes to the page of a guard, for a case of this field. */
  onLeave: (path: string, field: string, rank: number) => void;
  footer: (others: string[]) => ReactNode;
}) {
  const texts = t.automations;
  const { boxes, objects, offers } = names;
  const { service, context } = box;
  const rank = boxes.indexOf(box);
  const at = `definition.boxes[${rank}]`;
  const from = servicesOf(module);
  const sends = service === SEND;
  /** All that a service has to know first is chosen. */
  const isReady = (offers.find(({ name }) => name === service)?.context ?? []).every(
    (key) => context[key],
  );
  const relations = useRelations(object, true);
  const person = usePersonFields();
  const places = placesFor(
    names,
    box,
    object,
    relations.data ?? [],
    starts,
    events,
    person.data,
  );
  const reachable = [
    // The fields of an event are told with it.
    ...new Set(places.filter(({ fields }) => !fields).map((place) => place.object)),
  ];
  const [own] = useServiceFields(service, [context as Record<string, string>], isReady, from);
  const contexts = reachable.map((one) => ({ object: one }));
  const there = useServiceFields(CREATE, contexts, isReady, from);
  const loading = !relations.data || own!.isPending || there.some(({ isPending }) => isPending);
  const known = Object.fromEntries(reachable.map((one, place) => [one, there[place]!.data ?? []]));
  const insertables = insertablesOf(places, known, null, objects);
  const set = (more: Partial<Pick<AutomationBox, "context" | "values" | "find_first">>) =>
    onChange(changedBox(boxes, box.key, more));

  const part = actionPart({
    action: actionOf(box),
    at,
    objects,
    possible,
    // An event always leaves from the record of the automation.
    ...(!sends && { about: reachable }),
    events: sendable,
    automations: startable,
    guards: { ...guards, onLeave: () => {} },
    object,
    service: serviceName(names, service),
    readOnly,
  });
  // The title says its service, and nothing makes a box conditional. The help is about steps,
  // but that of an event.
  const settings = part.properties
    .filter(({ key }) => key !== `${at}.service` && key !== `${at}.guard`)
    .map((property): Property => {
      if ([`${at}.context.event`, `${at}.find_first`].includes(property.key)) return property;
      const { help: _, ...rest } = property;
      return rest;
    });
  const ways = waysPart(names, box, at, readOnly);
  const isFollowed = ({ key }: ServiceField) => {
    const fill = box.values[key];
    return sends && key === "record" && fill?.mode === "link" && fill.source === FOLLOWED;
  };
  const all = (isReady && !loading && own!.data) || [];
  // Nobody chooses the record that an event leaves from.
  const fields = all.filter((field) => !isFollowed(field));
  const setFill = (field: string, fill: PresetFill | null) => {
    const { [field]: _, ...others } = box.values;
    set({ values: fill ? { ...others, [field]: fill } : others });
  };
  const leftEmpty = sends ? t.buttons.leftEmpty : texts.leftEmpty;
  const empty = isOutside(service) ? texts.leftOut : leftEmpty;
  const fills = fields.map((field): Property => {
    const path = `${at}.values.${field.key}`;
    return {
      key: path,
      label: named(field.labels),
      group: "fields",
      type: "custom",
      ...(field.required &&
        !readOnly && { needs: { filled: !isMissing(field, box.values[field.key]) } }),
      render: () => (
        <fieldset disabled={readOnly} className="chart-field">
          <FieldFill
            field={field}
            fill={box.values[field.key]}
            moment={null}
            places={places}
            sources={sourcesOf(field, places, known)}
            dates={datesOf(field, places, known)}
            problem={problem(path)}
            partProblem={(part) => problem(path + part)}
            insertables={insertables}
            guards={{ guards: guards.guards, also: guards.also, trip: { object, back: guards.back, from: guards.from } }}
            counted={countedBy({ service, context: context as Record<string, string> }, field.key)}
            readOnly={readOnly}
            empty={empty}
            trying={null}
            onChange={(fill) => setFill(field.key, fill)}
            onLeave={(path, rank) => onLeave(path, field.key, rank)}
          />
        </fieldset>
      ),
    };
  });
  const properties = [...settings, ...fills, ...ways.properties];
  const { placed, others } = told(properties);
  // Each field already tells its own.
  const errors = Object.fromEntries(
    Object.entries(placed).filter(([key]) => !key.startsWith(`${at}.values.`)),
  );
  const missing = fields.filter((field) => isMissing(field, box.values[field.key]));
  const warnings = [
    ...(missing.length > 0 && !readOnly
      ? [t.workflows.missing(missing.map(({ labels }) => named(labels)))]
      : []),
    ...unsureOf(boxes, box).map((key) => texts.unsure(boxText(names, key))),
  ];
  const recordHelp = fields.length > 0 ? texts.sending.record : texts.sending.noFields;
  const readyHelp = sends ? recordHelp : null;
  const fieldsHelp = own!.error ? messageOf(own!.error) : loading ? t.common.loading : readyHelp;
  return (
    <Grid
      {...common}
      subject={at}
      kind={`${texts.boxNumber(rank + 1)} · ${providerText(names, service)}`}
      title={serviceName(names, service)}
      {...(warnings.length > 0 && {
        warning: warnings.map((one) => (
          <span key={one} className="chart-note">
            {one}
          </span>
        )),
      })}
      groups={[
        ...(settings.length > 0 ? [{ key: "general", label: texts.settings }] : []),
        ...(isReady && (fieldsHelp || fields.length > 0)
          ? [{ key: "fields", label: texts.fields, ...(fieldsHelp && { help: fieldsHelp }) }]
          : []),
        { key: "next", label: texts.next, ...(rank === 0 && { help: texts.isFirst }) },
      ]}
      properties={properties}
      values={{ ...part.values, ...ways.values }}
      errors={errors}
      onChange={(key, value) => {
        const next = ways.changed(key, value);
        if (next) return onChange(next);
        const more = part.changed(key, value);
        if (more?.find_first !== undefined) return set({ find_first: more.find_first });
        if (!more?.context) return;
        const { automation } = more.context;
        const about =
          more.context.object ?? startable.find(({ target }) => target === automation)?.object;
        // It works on the first record of this type that there is.
        const source = places.find((place) => place.object === about)?.key;
        const works = service !== CREATE && (automation || box.values.record) && source;
        set({
          context: more.context,
          values: { ...more.values, ...(works && { record: { mode: "link", source } }) },
        });
      }}
      footer={footer(others)}
    />
  );
}

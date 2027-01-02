/** In « Modules », on a table: the service that fills it in, and which field receives what. */
import { useId, useState } from "react";
import type { FilledField } from "../../api/types/FilledField.ts";
import type { FillView } from "../../api/types/FillView.ts";
import type { Service } from "../../api/types/Service.ts";
import type { StructureTable } from "../../api/types/StructureTable.ts";
import { ApiError } from "../../api/error.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { Control, Group, Property } from "../../property-grid/index.ts";
import { Button } from "../../ui/controls.tsx";
import { useTyped } from "../../ui/typing.ts";
import { usePresetObjects } from "../presets/queries.ts";
import { propertyKey } from "../presets/start.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { activeFields } from "../schemas/values.ts";
import { isElsewhere, schemaOf } from "../schemas/objects/model.ts";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";
import { reachOf } from "../schemas/objects/needs.ts";
import { useObject } from "../schemas/objects/scope.ts";
import { takesOneText } from "./draft.ts";
import { fillAddress, fullName, useFills, useServiceChange, useServices } from "./queries.ts";
import "./services.css";

/** A field that can receive something. */
interface Target {
  key: string;
  name: string;
}

interface Choice {
  /** Full name of the service. */
  chosen: string;
  /** What each field receives. */
  plugs: Record<string, string>;
}

/** To add to the grid of a table. Nothing for one that no service can fill in. */
export function useFillGroup(table: StructureTable): { groups: Group[]; properties: Property[] } {
  const { scope } = useObject();
  const { can } = useTenant();
  // Kept here: what is saved is shown again from the start.
  const [saved, setSaved] = useState(false);
  const reads = can("schemas.write");
  const locked = useModuleLock() !== null;
  const services = useServices(reads).data;
  const fills = useFills().data;
  const objects = usePresetObjects().data;
  const modules = useOwnModules().data;
  const native = objects?.find(({ target }) => target === table.target);
  if (!reads || !services || !fills || !modules || !native || isElsewhere(scope, table)) {
    return { groups: [], properties: [] };
  }
  const fill = fills.find(({ target }) => target === native.target) ?? null;
  // A table of the CRM takes the services of any module, that goes with its own.
  const own = modules.some(({ key }) => key === table.block);
  const reach = reachOf(modules, table.block);
  const suited = services.filter(
    (service) =>
      fullName(service) === fill?.service ||
      (service.definition.effect === "reads" &&
        takesOneText(service.definition) &&
        (!own || reach.includes(service.module))),
  );
  if (!fill && (locked || suited.length === 0)) return { groups: [], properties: [] };
  const targets = [
    ...native.fields.map(({ key, names }) => ({ key, name: ownName(names) })),
    ...activeFields(schemaOf(scope, table))
      .filter(({ type }) => !["link", "file", "object"].includes(type))
      .map(({ key, labels }) => ({ key: propertyKey(key), name: named(labels) })),
  ];
  return {
    groups: [{ key: "fill", label: t.services.fill }],
    properties: [
      {
        key: "fill",
        label: t.services.service,
        group: "fill",
        type: "custom",
        render: (control) => (
          <Fill
            target={native.target}
            fill={fill}
            services={suited}
            targets={targets}
            locked={locked}
            saved={saved}
            onSaved={setSaved}
            control={control}
          />
        ),
      },
    ],
  };
}

function Fill({
  target,
  fill,
  services,
  targets,
  locked,
  saved,
  onSaved,
  control,
}: {
  target: string;
  fill: FillView | null;
  services: Service[];
  targets: Target[];
  locked: boolean;
  saved: boolean;
  onSaved: (saved: boolean) => void;
  control: Control;
}) {
  const id = useId();
  const { "aria-labelledby": _, ...tied } = control;
  // What someone else saved is shown at once, unless something else is being chosen.
  const { draft, setTyped, sends, keeps } = useTyped<Choice>({
    chosen: fill?.service ?? "",
    plugs: plugsOf(fill?.fields ?? []),
  });
  const { chosen, plugs } = draft;
  const service = services.find((one) => fullName(one) === chosen);
  const outputs = service?.definition.gives ?? [];
  const fields: FilledField[] = targets.flatMap(({ key }) => {
    const output = plugs[key];
    return output && outputs.includes(output) ? [{ output, field: key }] : [];
  });
  const save = useServiceChange<void>(
    ({ api }) => {
      sends(draft);
      return chosen
        ? api("PUT", fillAddress(target), { service: chosen, fields })
        : api("DELETE", fillAddress(target));
    },
    { onSaved: () => onSaved(true), onDone: () => keeps() },
  );
  const { error } = save;
  const wrong = error instanceof ApiError ? (error.field ?? "") : "";
  const changed =
    chosen !== (fill?.service ?? "") ||
    (chosen !== "" && JSON.stringify(fields) !== JSON.stringify(ordered(fill?.fields, targets)));
  if (locked) {
    return (
      <div className="stack tight">
        <span id={control.id}>{service ? named(service.labels) : chosen}</span>
        <ul>
          {fields.map(({ field, output }) => (
            <li key={field}>
              {targets.find(({ key }) => key === field)?.name} ← <code>{output}</code>
            </li>
          ))}
        </ul>
      </div>
    );
  }
  return (
    <div className="stack tight">
      <select
        {...tied}
        className="pg-input"
        value={chosen}
        onChange={({ target: { value } }) => {
          setTyped({ ...draft, chosen: value });
          if (error) save.reset();
        }}
      >
        <option value="">{t.services.noService}</option>
        {services.map((one) => (
          <option key={one.id} value={fullName(one)}>
            {named(one.labels)}
          </option>
        ))}
      </select>
      {service &&
        targets.map(({ key, name }) => (
          <div key={key} className="fill-line">
            <label htmlFor={`${id}-${key}`}>{name}</label>
            <select
              id={`${id}-${key}`}
              className="pg-input"
              value={outputs.includes(plugs[key] ?? "") ? plugs[key] : ""}
              aria-invalid={wrong === `fields.${key}` || undefined}
              onChange={({ target: { value } }) => {
                setTyped({ ...draft, plugs: { ...plugs, [key]: value } });
                if (error) save.reset();
              }}
            >
              <option value="">{t.services.receivesNothing}</option>
              {outputs.map((output) => (
                <option key={output} value={output}>
                  ← {output}
                </option>
              ))}
            </select>
          </div>
        ))}
      {error && (
        <p role="alert" className="error">
          {wrong === "fields" ? t.services.plugOne : messageOf(error)}
        </p>
      )}
      {changed && (
        <div>
          <Button primary busy={save.isPending} onClick={() => save.mutate()}>
            {t.services.saveFill}
          </Button>
        </div>
      )}
      <output>{saved && !changed && t.objects.saved}</output>
    </div>
  );
}

const plugsOf = (fields: FilledField[]): Choice["plugs"] =>
  Object.fromEntries(fields.map(({ field, output }) => [field, output]));

/** In the order of the table, to tell whether something changed. */
const ordered = (fields: FilledField[] = [], targets: Target[]): FilledField[] => {
  const plugs = plugsOf(fields);
  return targets.flatMap(({ key }) => (plugs[key] ? [{ output: plugs[key], field: key }] : []));
};

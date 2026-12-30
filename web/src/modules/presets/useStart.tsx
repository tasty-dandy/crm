import { type ReactNode, useState } from "react";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Loading, Select } from "../../ui/controls.tsx";
import { fieldsOf } from "../records/kind.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly, type DraftObject, draftsOf, type Values } from "../schemas/values.ts";
import { useAvailable } from "./queries.ts";
import { filledBy, propertyKey, restarted, startWith, typedIn } from "./start.ts";

/** Those that someone can use for new rows of a table. `target`: its name in the schemas. */
export const presetsFor = (presets: AvailablePreset[] | undefined, target: string) =>
  (presets ?? []).filter((preset) => preset.target === target);

export const defaultOf = (presets: AvailablePreset[]) =>
  presets.find((preset) => preset.is_default) ?? null;

/** Reads them before the form opens. If they cannot be read, it still opens. */
export function WithPresets({
  target,
  children,
}: {
  target: string;
  children: (presets: AvailablePreset[]) => ReactNode;
}) {
  const available = useAvailable();
  return available.isPending ? <Loading /> : children(presetsFor(available.data, target));
}

/**
 * What a form contains, from a preset if there is one.
 *
 * `usual`: what its fields have without any. `presets`: none to change something
 * that exists already, with its properties in `saved`.
 */
export function useStart<Key extends string>({
  target,
  schemas,
  usual,
  presets,
  saved = {},
  label = t.presets.one,
}: {
  target: string;
  schemas: ExtendedSchema[];
  usual: Record<Key, string>;
  presets: AvailablePreset[];
  saved?: Values;
  /** Of the choice of a preset. */
  label?: string;
}) {
  const properties = activeOnly(fieldsOf(target, schemas));
  // Neither what is offered nor where it starts changes while someone types.
  const [offered] = useState(presets);
  const [bare] = useState(() => ({ fields: usual, extended: draftsOf(properties, saved, schemas) }));
  const startOf = (preset: AvailablePreset | null) =>
    startWith(bare, preset, properties, schemas);
  const [state, setState] = useState(() => {
    const preset = defaultOf(offered);
    return { preset, now: startOf(preset), filled: new Set(filledBy(preset)) };
  });
  const { preset, now, filled } = state;
  const typed = typedIn(now, startOf(preset));
  const choose = (id: string) => {
    const next = offered.find((one) => one.id === id) ?? null;
    setState({
      preset: next,
      now: restarted(now, startOf(preset), startOf(next)),
      filled: new Set([...filledBy(next), ...typed]),
    });
  };
  // The only one there is, already applied: nothing to choose.
  const obvious = offered.length === 1 && offered[0]!.is_default;
  return {
    draft: now.fields,
    set: (change: Partial<Record<Key, string>>) =>
      setState({ ...state, now: { ...now, fields: { ...now.fields, ...change } } }),
    extended: now.extended,
    setExtended: (extended: DraftObject) => setState({ ...state, now: { ...now, extended } }),
    /** Whether a form that asks for little must show this field too. */
    shows: (key: Key) => filled.has(key),
    /** The properties that such a form asks for. */
    asked: properties.filter(({ key, required }) => required || filled.has(propertyKey(key))),
    properties,
    /** Whether something would be lost. */
    typed: typed.length > 0,
    choice: offered.length > 0 && !obvious && (
      <Select
        label={label}
        help={t.presets.chooseHelp}
        value={preset?.id ?? ""}
        onChange={choose}
        options={[
          { value: "", label: t.presets.without },
          ...offered.map(({ id, labels }) => ({ value: id, label: named(labels) })),
        ]}
      />
    ),
  };
}

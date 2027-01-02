import { type ReactNode, useState } from "react";
import type { AvailablePreset } from "../../api/types/AvailablePreset.ts";
import type { FillProposal } from "../../api/types/FillProposal.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Loading, Select } from "../../ui/controls.tsx";
import { fieldsOf } from "../records/kind.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeOnly, type DraftObject, draftsOf, type Values } from "../schemas/values.ts";
import { FillSearch } from "../services/FillSearch.tsx";
import { useAvailable } from "./queries.ts";
import { chosen, completed, type Content, filledBy, propertyKey, restarted, startWith, typedIn, withGiven } from "./start.ts";

/** Those that someone can use for new rows of a table. `target`: its name in the schemas. */
export const presetsFor = (presets: AvailablePreset[] | undefined, target: string) =>
  (presets ?? []).filter((preset) => preset.target === target);

export const defaultOf = (presets: AvailablePreset[]) =>
  presets.find((preset) => preset.is_default) ?? null;

/** The preset that a form or an import starts with. Nothing if there is no choice. */
export function PresetChoice<Preset extends Pick<AvailablePreset, "id" | "labels"> & { is_default?: boolean }>({
  presets,
  chosen,
  gone = null,
  onChoose,
  label = t.presets.one,
  help,
  error,
}: {
  presets: Preset[];
  chosen: Preset | null;
  /** The id of the one that was chosen, and is not there any more. */
  gone?: string | null;
  onChoose: (preset: Preset | null) => void;
  label?: string;
  help?: string;
  error?: string | null;
}) {
  // The only one there is, already applied: nothing to choose.
  const obvious = presets.length === 1 && presets[0]!.is_default;
  if (!gone && (presets.length === 0 || obvious)) return null;
  return (
    <Select
      label={label}
      help={help}
      error={error}
      value={chosen?.id ?? gone ?? ""}
      onChange={(id) => onChoose(presets.find((one) => one.id === id) ?? null)}
      options={[
        { value: "", label: t.presets.without },
        ...(gone ? [{ value: gone, label: t.presets.gone, withdrawn: true as const }] : []),
        ...presets.map(({ id, labels }) => ({ value: id, label: named(labels) })),
      ]}
    />
  );
}

/**
 * Reads them before the form opens. If they cannot be read, it still opens.
 * `parent`: the record that the new row will belong to, if it is known.
 */
export function WithPresets({
  target,
  parent,
  children,
}: {
  target: string;
  parent?: string;
  children: (presets: AvailablePreset[]) => ReactNode;
}) {
  const available = useAvailable({ target, parent });
  return available.isPending ? <Loading /> : children(presetsFor(available.data, target));
}

const NONE: Values = {};

interface State<Key extends string> {
  preset: AvailablePreset | null;
  now: Content<Key>;
  /** Keys of what a form that asks for little shows too. */
  filled: Set<string>;
  /** The last result chosen among those of a service. */
  found: FillProposal | null;
}

/**
 * What a form contains, from a preset if there is one.
 *
 * `usual`: what its fields have without any. `presets`: none to change something
 * that exists already, with its properties in `saved`. `given`: the properties that are
 * known from where someone asked for it. They win over those of a preset.
 */
export function useStart<Key extends string>({
  target,
  schemas,
  usual,
  presets,
  saved,
  given = NONE,
  inForm = false,
  label = t.presets.one,
}: {
  target: string;
  schemas: ExtendedSchema[];
  usual: Record<Key, string>;
  presets: AvailablePreset[];
  saved?: Values;
  given?: Values;
  /** The form itself shows what the service of the table finds, and gives it to `take`. */
  inForm?: boolean;
  /** Of the choice of a preset. */
  label?: string;
}) {
  const properties = activeOnly(fieldsOf(target, schemas));
  // Neither what is offered nor where it starts changes while someone types.
  const [offered] = useState(presets);
  const [bare] = useState(() => ({ fields: usual, extended: draftsOf(properties, saved ?? {}, schemas) }));
  const startOf = (preset: AvailablePreset | null) =>
    withGiven(startWith(bare, preset, properties, schemas), given, properties, schemas);
  const [state, setState] = useState<State<Key>>(() => {
    const preset = defaultOf(offered);
    return { preset, now: startOf(preset), filled: new Set(filledBy(preset)), found: null };
  });
  const { preset, now, filled, found } = state;
  const typed = typedIn(now, startOf(preset));
  const choose = (next: AvailablePreset | null) =>
    setState({
      preset: next,
      now: restarted(now, startOf(preset), startOf(next)),
      filled: new Set([...filledBy(next), ...typed]),
      found,
    });
  const take = (result: FillProposal) =>
    setState({
      preset,
      now: chosen(now, startOf(preset), result, found, properties, schemas),
      filled: new Set([...filled, ...filledBy(result)]),
      found: result,
    });
  return {
    draft: now.fields,
    set: (change: Partial<Record<Key, string>>) =>
      setState({ ...state, now: { ...now, fields: { ...now.fields, ...change } } }),
    extended: now.extended,
    setExtended: (extended: DraftObject) => setState({ ...state, now: { ...now, extended } }),
    /** A result of the service that fills the table. */
    take,
    /** Completes what was typed with what another record has. */
    complete: (from: Pick<FillProposal, "fields" | "extended">) =>
      setState({
        ...state,
        now: completed(now, from, properties, schemas),
        filled: new Set([...filled, ...filledBy(from)]),
      }),
    /** Whether a form that asks for little must show this field too. */
    shows: (key: Key) => filled.has(key),
    /** The properties that such a form asks for. */
    asked: properties.filter(
      ({ key, required }) => required || filled.has(propertyKey(key)) || given[key] !== undefined,
    ),
    properties,
    /** Whether something would be lost. */
    typed: typed.length > 0,
    choice: (
      <>
        <PresetChoice
          presets={offered}
          chosen={preset}
          onChoose={choose}
          label={label}
          help={t.presets.chooseHelp}
        />
        {/* Only for something new: what exists already was filled in. */}
        {!saved && !inForm && <FillSearch target={target} onChoose={take} />}
      </>
    ),
  };
}

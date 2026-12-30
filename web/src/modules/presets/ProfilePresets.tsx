import { Link } from "react-router";
import type { GivenPreset } from "../../api/types/GivenPreset.ts";
import type { PresetDetail } from "../../api/types/PresetDetail.ts";
import type { PresetObject } from "../../api/types/PresetObject.ts";
import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { capital } from "../../i18n/words.ts";
import { Checkbox, Select } from "../../ui/controls.tsx";

/** Those that a profile gives already. */
export const givenTo = (presets: PresetDetail[], profile: string): GivenPreset[] =>
  presets.flatMap(({ id, profiles }) => {
    const given = profiles.find(({ profile_id }) => profile_id === profile);
    return given ? [{ preset_id: id, is_default: given.is_default }] : [];
  });

/** Whether two choices give the same, in any order. */
export function sameGiven(a: GivenPreset[], b: GivenPreset[]): boolean {
  const text = (all: GivenPreset[]) =>
    all
      .map(({ preset_id, is_default }) => `${preset_id} ${is_default}`)
      .toSorted()
      .join();
  return text(a) === text(b);
}

/** In a profile: the presets that its members can use, and the one applied without asking. */
export function ProfilePresets({
  presets,
  objects,
  given,
  onChange,
  locked,
  error,
}: {
  presets: PresetDetail[];
  objects: PresetObject[];
  given: GivenPreset[];
  onChange: (given: GivenPreset[]) => void;
  locked: boolean;
  error: string | null;
}) {
  const texts = t.presets;
  const { path } = useTenant();
  const isGiven = ({ id }: PresetDetail) => given.some(({ preset_id }) => preset_id === id);
  const toggle = ({ id }: PresetDetail, checked: boolean) => {
    const others = given.filter(({ preset_id }) => preset_id !== id);
    onChange(checked ? [...others, { preset_id: id, is_default: false }] : others);
  };
  return (
    <fieldset disabled={locked}>
      <legend>
        <strong>{texts.title}</strong>
      </legend>
      <p className="muted">
        {presets.length > 0 ? (
          texts.ofProfile
        ) : (
          <>
            {texts.noneYet} <Link to={path("objets/presets")}>{texts.build}</Link>
          </>
        )}
      </p>
      {objects.map((object) => {
        const ours = presets
          .filter(({ target }) => target === object.target)
          .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
        if (ours.length === 0) return null;
        const chosen = ours.filter(isGiven);
        const current = given.find(
          ({ preset_id, is_default }) => is_default && ours.some(({ id }) => id === preset_id),
        );
        const name = capital(ownName(object.one));
        return (
          <fieldset key={object.target} className="card stack tight">
            <legend className="visually-hidden">{name}</legend>
            <strong aria-hidden="true">{name}</strong>
            {ours.map((preset) => (
              <Checkbox
                key={preset.id}
                label={named(preset.labels)}
                checked={isGiven(preset)}
                onChange={(checked) => toggle(preset, checked)}
              />
            ))}
            {chosen.length > 0 && (
              <Select
                label={texts.byDefault}
                value={current?.preset_id ?? ""}
                onChange={(id) =>
                  onChange(
                    given.map((one) =>
                      ours.some((preset) => preset.id === one.preset_id)
                        ? { ...one, is_default: one.preset_id === id }
                        : one,
                    ),
                  )
                }
                options={[
                  { value: "", label: texts.without },
                  ...chosen.map(({ id, labels }) => ({ value: id, label: named(labels) })),
                ]}
              />
            )}
          </fieldset>
        );
      })}
      {error && <span className="error">{error}</span>}
    </fieldset>
  );
}

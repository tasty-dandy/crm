import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import { useTenant } from "../../core/tenant.ts";
import { culture, t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import type { Control } from "../../property-grid/index.ts";
import { Icon } from "../../ui/Icon.tsx";
import { guardPath, newGuardPath, type RoundTrip } from "./roundTrip.ts";
import "./guards.css";

/** Something else that is known there, and that a guard can be about. */
export interface GuardSubject {
  object: string;
  /** What it is there: « La fiche qui a envoyé l'évènement (Contact) ». */
  label: string;
}

interface Props {
  control: Control;
  /** Key of the one that is chosen. */
  value: string | undefined;
  onChange: (guard: string | null) => void;
  guards: GuardDetail[];
  /** Where a guard made on the way leads back. */
  trip: Omit<RoundTrip, "other">;
  /** Goes to the page of a guard, once what is not saved yet is kept somewhere. */
  onLeave: (path: string) => void;
  /** Without any guard, e.g. « Tous ». */
  none: string;
  /** What a guard can be about besides `trip.object`. */
  also?: GuardSubject[];
}

/**
 * Chooses the guard of a setting, or makes one on the way: its page then leads back here. For any
 * screen whose setting has a guard about a type of record.
 */
export function GuardChoice({ control, value, onChange, guards, trip, onLeave, none, also = [] }: Props) {
  const { tenant, can } = useTenant();
  const { "aria-labelledby": _, ...tied } = control;
  // A guard that also needs another record has none here.
  const about = (object: string) =>
    guards
      .filter((guard) => guard.object === object && guard.other === null)
      .toSorted((a, b) => named(a.labels).localeCompare(named(b.labels), culture));
  const own = about(trip.object);
  const others = also
    .map(({ object, label }) => ({ label, guards: about(object) }))
    .filter(({ guards }) => guards.length > 0);
  const chosen = [own, ...others.map(({ guards }) => guards)].flat().find(({ key }) => key === value);
  const whole = { ...trip, other: null };
  const options = (some: GuardDetail[]) =>
    some.map(({ id, key, labels }) => (
      <option key={id} value={key}>
        {named(labels)}
      </option>
    ));
  return (
    <>
      <div className="guard-choice">
        <select
          {...tied}
          className="pg-input"
          value={value ?? ""}
          onChange={({ target }) => onChange(target.value || null)}
        >
          <option value="">{none}</option>
          {options(own)}
          {others.map(({ label, guards }) => (
            <optgroup key={label} label={label}>
              {options(guards)}
            </optgroup>
          ))}
          {/* Deleted since. */}
          {value && !chosen && <option value={value}>{value}</option>}
        </select>
        {can("guards.write") && !tenant.settings_locked && (
          <button
            type="button"
            className="guard-new"
            aria-label={t.guards.create}
            aria-describedby={control["aria-labelledby"]}
            title={t.guards.create}
            onClick={() => onLeave(newGuardPath({ ...whole, also: also.map(({ object }) => object) }))}
          >
            <Icon name="plus" size={18} />
          </button>
        )}
      </div>
      {chosen && (
        <button
          type="button"
          className="pg-link"
          onClick={() => onLeave(guardPath(chosen.id, { ...whole, object: chosen.object }))}
        >
          {t.guards.see}
        </button>
      )}
    </>
  );
}

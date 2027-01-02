import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import type { Property } from "../../property-grid/index.ts";
import { GuardChoice, type GuardSubject } from "./GuardChoice.tsx";

interface Options {
  /** Key and group of the property. */
  property: string;
  group: string;
  label: string;
  /** Type of record that the guard is about. */
  object: string;
  /** Key of the one that is chosen. */
  value: string | undefined;
  /** Without any guard, e.g. « Tous ». */
  none: string;
  help?: string;
  status?: string | undefined;
}

/** What choosing a guard needs, whatever the setting. */
export interface GuardSource {
  guards: GuardDetail[];
  /** Where a guard made on the way leads back, and its name. */
  back: string;
  from: string;
  /** What a guard can be about besides the object of the property. */
  also?: GuardSubject[];
  onChange: (guard: string | null) => void;
  /** Goes to the page of a guard. */
  onLeave: (path: string) => void;
}

/** A guard, as a property of a grid. */
export function guardProperty(
  { guards, back, from, also, onChange, onLeave }: GuardSource,
  { property, group, label, object, value, none, help, status }: Options,
): Property {
  return {
    key: property,
    label,
    group,
    type: "custom",
    ...(help && { help }),
    status: status ? { tone: "success", text: status } : undefined,
    render: (control) => (
      <GuardChoice
        control={control}
        value={value}
        guards={guards}
        none={none}
        trip={{ object, back, from }}
        {...(also && { also })}
        onChange={onChange}
        onLeave={onLeave}
      />
    ),
  };
}

/** The guards of a link: what its record has to meet, and what the search offers. */
import { useEffect, useState } from "react";
import { useLocation, useNavigate } from "react-router";
import type { Field } from "../../../api/types/Field.ts";
import { forget, keep, kept, RESUMED } from "../../../core/stash.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import type { Property, Value } from "../../../property-grid/index.ts";
import type { useUnsavedChanges } from "../../../ui/controls.tsx";
import { guardProperty } from "../../guards/guardProperty.tsx";
import { useGuards } from "../../guards/queries.ts";
import type { Returned } from "../../guards/roundTrip.ts";
import { objectsOf } from "./model.ts";
import { pathTo, type Place } from "./place.ts";
import { useObject } from "./scope.ts";

export type LinkGuards = Pick<Field, "guard" | "search_guard">;

export const NO_GUARDS: LinkGuards = { guard: null, search_guard: null };

interface Options<Draft extends LinkGuards> {
  /** Where it is chosen: whoever sees or makes a guard on the way comes back there. */
  place: Place;
  /** Name of this place. */
  from: string;
  /** The object that the link leads to, as fields name it. Empty until someone chooses. */
  target: string;
  /** Title of the part of the grid. */
  group: string;
  draft: Draft;
  /** Whether something would be lost without it. */
  changed: boolean;
  change: (guards: Partial<LinkGuards>) => void;
  locked: boolean;
  leaving: ReturnType<typeof useUnsavedChanges>;
}

interface Kept<Draft> {
  draft: Draft;
  changed: boolean;
  /** The one that a guard made on the way is for. */
  property: keyof LinkGuards;
}

export function useLinkGuards<Draft extends LinkGuards>({
  place,
  from,
  target,
  group,
  draft,
  changed,
  change,
  locked,
  leaving,
}: Options<Draft>) {
  const { tenant, path } = useTenant();
  const { scope } = useObject();
  const navigate = useNavigate();
  const guards = useGuards().data ?? [];
  const object = objectsOf(scope.structure).find((one) => one.target === target)?.object;
  const here = pathTo(scope.main.object, place);

  function property(
    key: keyof LinkGuards,
    { label, help, none }: { label: string; help: string; none: string },
  ): Property {
    const value = draft[key];
    if (locked) {
      const guard = guards.find((one) => one.key === value);
      return {
        key,
        label,
        group,
        type: "text",
        readOnly: true,
        ...(guard && { onOpen: () => void navigate(path(`objets/guards/${guard.id}`)) }),
      };
    }
    return guardProperty(
      {
        guards,
        back: `${here}?${RESUMED}=1`,
        from,
        onChange: (guard) => change({ [key]: guard }),
        onLeave(to) {
          keep(tenant.id, here, { draft, changed, property: key } satisfies Kept<Draft>);
          leaving.release();
          leaving.leave(path(to));
        },
      },
      { property: key, group, label, object: object!, value: value ?? undefined, none, help },
    );
  }
  const nameOf = (key: string | null): Value => {
    const guard = guards.find((one) => one.key === key);
    return guard ? named(guard.labels) : key;
  };
  return {
    properties: object
      ? [
          property("guard", {
            label: t.links.constraint,
            help: t.links.constraintHelp,
            none: t.links.noConstraint,
          }),
          property("search_guard", {
            label: t.links.searchFilter,
            help: t.links.searchFilterHelp,
            none: t.links.noSearchFilter,
          }),
        ]
      : [],
    values: { guard: nameOf(draft.guard), search_guard: nameOf(draft.search_guard) },
  };
}

/** What was typed here before someone went to a guard, with the one that they made. */
export function useResumed<Draft extends LinkGuards>(place: Place): Draft | null {
  const { tenant } = useTenant();
  const { scope } = useObject();
  const { pathname, search, state } = useLocation();
  const navigate = useNavigate();
  const here = pathTo(scope.main.object, place);
  const back = new URLSearchParams(search).has(RESUMED);
  const [draft] = useState(() => {
    const left = back ? kept<Kept<Draft>>(tenant.id, here) : null;
    if (!left) return null;
    const made = (state as Returned | null)?.guard;
    if (made) return { ...left.draft, [left.property]: made };
    return left.changed ? left.draft : null;
  });
  useEffect(() => {
    if (!back) return;
    // Given once: it does not come back with the page, after it is saved.
    forget(tenant.id, here);
    void navigate(pathname, { replace: true });
    // oxlint-disable-next-line react/exhaustive-deps
  }, []);
  return draft;
}

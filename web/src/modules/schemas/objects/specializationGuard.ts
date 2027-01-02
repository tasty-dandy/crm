/** The guard of a specialization: the records that have it. */
import { useNavigate } from "react-router";
import { keep, RESUMED } from "../../../core/stash.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { number } from "../../../i18n/words.ts";
import type { StructureTable } from "../../../api/types/StructureTable.ts";
import type { Property } from "../../../property-grid/index.ts";
import type { useUnsavedChanges } from "../../../ui/controls.tsx";
import { NOTHING_KNOWN, sentence, typeOf } from "../../guards/definition.ts";
import { guardProperty } from "../../guards/guardProperty.tsx";
import { useGuards, useKnown } from "../../guards/queries.ts";
import { countOf } from "./model.ts";
import { pathTo, type Place } from "./place.ts";
import { useConcerned } from "./queries.ts";
import { useObject } from "./scope.ts";

interface Options<Draft extends { guard: string | null }> {
  /** Where it is chosen: whoever sees or makes a guard on the way comes back there. */
  place: Place;
  /** Name of this place. */
  from: string;
  /** The object that it is about, or the linked table whose rows have it. */
  of: StructureTable;
  /** Key of the specialization, `null` for one to come, and `undefined` for a linked table. */
  specialization: string | null | undefined;
  /** As the server tells it: everything but how it is chosen. */
  asked: Property | undefined;
  draft: Draft;
  /** Whether something would be lost without it. */
  changed: boolean;
  change: (guard: string | null) => void;
  locked: boolean;
  leaving: ReturnType<typeof useUnsavedChanges>;
}

export function useSpecializationGuard<Draft extends { guard: string | null }>({
  place,
  from,
  of,
  specialization,
  asked,
  draft,
  changed,
  change,
  locked,
  leaving,
}: Options<Draft>) {
  const { tenant, path, can } = useTenant();
  const { main } = useObject().scope;
  const navigate = useNavigate();
  const guards = useGuards().data ?? [];
  const known = useKnown().data ?? NOTHING_KNOWN;
  const counted = specialization !== undefined && can("schemas.write");
  const concerned = useConcerned(
    counted ? of.target : null,
    specialization ?? null,
    draft.guard,
  );
  const guard = guards.find(({ key }) => key === draft.guard);
  const name = guard ? named(guard.labels) : draft.guard;
  const here = pathTo(main.object, place);
  const isRow = of.kind !== "object";
  /** What the guard is about: linked tables have the name that they have in the schemas. */
  const about = isRow ? of.target! : of.object;
  const every = isRow ? t.linked.everyRow : t.linked.everyRecord;

  /** « Catégorie est « Matériel ». 42 tickets sur 310. » */
  function help(): string | undefined {
    const type = typeOf(known, about);
    const told = [];
    if (guard && type) told.push(`${sentence(known, type, guard.definition)}.`);
    if (draft.guard === null && asked?.help) told.push(asked.help);
    // Not the number of another guard, while it is counted.
    if (concerned.data && !concerned.isPlaceholderData) {
      const { total, concerned: some } = concerned.data;
      told.push(t.linked.activeFor(countOf(some, of), number(total)));
    }
    return told.length > 0 ? told.join(" ") : undefined;
  }

  function property(): Property | undefined {
    if (!asked) return undefined;
    const { key, label, group } = asked;
    const told = help();
    if (locked) {
      return {
        key,
        label,
        group,
        type: "text",
        readOnly: true,
        ...(told && { help: told }),
        ...(guard && { onOpen: () => void navigate(path(`objets/guards/${guard.id}`)) }),
      };
    }
    return guardProperty(
      {
        guards,
        back: `${here}?${RESUMED}=1`,
        from,
        onChange: change,
        onLeave(to) {
          keep(tenant.id, here, { draft, changed, property: "guard" });
          leaving.release();
          leaving.leave(path(to));
        },
      },
      {
        property: key,
        group,
        label,
        object: about,
        value: draft.guard ?? undefined,
        none: every,
        ...(told && { help: told }),
      },
    );
  }
  return { property: property(), value: name ?? every };
}

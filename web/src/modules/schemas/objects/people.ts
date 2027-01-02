/** Who a link to members or to teams can name, and what it opens to them, in the property grid. */
import type { Value } from "../../../property-grid/index.ts";
import { leadsToPeople, USER } from "../people.ts";

export interface People {
  /** Empty for the whole company. */
  among_team: string | null;
  opens_record: boolean;
  /** Whoever opens records that name people already has to say that they know. */
  opens_known?: boolean | undefined;
}

export const NO_PEOPLE: People = { among_team: null, opens_record: false, opens_known: undefined };

export const peopleOf = ({ among_team, opens_record }: People): People => ({
  among_team: among_team ?? null,
  opens_record,
});

/** What the server takes: nothing for a field that leads elsewhere. */
export const peopleToSend = (target: string, { among_team, opens_record }: People) => ({
  among_team: target === USER ? among_team : null,
  opens_record: opens_record && leadsToPeople({ target }),
});

/** In the words of the server. */
const KNOWN = "opens_record.known";

export const peopleValues = (people: People): Record<string, Value> => ({
  among_team: people.among_team,
  opens_record: people.opens_record,
  [KNOWN]: people.opens_known ?? false,
});

/** What changes with this property. `null` when it is not about it. */
export function changedPeople(key: string, value: Value): Partial<People> | null {
  if (key === "among_team") return { among_team: value ? String(value) : null };
  if (key === "opens_record") return { opens_record: value === true, opens_known: undefined };
  if (key === KNOWN) return { opens_known: value === true };
  return null;
}

export const samePeople = (one: People, other: People) =>
  one.among_team === other.among_team && one.opens_record === other.opens_record;

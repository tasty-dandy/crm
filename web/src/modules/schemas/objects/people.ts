/**
 * What a field that is a link lets happen, in the property grid: who one to members or to teams can
 * name and what it opens to them, and whether one to records tells their history.
 */
import type { Value } from "../../../property-grid/index.ts";
import { leadsToPeople, USER } from "../people.ts";

export interface People {
  /** Empty for the whole company. */
  among_team: string | null;
  opens_record: boolean;
  /** Whoever opens records that name people already has to say that they know. */
  opens_known?: boolean | undefined;
  /** The history of the record that it leads to shows with that of the one that has it. */
  tells_history: boolean;
}

export const NO_PEOPLE: People = { among_team: null, opens_record: false, opens_known: undefined, tells_history: false };

export const peopleOf = ({ among_team, opens_record, tells_history }: Omit<People, "opens_known">): People => ({
  among_team: among_team ?? null,
  opens_record,
  tells_history,
});

/** What the server takes: nothing for a field that leads elsewhere. */
export const peopleToSend = (target: string, { among_team, opens_record, tells_history }: People) => ({
  among_team: target === USER ? among_team : null,
  opens_record: opens_record && leadsToPeople({ target }),
  tells_history: tells_history && target !== "" && !leadsToPeople({ target }),
});

/** In the words of the server. */
const KNOWN = "opens_record.known";

export const peopleValues = (people: People): Record<string, Value> => ({
  among_team: people.among_team,
  opens_record: people.opens_record,
  tells_history: people.tells_history,
  [KNOWN]: people.opens_known ?? false,
});

/** What changes with this property. `null` when it is not about it. */
export function changedPeople(key: string, value: Value): Partial<People> | null {
  if (key === "among_team") return { among_team: value ? String(value) : null };
  if (key === "opens_record") return { opens_record: value === true, opens_known: undefined };
  if (key === "tells_history") return { tells_history: value === true };
  if (key === KNOWN) return { opens_known: value === true };
  return null;
}

export const samePeople = (one: People, other: People) =>
  one.among_team === other.among_team && one.opens_record === other.opens_record && one.tells_history === other.tells_history;

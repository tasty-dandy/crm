/** The person in charge of a record, whatever its type. */
import { nameToChoose } from "../../core/Absence.tsx";
import { useMembers } from "../../core/queries.ts";
import { useBlockTitle } from "../../core/block.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { Avatar } from "../../ui/tiles.tsx";
import { readOf, type RecordKind } from "./kind.ts";

/** Those whose records the person sees, or `undefined` for everyone and nobody. */
const useOwnersSeen = (kind: RecordKind<string>) => useTenant().tenant.owners_seen[readOf(kind)];

/** Names of the members, by id. */
export function useMemberNames(): (id: string) => string {
  const { data } = useMembers();
  const names = new Map(data?.map((member) => [member.id, member.name]));
  return (id) => names.get(id) ?? "…";
}

/**
 * People who can be in charge, and the one who already is. Whoever only sees the
 * records of some people cannot give them to others: they would lose sight of them.
 */
export function useOwnerOptions(kind: RecordKind<string>, current: string | null) {
  const { data } = useMembers();
  const seen = useOwnersSeen(kind);
  const members = (data ?? []).filter(
    ({ id, active }) => id === current || (active && (!seen || seen.includes(id))),
  );
  return [
    ...members.map((member) => ({
      value: member.id,
      label: member.active ? nameToChoose(member) : t.records.accessClosed(member.name),
    })),
    ...(seen ? [] : [{ value: "", label: t.records.noOwner }]),
  ];
}

/** Above a list: only the records of someone. Nothing to choose with one person. */
export function OwnerFilter({
  kind,
  label,
  value,
  onChange,
}: {
  kind: RecordKind<string>;
  label: string;
  value: string;
  onChange: (id: string) => void;
}) {
  const { data } = useMembers();
  const seen = useOwnersSeen(kind);
  if (seen?.length === 1) return null;
  return (
    <select aria-label={label} value={value} onChange={(event) => onChange(event.target.value)}>
      <option value="">{t.records.allOwners}</option>
      {data?.filter(({ id }) => !seen || seen.includes(id)).map((member) => (
        <option key={member.id} value={member.id}>
          {member.name}
        </option>
      ))}
    </select>
  );
}

/** In a list. */
export function Owner({ id }: { id: string | null }) {
  const member = useMemberNames();
  if (!id) return t.records.noOwner;
  return (
    <span className="owner">
      <Avatar name={member(id)} />
      {member(id)}
    </span>
  );
}

/** On the page of a record. */
export function OwnerCard({ label, id }: { label: string; id: string | null }) {
  const member = useMemberNames();
  const title = useBlockTitle(label);
  return (
    <section className="card stack">
      <h2>{title}</h2>
      {id ? (
        <span className="owner">
          <Avatar name={member(id)} size="medium" />
          <strong>{member(id)}</strong>
        </span>
      ) : (
        <p className="muted">{t.records.noOwner}</p>
      )}
    </section>
  );
}

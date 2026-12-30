/** The person in charge of a record, whatever its type. */
import { useMembers } from "../../core/queries.ts";
import { t } from "../../i18n/index.ts";
import { Avatar } from "../../ui/tiles.tsx";

/** Names of the members, by id. */
export function useMemberNames(): (id: string) => string {
  const { data } = useMembers();
  const names = new Map(data?.map((member) => [member.id, member.name]));
  return (id) => names.get(id) ?? "…";
}

/** People who can be in charge, and the one who already is. */
export function useOwnerOptions(current: string | null) {
  const { data } = useMembers();
  const members = (data ?? []).filter((member) => member.active || member.id === current);
  return [
    ...members.map((member) => ({
      value: member.id,
      label: member.active ? member.name : t.records.accessClosed(member.name),
    })),
    { value: "", label: t.records.noOwner },
  ];
}

/** Above a list: only the records of someone. */
export function OwnerFilter({
  label,
  value,
  onChange,
}: {
  label: string;
  value: string;
  onChange: (id: string) => void;
}) {
  const { data } = useMembers();
  return (
    <select aria-label={label} value={value} onChange={(event) => onChange(event.target.value)}>
      <option value="">{t.records.allOwners}</option>
      {data?.map((member) => (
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
  return (
    <section className="card stack">
      <h2>{label}</h2>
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

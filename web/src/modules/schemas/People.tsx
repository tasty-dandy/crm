/** The members and the teams that a field names: how they are shown, chosen and looked for. */
import { useEffect, useRef, useState } from "react";
import type { Field } from "../../api/types/Field.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import { useAbsences } from "../../core/Absence.tsx";
import { useMembers, useTeams } from "../../core/queries.ts";
import { t } from "../../i18n/index.ts";
import { Button, LoadFailure, Loading } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { Avatar } from "../../ui/tiles.tsx";
import { SearchBox } from "../records/SearchBox.tsx";
import { SHOWN, useFound } from "./found.ts";
import { ME, TEAM, USER } from "./people.ts";
import type { ExtendedSchema } from "./schema.ts";
import { linkedRecord, namesOf, nameText, valueText } from "./values.ts";

/** On the page of a record. */
export function PeopleValue({
  field,
  value,
  schemas,
}: {
  field: Field;
  value: JsonValue;
  schemas: ExtendedSchema[];
}) {
  const ids = (Array.isArray(value) ? value : [value]).map(String);
  return (
    <ul className="chosen people">
      {ids.map((id) => (
        <li key={id}>
          <Person {...{ field, id, schemas }} />
        </li>
      ))}
    </ul>
  );
}

function Person({ field, id, schemas }: { field: Field; id: string; schemas: ExtendedSchema[] }) {
  return (
    <>
      <Avatar name={linkedRecord(field, id, schemas)?.name ?? "…"} />
      {valueText(field, id, schemas)}
    </>
  );
}

/** What to know before choosing someone. */
export function peopleHelp(field: Field, schemas: ExtendedSchema[]): string {
  const team = field.among_team && namesOf(field, schemas)?.get(TEAM, field.among_team);
  return [
    team && t.schemas.people.only(nameText(team)),
    !field.opens_record && t.schemas.people.notSeen,
  ]
    .filter(Boolean)
    .join(" ");
}

interface PeopleInputProps {
  field: Field;
  label: string;
  /** Ids of those chosen. */
  chosen: string[];
  onChange: (ids: string[]) => void;
  schemas: ExtendedSchema[];
}

/** Several of them: those chosen, then whom to add. */
export function PeopleInput({ field, label, chosen, onChange, schemas }: PeopleInputProps) {
  const texts = t.schemas.people;
  const [adding, setAdding] = useState(false);
  const [search, setSearch] = useState("");
  const box = useRef<HTMLDivElement>(null);
  // What had the focus goes away with each choice.
  const moved = useRef(false);
  useEffect(() => {
    if (!moved.current) return;
    moved.current = false;
    box.current?.querySelector<HTMLElement>(adding ? "input" : "button.button")?.focus();
  }, [adding]);
  const found = useFound(field, search, adding);
  const names = namesOf(field, schemas);
  const absences = useAbsences();
  const absence = (id: string) => (field.target === USER ? absences(id) : null);
  const left = found.data?.filter(({ id }) => !chosen.includes(id));
  function turn(open: boolean) {
    moved.current = true;
    setSearch("");
    setAdding(open);
  }
  return (
    <>
      {chosen.length > 0 && (
        <ul className="chosen people">
          {chosen.map((id) => (
            <li key={id}>
              <Person {...{ field, id, schemas }} />
              {absence(id) && <small className="muted">{absence(id)}</small>}
              <button
                type="button"
                aria-label={t.common.removeThis(valueText(field, id, schemas))}
                onClick={() => onChange(chosen.filter((other) => other !== id))}
              >
                <span aria-hidden="true">✕</span>
              </button>
            </li>
          ))}
        </ul>
      )}
      <div ref={box} className="stack tight">
        {adding ? (
          <>
            <SearchBox label={texts.search} value={search} onChange={setSearch} />
            {found.error ? (
              <LoadFailure error={found.error} retry={() => void found.refetch()} />
            ) : !left ? (
              <Loading />
            ) : left.length === 0 ? (
              <output className="muted">{texts.noMatch}</output>
            ) : (
              <ul className={`choices ${found.isPlaceholderData ? "stale" : ""}`}>
                {left.map((one) => (
                  <li key={one.id}>
                    <button
                      type="button"
                      className="choice"
                      onClick={() => {
                        names?.keep(field.target!, one);
                        onChange([...chosen, one.id]);
                        turn(false);
                      }}
                    >
                      <Avatar name={one.name} />
                      <strong className="grow">{one.name}</strong>
                      {absence(one.id) && <small className="muted">{absence(one.id)}</small>}
                      <Icon name="plus" />
                    </button>
                  </li>
                ))}
                {found.data?.length === SHOWN && (
                  <li className="muted">{t.records.refineSearch}</li>
                )}
              </ul>
            )}
            <div>
              <Button onClick={() => turn(false)}>{t.common.cancel}</Button>
            </div>
          </>
        ) : (
          <div>
            <Button aria-label={t.schemas.addTo(label)} onClick={() => turn(true)}>
              <Icon name="plus" />
              {field.target === USER ? texts.add : texts.addTeam}
            </Button>
          </div>
        )}
      </div>
    </>
  );
}

/** Above a list: only the records that name someone, or a team. */
export function PeopleFilter({
  target,
  label,
  value,
  onChange,
}: {
  target: string;
  label: string;
  value: string;
  onChange: (id: string) => void;
}) {
  const texts = t.schemas.people;
  const members = useMembers().data;
  const teams = useTeams().data;
  const all = [
    { id: ME, name: target === USER ? texts.me : texts.myTeam },
    ...((target === USER ? members : teams) ?? []),
  ];
  return (
    <select aria-label={label} value={value} onChange={(event) => onChange(event.target.value)}>
      <option value="">{label}</option>
      {all.map(({ id, name }) => (
        <option key={id} value={id}>
          {/* Once chosen, it says what it is about. */}
          {id === value ? label + t.common.colon + name : name}
        </option>
      ))}
    </select>
  );
}

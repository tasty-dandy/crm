import { type ComponentType, createContext, createElement, useContext, useEffect, useRef, useState } from "react";
import type { Field } from "../../api/types/Field.ts";
import { useAbsences } from "../../core/Absence.tsx";
import { t } from "../../i18n/index.ts";
import { Button } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { type Choice, Chooser } from "../records/Picker.tsx";
import { useTarget } from "./FieldText.tsx";
import { SHOWN, useFound } from "./found.ts";
import { peopleHelp } from "./People.tsx";
import { leadsToPeople, USER } from "./people.ts";
import type { ExtendedSchema } from "./schema.ts";
import { linkedRecord, namesOf, valueText } from "./values.ts";

export interface LinkInputProps {
  field: Field;
  label: string;
  /** Id of the record. Empty without any. */
  value: string;
  onChange: (id: string) => void;
  schemas: ExtendedSchema[];
  error: string | null;
}

/** Finds the record that a link leads to, by its name. */
export function LinkInput(props: LinkInputProps) {
  return createElement(useContext(LinkSource), props);
}

interface SeveralProps extends Pick<LinkInputProps, "field" | "label" | "schemas"> {
  /** Ids of those chosen. */
  chosen: string[];
  onChange: (ids: string[]) => void;
}

/** Several records: those chosen, then another one to add. */
export function LinksInput({ field, label, chosen, onChange, schemas }: SeveralProps) {
  const [adding, setAdding] = useState(false);
  const box = useRef<HTMLDivElement>(null);
  // What had the focus goes away with each choice.
  const moved = useRef(false);
  useEffect(() => {
    if (!moved.current) return;
    moved.current = false;
    box.current?.querySelector<HTMLElement>(adding ? "input" : "button.button")?.focus();
  }, [adding]);
  function turn(open: boolean) {
    moved.current = true;
    setAdding(open);
  }
  return (
    <>
      {chosen.length > 0 && (
        <ul className="chosen">
          {chosen.map((id) => {
            const text = valueText(field, id, schemas);
            return (
              <li key={id}>
                {text}
                <button
                  type="button"
                  aria-label={t.common.removeThis(text)}
                  onClick={() => onChange(chosen.filter((other) => other !== id))}
                >
                  <span aria-hidden="true">✕</span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
      <div ref={box} className="stack tight">
        {adding ? (
          <>
            <LinkInput
              {...{ field, schemas }}
              label={t.schemas.addTo(label)}
              value=""
              error={null}
              onChange={(id) => {
                if (id && !chosen.includes(id)) onChange([...chosen, id]);
                turn(false);
              }}
            />
            <div>
              <Button onClick={() => turn(false)}>{t.common.cancel}</Button>
            </div>
          </>
        ) : (
          <div>
            <Button aria-label={t.schemas.addTo(label)} onClick={() => turn(true)}>
              <Icon name="plus" />
              {t.schemas.addValue}
            </Button>
          </div>
        )}
      </div>
    </>
  );
}

function AnyRecord(props: LinkInputProps) {
  const target = props.field.target!;
  const people = leadsToPeople(props.field);
  const { label } = useTarget(target);
  const [search, setSearch] = useState("");
  const found = useFound(props.field, search, props.value === "");
  const names = namesOf(props.field, props.schemas);
  const absence = useAbsences();
  // Nobody is refused for it.
  const withAbsence = (choice: Choice): Choice => {
    const note = props.field.target === USER ? absence(choice.id) : null;
    return note ? { ...choice, note } : choice;
  };
  const chosen = chosenIn(props);
  return (
    <Chooser
      {...chosen}
      value={chosen.value && withAbsence(chosen.value)}
      search={search}
      onSearch={setSearch}
      searchLabel={people ? t.schemas.people.search : t.links.search(label)}
      noMatch={people ? t.schemas.people.noMatch : t.links.noMatch}
      {...(people && { help: peopleHelp(props.field, props.schemas) })}
      found={found}
      choices={found.data?.map(withAbsence)}
      more={found.data?.length === SHOWN}
      onChange={(choice) => {
        const record = found.data?.find(({ id }) => id === choice?.id);
        if (record) names?.keep(target, record);
        props.onChange(choice?.id ?? "");
      }}
    />
  );
}

/** What every source shows of the one chosen. */
export function chosenIn({ field, label, value, schemas, error }: LinkInputProps) {
  return { label, optional: !field.required && !field.multiple, value: choiceOf(field, value, schemas), error };
}

function choiceOf(field: Field, value: string, schemas: ExtendedSchema[]): Choice | null {
  if (!value) return null;
  const record = linkedRecord(field, value, schemas);
  if (!record) return { id: value, name: record === null ? t.links.hidden : t.links.reading };
  return { id: value, name: record.name, note: record.archived ? t.links.archivedNote : null };
}

/** Where to choose from: all the records, unless a form says otherwise. */
export const LinkSource = createContext<ComponentType<LinkInputProps>>(AnyRecord);

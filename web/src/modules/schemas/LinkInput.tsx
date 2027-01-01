import { type ComponentType, createContext, createElement, useContext, useState } from "react";
import type { Field } from "../../api/types/Field.ts";
import { t } from "../../i18n/index.ts";
import { type Choice, Chooser } from "../records/Picker.tsx";
import { useTarget } from "./FieldText.tsx";
import { SHOWN, useFound } from "./found.ts";
import { peopleHelp } from "./People.tsx";
import { leadsToPeople } from "./people.ts";
import type { ExtendedSchema } from "./schema.ts";
import { linkedRecord, namesOf } from "./values.ts";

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

function AnyRecord(props: LinkInputProps) {
  const target = props.field.target!;
  const people = leadsToPeople(props.field);
  const { label } = useTarget(target);
  const [search, setSearch] = useState("");
  const found = useFound(props.field, search, props.value === "");
  const names = namesOf(props.field, props.schemas);
  return (
    <Chooser
      {...chosenIn(props)}
      search={search}
      onSearch={setSearch}
      searchLabel={people ? t.schemas.people.search : t.links.search(label)}
      noMatch={people ? t.schemas.people.noMatch : t.links.noMatch}
      {...(people && { help: peopleHelp(props.field, props.schemas) })}
      found={found}
      choices={found.data}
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
  return { label, optional: !field.required, value: choiceOf(field, value, schemas), error };
}

function choiceOf(field: Field, value: string, schemas: ExtendedSchema[]): Choice | null {
  if (!value) return null;
  const record = linkedRecord(field, value, schemas);
  if (!record) return { id: value, name: record === null ? t.links.hidden : t.links.reading };
  return { id: value, name: record.name, note: record.archived ? t.links.archivedNote : null };
}

/** Where to choose from: all the records, unless a form says otherwise. */
export const LinkSource = createContext<ComponentType<LinkInputProps>>(AnyRecord);

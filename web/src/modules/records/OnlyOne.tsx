/** What a single row of each record has: a badge where it is, a button to give it to another. */
import { useState } from "react";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { Button, ErrorNote, Select } from "../../ui/controls.tsx";
import type { ExtendedSchema } from "../schemas/schema.ts";
import type { RecordKind } from "./kind.ts";
import { leftBy, type RowValues, singlesOf, withTick } from "./onlyOne.ts";
import { useRecordChange } from "./queries.ts";

interface Props {
  /** Table of the rows, in the schemas. */
  target: string;
  schemas: ExtendedSchema[];
  row: RowValues;
}

/** What this row has. */
export const Badges = ({ target, schemas, row }: Props) =>
  singlesOf(target, schemas, row)
    .filter(({ ticked }) => ticked)
    .map(({ name, field }) => (
      <span key={name} className="chip customer">
        {named(field.labels)}
      </span>
    ));

/** For what this row does not have: it takes it from the one that does. */
export function UseFor({
  target,
  schemas,
  row,
  name,
  kind,
  edit,
  save,
}: Props & {
  /** What people know the row by. */
  name: string;
  kind: Pick<RecordKind<string>, "name">;
  edit: ScreenAction | undefined;
  save: (action: ScreenAction, values: ReturnType<typeof withTick>) => Promise<unknown>;
}) {
  const change = useRecordChange(kind, ({ tick, action }: Ticking) =>
    save(action, withTick(target, schemas, row, tick)),
  );
  if (!edit || edit.off) return null;
  return (
    <>
      {singlesOf(target, schemas, row)
        .filter(({ ticked }) => !ticked)
        .map((tick) => (
          <Button
            key={tick.name}
            writes
            aria-label={t.records.useThisFor(name, named(tick.field.labels))}
            busy={change.isPending}
            onClick={() => change.mutate({ tick, action: edit })}
          >
            {t.records.useFor(named(tick.field.labels))}
          </Button>
        ))}
      <ErrorNote error={change.error} />
    </>
  );
}

interface Ticking {
  tick: ReturnType<typeof singlesOf>[number];
  action: ScreenAction;
}

export interface NamedRow extends RowValues {
  id: string;
  name: string;
}

/**
 * Before a row is removed: which one takes over what one of them always has. `others`: the
 * other rows of the record.
 */
export function useReplacements({ target, schemas, row, others }: Props & { others: NamedRow[] }) {
  const [chosen, setChosen] = useState<Record<string, string>>({});
  const left = leftBy(target, schemas, row, others);
  const query = new URLSearchParams(
    left.flatMap(({ name }) => (chosen[name] ? [[`replacement.${name}`, chosen[name]]] : [])),
  ).toString();
  return {
    /** After the address of the row. */
    query: query && `?${query}`,
    inputs: (error: unknown) =>
      left.map(({ name, field, rows }) => (
        <Select
          key={name}
          label={t.records.goesTo(named(field.labels))}
          value={chosen[name] ?? ""}
          onChange={(id) => setChosen({ ...chosen, [name]: id })}
          options={[
            { value: "", label: t.objects.choose },
            ...rows.map(({ id, name }) => ({ value: id, label: name })),
          ]}
          error={problemOf(error, `replacement.${name}`)}
        />
      )),
    /** Whether an answer of the server is told under one of them. */
    tells: (error: unknown) => left.some(({ name }) => problemOf(error, `replacement.${name}`) !== null),
  };
}

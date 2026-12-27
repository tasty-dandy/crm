import { useState } from "react";
import { Button, LoadFailure, Loading } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import type { RecordKind } from "./kind.ts";
import { useRecords } from "./queries.ts";
import { SearchBox } from "./SearchBox.tsx";
import { t } from "../../i18n/index.ts";

export interface Choice {
  id: string;
  name: string;
  /** Tells apart those with the same name. */
  note?: string | null;
}

const SHOWN = 6;

/** Finds one record of a type, among all of them. */
export function Picker<Item extends { id: string }>({
  kind,
  label,
  optional,
  search: searchLabel,
  noMatch,
  choiceOf,
  value,
  onChange,
  error,
}: {
  kind: RecordKind<string>;
  label: string;
  optional?: boolean;
  search: string;
  noMatch: string;
  choiceOf: (item: Item) => Choice;
  value: Choice | null;
  onChange: (choice: Choice | null) => void;
  error?: string | null;
}) {
  const [search, setSearch] = useState("");
  const query = new URLSearchParams({ limit: String(SHOWN) });
  if (search) query.set("search", search);
  const found = useRecords<{ items: Item[]; total: number }>(
    kind,
    query.toString(),
    value === null,
  );
  const choices = found.data?.items.map(choiceOf) ?? [];
  return (
    <fieldset>
      <legend>
        {label}
        {optional && <span className="optional"> {t.common.optional}</span>}
      </legend>
      {value ? (
        <div className="choice">
          <span className="lines grow">
            <strong>{value.name}</strong>
            {value.note && <span className="muted">{value.note}</span>}
          </span>
          <Button onClick={() => onChange(null)}>{t.common.change}</Button>
        </div>
      ) : (
        <>
          <SearchBox label={searchLabel} value={search} onChange={setSearch} />
          {found.error ? (
            <LoadFailure error={found.error} retry={() => void found.refetch()} />
          ) : !found.data ? (
            <Loading />
          ) : choices.length === 0 ? (
            <p className="muted">{noMatch}</p>
          ) : (
            <ul className={`choices ${found.isPlaceholderData ? "stale" : ""}`}>
              {choices.map((choice) => (
                <li key={choice.id}>
                  <button type="button" className="choice" onClick={() => onChange(choice)}>
                    <span className="lines grow">
                      <strong>{choice.name}</strong>
                      {choice.note && <span className="muted">{choice.note}</span>}
                    </span>
                    <Icon name="plus" />
                  </button>
                </li>
              ))}
              {found.data.total > SHOWN && (
                <li className="muted">{t.records.refineSearch}</li>
              )}
            </ul>
          )}
        </>
      )}
      {error && <span className="error">{error}</span>}
    </fieldset>
  );
}

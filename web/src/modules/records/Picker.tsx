import { useEffect, useRef, useState } from "react";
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

interface Chosen {
  label: string;
  optional?: boolean;
  value: Choice | null;
  onChange: (choice: Choice | null) => void;
  error?: string | null;
  /** What to know before choosing. */
  help?: string;
}

/** Finds one record of a type, among all of them. */
export function Picker<Item extends { id: string }>({
  kind,
  search: searchLabel,
  choiceOf,
  except,
  ...props
}: Chosen & {
  kind: RecordKind<string>;
  search: string;
  noMatch: string;
  choiceOf: (item: Item) => Choice;
  /** Id of the one that looks for another. */
  except?: string;
}) {
  const [search, setSearch] = useState("");
  const query = new URLSearchParams({ limit: String(SHOWN) });
  if (search) query.set("search", search);
  const found = useRecords<{ items: Item[]; total: number }>(
    kind,
    query.toString(),
    props.value === null,
  );
  return (
    <Chooser
      {...props}
      search={search}
      onSearch={setSearch}
      searchLabel={searchLabel}
      found={found}
      choices={found.data?.items.filter(({ id }) => id !== except).map(choiceOf)}
      more={(found.data?.total ?? 0) > SHOWN}
    />
  );
}

/** What is chosen, or what is found to choose from. */
export function Chooser({
  label,
  optional,
  search,
  onSearch,
  searchLabel,
  noMatch,
  found,
  choices,
  more = false,
  value,
  onChange,
  error,
  help,
}: Chosen & {
  search: string;
  onSearch: (search: string) => void;
  searchLabel: string;
  noMatch: string;
  /** How the search goes. */
  found: { error: unknown; isPlaceholderData: boolean; refetch: () => unknown };
  /** None until they are read. */
  choices: Choice[] | undefined;
  /** Others match, that are not shown. */
  more?: boolean;
}) {
  const box = useRef<HTMLFieldSetElement>(null);
  // What had the focus goes away with each choice.
  const moved = useRef(false);
  const chosen = value?.id;
  useEffect(() => {
    if (!moved.current) return;
    moved.current = false;
    box.current?.querySelector<HTMLElement>(chosen ? "button" : "input")?.focus();
  }, [chosen]);
  function choose(choice: Choice | null) {
    moved.current = true;
    onChange(choice);
  }
  return (
    <fieldset ref={box}>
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
          <Button onClick={() => choose(null)}>{t.common.change}</Button>
        </div>
      ) : (
        <>
          <SearchBox label={searchLabel} value={search} onChange={onSearch} />
          {found.error ? (
            <LoadFailure error={found.error} retry={() => void found.refetch()} />
          ) : !choices ? (
            <Loading />
          ) : choices.length === 0 ? (
            <output className="muted">{noMatch}</output>
          ) : (
            <ul className={`choices ${found.isPlaceholderData ? "stale" : ""}`}>
              {choices.map((choice) => (
                <li key={choice.id}>
                  <button type="button" className="choice" onClick={() => choose(choice)}>
                    <span className="lines grow">
                      <strong>{choice.name}</strong>
                      {choice.note && <span className="muted">{choice.note}</span>}
                    </span>
                    <Icon name="plus" />
                  </button>
                </li>
              ))}
              {more && <li className="muted">{t.records.refineSearch}</li>}
            </ul>
          )}
        </>
      )}
      {help && <span className="muted">{help}</span>}
      {error && <span className="error">{error}</span>}
    </fieldset>
  );
}

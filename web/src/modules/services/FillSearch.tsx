/** Searching with the service of a table, to fill in something new. */
import { useState } from "react";
import type { FillProposal } from "../../api/types/FillProposal.ts";
import type { FillView } from "../../api/types/FillView.ts";
import { ApiError } from "../../api/error.ts";
import { t } from "../../i18n/index.ts";
import { messageOf } from "../../i18n/messages.ts";
import { named } from "../../i18n/names.ts";
import { Labeled } from "../../ui/controls.tsx";
import { useSettled } from "../../ui/useSettled.ts";
import { useFills, useFound } from "./queries.ts";
import "./services.css";

/** Below, a site would find anything. */
const LEAST = 3;

interface Props {
  /** Name of the table in the schemas. */
  target: string;
  onChoose: (result: FillProposal) => void;
}

/** Nothing when no service fills this table: then, or if it cannot be told, people type. */
export function FillSearch({ target, onChoose }: Props) {
  const fill = useFills().data?.find((one) => one.target === target);
  return fill ? <Search fill={fill} target={target} onChoose={onChoose} /> : null;
}

function Search({ fill, target, onChoose }: Props & { fill: FillView }) {
  const [text, setText] = useState("");
  const [byHand, setByHand] = useState(false);
  /** The text once something was chosen: nothing is searched until it changes. */
  const [chosen, setChosen] = useState<string | null>(null);
  const typed = text.trim();
  const settled = useSettled(typed);
  const asked = !byHand && typed.length >= LEAST && typed !== chosen;
  const found = useFound(target, asked && settled === typed ? typed : null);
  const texts = t.services;
  if (byHand) {
    return (
      <div>
        <button type="button" className="link" onClick={() => setByHand(false)}>
          {named(fill.labels)}
        </button>
      </div>
    );
  }
  const waiting = asked && (settled !== typed || found.isFetching);
  return (
    <div className="stack tight">
      <Labeled label={named(fill.labels)}>
        {(attributes) => (
          <input
            {...attributes}
            type="search"
            autoComplete="off"
            placeholder={named(fill.input)}
            value={text}
            onChange={({ target: { value } }) => setText(value)}
            onKeyDown={(event) => {
              // Nothing is saved from here.
              if (event.key === "Enter") event.preventDefault();
            }}
          />
        )}
      </Labeled>
      {asked && !waiting && (found.data?.length ?? 0) > 0 && (
        <ul className="found" aria-label={texts.proposals}>
          {found.data!.map((result, index) => (
            // They never move: another search has others.
            // oxlint-disable-next-line react/no-array-index-key
            <li key={index}>
              <button
                type="button"
                onClick={() => {
                  onChoose(result);
                  setText(result.title);
                  setChosen(result.title.trim());
                }}
              >
                {result.title}
              </button>
            </li>
          ))}
        </ul>
      )}
      <output>{told()}</output>
      <div>
        <button type="button" className="link" onClick={() => setByHand(true)}>
          {texts.byHand}
        </button>
      </div>
    </div>
  );

  function told() {
    if (chosen !== null && typed === chosen) return <span className="muted">{texts.filled}</span>;
    if (!asked) return null;
    if (waiting) return <span className="muted">{texts.searching}</span>;
    if (found.error) {
      // Why is told to whoever sets the service.
      const { error } = found;
      const often = error instanceof ApiError && error.reason?.reason === "service_too_many_calls";
      return (
        <span className="error">
          {often ? messageOf(error) : texts.silent} {texts.typeInstead}
        </span>
      );
    }
    if (found.data?.length === 0) return <span className="muted">{texts.nothingFound}</span>;
    return null;
  }
}

/**
 * Composes a text with holes: words, and informations that take their place in them. It knows
 * nothing of what the text is for, so that anything that needs one can use it.
 */
import { type KeyboardEvent, useEffect, useId, useRef, useState } from "react";
import type { ServiceField } from "../../api/types/ServiceField.ts";
import type { TextLook } from "../../api/types/TextLook.ts";
import type { TextPart } from "../../api/types/TextPart.ts";
import { t } from "../../i18n/index.ts";
import { Button, Select, TextInput } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import type { Source } from "./actions.ts";
import {
  type Caret,
  changedHole,
  gathered,
  looksOf,
  rankOf,
  type Spread,
  spread,
  withHole,
  withoutHole,
  withTyped,
} from "./texts.ts";
import "./workflows.css";

/** An information that a hole can show. */
export interface Insertable extends Source {
  type: ServiceField["type"];
}

/** « Compte · Nom ». */
export const holeName = (insertables: Insertable[], source: string): string => {
  const found = insertables.find(({ key }) => key === source);
  return found ? `${found.group} · ${found.label}` : t.workflows.notThere;
};

export function Composer({
  label,
  parts,
  insertables,
  readOnly = false,
  problem,
  onChange,
}: {
  label: string;
  parts: TextPart[];
  insertables: Insertable[];
  readOnly?: boolean;
  /** What is wrong with the whole text, or with one of its parts: « [1] ». */
  problem: (part: string) => string | null;
  onChange: (parts: TextPart[]) => void;
}) {
  const texts = t.workflows.texts;
  const id = useId();
  const box = useRef<HTMLFieldSetElement>(null);
  const all = spread(parts);
  const [chosen, setChosen] = useState<number | null>(null);
  const [inserting, setInserting] = useState(false);
  const [source, setSource] = useState("");
  // Where the next hole goes, even once the cursor has left.
  const caret = useRef<Caret | null>(null);
  // What takes the focus once it is there.
  const next = useRef<{ typed: number; at: number } | { hole: number } | null>(null);
  useEffect(() => {
    const to = next.current;
    if (!to || !box.current) return;
    next.current = null;
    if ("hole" in to) {
      box.current.querySelectorAll<HTMLElement>(".composer-hole")[to.hole]?.focus();
      return;
    }
    const typed = box.current.querySelectorAll("textarea")[to.typed];
    typed?.focus();
    typed?.setSelectionRange(to.at, to.at);
  });
  const change = (next: Spread) => onChange(gathered(next));
  const focusTyped = (place: number, at: number) => {
    const typed = box.current?.querySelectorAll("textarea")[place];
    typed?.focus();
    typed?.setSelectionRange(at, at);
  };
  const focusHole = (place: number) =>
    box.current?.querySelectorAll<HTMLElement>(".composer-hole")[place]?.focus();

  const insert = () => {
    const last = all.typed.length - 1;
    const known = caret.current;
    const at =
      known && known.place <= last
        ? known
        : { place: last, from: all.typed[last]!.length, to: all.typed[last]!.length };
    const type = insertables.find(({ key }) => key === source)?.type ?? "text";
    change(withHole(all, at, { source, look: looksOf(type)[0]!, otherwise: null }));
    setChosen(at.place);
    setInserting(false);
    setSource("");
    next.current = { typed: at.place + 1, at: 0 };
    caret.current = { place: at.place + 1, from: 0, to: 0 };
  };
  const remove = (place: number) => {
    const at = all.typed[place]!.length;
    change(withoutHole(all, place));
    setChosen(null);
    next.current = { typed: place, at };
    caret.current = { place, from: at, to: at };
  };

  const inTyped = (event: KeyboardEvent<HTMLTextAreaElement>, place: number) => {
    const { selectionStart: from, selectionEnd: to, value } = event.currentTarget;
    const [atStart, atEnd] = [from === 0 && to === 0, from === value.length && to === from];
    if (event.key === "Enter") {
      event.preventDefault();
    } else if (atStart && place > 0 && (event.key === "ArrowLeft" || event.key === "Backspace")) {
      // Erasing chooses it first: nothing goes away by surprise.
      event.preventDefault();
      setChosen(place - 1);
      focusHole(place - 1);
    } else if (
      atEnd &&
      place < all.holes.length &&
      (event.key === "ArrowRight" || event.key === "Delete")
    ) {
      event.preventDefault();
      setChosen(place);
      focusHole(place);
    }
  };
  const inHole = (event: KeyboardEvent, place: number) => {
    if (event.key === "ArrowLeft") focusTyped(place, all.typed[place]!.length);
    else if (event.key === "ArrowRight") focusTyped(place + 1, 0);
    else if (event.key === "Backspace" || event.key === "Delete") remove(place);
    else return;
    event.preventDefault();
  };

  const problemOf = (place: number) => problem(`[${rankOf(all, place)}]`);
  const refused = all.holes.findIndex((_, place) => problemOf(place));
  const words = gathered(all).findIndex((part, rank) => "text" in part && problem(`[${rank}]`));
  const error = problem("") ?? (words < 0 ? null : problem(`[${words}]`));
  const hole = chosen === null ? undefined : all.holes[chosen];
  const nameOf = (source: string) => holeName(insertables, source);
  return (
    <div className="field">
      <span id={id} className="composer-label">
        {label}
      </span>
      <fieldset
        ref={box}
        aria-labelledby={id}
        aria-describedby={error ? `${id}-note` : undefined}
        className={`composer ${error ? "refused" : ""}`}
      >
        {all.typed.map((text, place) => (
          // Parts have no identity of their own.
          // oxlint-disable-next-line react/no-array-index-key
          <span key={place} className="composer-part">
            <textarea
              rows={1}
              // For the browsers that do not size it by what is in it.
              cols={Math.max(1, text.length)}
              aria-label={all.typed.length === 1 ? label : texts.part(label, place + 1)}
              value={text}
              readOnly={readOnly}
              autoComplete="off"
              onKeyDown={(event) => inTyped(event, place)}
              onSelect={({ currentTarget: { selectionStart: from, selectionEnd: to } }) => {
                caret.current = { place, from, to };
              }}
              onChange={({ target }) => change(withTyped(all, place, target.value))}
            />
            {all.holes[place] && (
              <button
                type="button"
                className={`composer-hole ${problemOf(place) ? "refused" : ""}`}
                aria-pressed={chosen === place}
                onKeyDown={(event) => !readOnly && inHole(event, place)}
                onClick={() => setChosen(chosen === place ? null : place)}
              >
                {nameOf(all.holes[place].source)}
              </button>
            )}
          </span>
        ))}
      </fieldset>
      {error && (
        <span id={`${id}-note`} className="error">
          {error}
        </span>
      )}
      {refused >= 0 && refused !== chosen && (
        <span className="error">
          {texts.holeRefused(nameOf(all.holes[refused]!.source), problemOf(refused)!)}
        </span>
      )}
      {hole && (
        <Hole
          key={chosen}
          name={nameOf(hole.source)}
          looks={looksOf(insertables.find(({ key }) => key === hole.source)?.type ?? "text")}
          look={hole.look}
          otherwise={hole.otherwise ?? ""}
          error={problemOf(chosen!)}
          onChange={(more) => change(changedHole(all, chosen!, more))}
          onRemove={() => remove(chosen!)}
        />
      )}
      {!readOnly &&
        (inserting ? (
          <div className="composer-insert">
            <Select
              label={texts.information}
              value={source}
              options={[
                { value: "", label: t.workflows.toChoose },
                ...insertables.map(({ key, label, group }) => ({ value: key, label, group })),
              ]}
              onChange={setSource}
            />
            <div className="row">
              <Button primary idle={!source} onClick={insert}>
                {texts.insert}
              </Button>
              <Button onClick={() => setInserting(false)}>{t.common.cancel}</Button>
            </div>
          </div>
        ) : (
          <div>
            <Button onClick={() => setInserting(true)}>
              <Icon name="plus" size={16} /> {texts.insertOne}
            </Button>
          </div>
        ))}
    </div>
  );
}

/** How a hole is written, and what is there without it. */
function Hole({
  name,
  looks,
  look,
  otherwise,
  error,
  onChange,
  onRemove,
}: {
  name: string;
  looks: TextLook[];
  look: TextLook;
  otherwise: string;
  error: string | null;
  onChange: (more: { look: TextLook } | { otherwise: string | null }) => void;
  onRemove: () => void;
}) {
  const texts = t.workflows.texts;
  return (
    <fieldset className="composer-settings">
      <legend>{texts.hole(name)}</legend>
      {error && <p className="error">{error}</p>}
      <div className="composer-two">
        <Select
          label={texts.look}
          value={look}
          // What was chosen stays: the server says why it cannot be.
          options={(looks.includes(look) ? looks : [look, ...looks]).map((one) => ({
            value: one,
            label: texts.looks[one],
          }))}
          onChange={(look) => onChange({ look: look as TextLook })}
        />
        <TextInput
          label={texts.ifEmpty}
          value={otherwise}
          help={texts.ifEmptyHelp}
          autoComplete="off"
          onChange={(text) => onChange({ otherwise: text || null })}
        />
      </div>
      <div>
        <Button onClick={onRemove}>{texts.removeHole}</Button>
      </div>
    </fieldset>
  );
}

/** Where a formula is made, piece by piece, and tried on real records. */
import { type ReactNode, useId, useState } from "react";
import type { FieldType } from "../../../api/types/FieldType.ts";
import type { FormulaChoices } from "../../../api/types/FormulaChoices.ts";
import type { FormulaComparison } from "../../../api/types/FormulaComparison.ts";
import type { FormulaFunctionName } from "../../../api/types/FormulaFunctionName.ts";
import type { FormulaPiece } from "../../../api/types/FormulaPiece.ts";
import type { FormulaSign } from "../../../api/types/FormulaSign.ts";
import type { FormulaTried } from "../../../api/types/FormulaTried.ts";
import type { TriedRecord } from "../../../api/types/TriedRecord.ts";
import type { TriedValue } from "../../../api/types/TriedValue.ts";
import { ApiError } from "../../../api/error.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named } from "../../../i18n/names.ts";
import { Button, Dialog, ErrorNote } from "../../../ui/controls.tsx";
import { list } from "../../../ui/format.ts";
import {
  added,
  after,
  choicePiece,
  type Cursor,
  FUNCTIONS,
  functionPiece,
  isIn,
  moved,
  numberTyped,
  type Path,
  pathText,
  piecesAt,
  removed,
  SIGNS,
  takesMore,
  withPiece,
} from "./pieces.ts";
import { useFormulaChoices, useFormulaTrial } from "./queries.ts";
import { fieldName, fieldOf, isAlone, numberText, pieceText, resultText } from "./text.ts";

interface Props {
  /** The table, in the schemas. */
  target: string;
  /** The field, if it is there already. */
  field: string | null;
  type: FieldType;
  name: string;
  formula: FormulaPiece[];
  onUse: (formula: FormulaPiece[]) => void;
  onClose: () => void;
}

const COMPARISONS = Object.keys({
  is: 0,
  is_not: 0,
  above: 0,
  at_least: 0,
  below: 0,
  at_most: 0,
  empty: 0,
  filled: 0,
} satisfies Record<FormulaComparison, number>) as FormulaComparison[];

export function Composer({ target, field, type, name, formula: saved, onUse, onClose }: Props) {
  const texts = t.formulas;
  const choices = useFormulaChoices(target, field, true);
  const [formula, setFormula] = useState(saved);
  const [cursor, setCursor] = useState<Cursor>({ path: [], rank: saved.length });
  /** The piece before the cursor, when it was pointed at. */
  const [chosen, setChosen] = useState(false);
  const tried = useFormulaTrial(target, { field, type, formula });
  const refused = formula.length > 0 && !tried.waits ? tried.error : null;
  const add = (piece: FormulaPiece) => {
    setFormula(added(formula, cursor, piece));
    setCursor(after(piece, cursor));
    setChosen(false);
  };
  const pieces = piecesAt(formula, cursor.path);
  const selected = chosen ? pieces[cursor.rank - 1] : undefined;
  const remove = (at: Cursor) => {
    setFormula(removed(formula, at));
    setCursor({ ...at, rank: at.rank - 1 });
    setChosen(false);
  };
  const move = (by: 1 | -1) => {
    setFormula(moved(formula, cursor, by));
    setCursor({ ...cursor, rank: cursor.rank + by });
  };
  const making: Making = {
    formula,
    choices: choices.data,
    cursor,
    chosen,
    wrong: refused instanceof ApiError ? refused.field : null,
    setFormula,
    goTo(cursor, chosen) {
      setCursor(cursor);
      setChosen(chosen);
    },
    remove,
  };
  return (
    <Dialog title={texts.title(name)} onClose={onClose}>
      <div className="formula-maker">
        <Sequence of={making} path={[]} label={texts.formula} />
        <div className="formula-tools">
          <FieldMenu choices={choices.data} onChoose={add} />
          <Button onClick={() => add({ kind: "number", value: "" })}>{texts.addNumber}</Button>
          <span className="formula-signs">
            {(Object.keys(SIGNS) as FormulaSign[]).map((sign) => (
              <Button key={sign} aria-label={texts.signs[sign]} onClick={() => add({ kind: "sign", sign })}>
                {SIGNS[sign]}
              </Button>
            ))}
            <Button aria-label={texts.open} onClick={() => add({ kind: "open" })}>
              (
            </Button>
            <Button aria-label={texts.close} onClick={() => add({ kind: "close" })}>
              )
            </Button>
          </span>
          <Button onClick={() => add(choicePiece())}>{texts.choice}</Button>
          <FunctionMenu onChoose={add} />
        </div>
        {selected && (
          <div className="formula-piece">
            <strong>{pieceText(selected, choices.data)}</strong>
            {selected.kind === "field" && canBeZero(choices.data, selected) && (
              <label>
                <input
                  type="checkbox"
                  checked={selected.empty_is_zero}
                  onChange={(event) =>
                    setFormula(
                      withPiece(formula, cursor.path, cursor.rank - 1, {
                        ...selected,
                        empty_is_zero: event.target.checked,
                      }),
                    )
                  }
                />{" "}
                {fieldOf(choices.data, selected)?.kind === "text" ? texts.emptyIsNoText : texts.emptyIsZero}
              </label>
            )}
            <Button idle={cursor.rank <= 1} onClick={() => move(-1)}>
              {texts.earlier}
            </Button>
            <Button idle={cursor.rank >= pieces.length} onClick={() => move(1)}>
              {texts.later}
            </Button>
            <Button onClick={() => remove(cursor)}>{t.common.remove}</Button>
          </div>
        )}
        <ErrorNote error={choices.error} />
        <output className={refused ? "error" : "muted"}>
          {formula.length === 0 ? texts.start : refused && messageOf(refused)}
        </output>
        {formula.length > 0 && !tried.error && tried.data && <Tried tried={tried.data} waits={tried.waits} isDate={type === "date"} />}
        <div className="row">
          <Button primary idle={formula.length === 0 || refused !== null} onClick={() => onUse(formula)}>
            {texts.use}
          </Button>
          <Button onClick={onClose}>{t.common.cancel}</Button>
        </div>
      </div>
    </Dialog>
  );
}

/** Nothing counts for a date, or for a yes or no. */
function canBeZero(choices: FormulaChoices | undefined, piece: FormulaPiece) {
  const kind = fieldOf(choices, piece)?.kind;
  return kind === "number" || kind === "text";
}

interface Making {
  formula: FormulaPiece[];
  choices: FormulaChoices | undefined;
  cursor: Cursor;
  chosen: boolean;
  /** What the server refuses, in its words. */
  wrong: string | null;
  setFormula: (formula: FormulaPiece[]) => void;
  goTo: (cursor: Cursor, chosen: boolean) => void;
  remove: (cursor: Cursor) => void;
}

interface SequenceProps {
  of: Making;
  path: Path;
  /** What it is for. */
  label: string;
}

/** Pieces that follow each other. What is added next goes where the cursor is. */
function Sequence({ of, path, label }: SequenceProps) {
  const id = useId();
  const pieces = piecesAt(of.formula, path);
  const here = isIn(path, of.cursor);
  const atEnd = here && !of.chosen && of.cursor.rank === pieces.length;
  const isWrong = of.wrong === pathText(path);
  return (
    <span className={path.length === 0 ? "formula-box whole" : "formula-box"} data-wrong={isWrong || undefined}>
      <span id={id} className={path.length === 0 ? "visually-hidden" : "formula-label"}>
        {label}
      </span>
      {pieces.map((piece, rank) => (
        // They have no identity of their own, and every input is controlled.
        // oxlint-disable-next-line react/no-array-index-key
        <Piece key={rank} of={of} path={path} rank={rank} piece={piece} />
      ))}
      <button
        type="button"
        className="formula-end"
        aria-label={t.formulas.addHere(label)}
        aria-pressed={atEnd}
        onClick={() => of.goTo({ path, rank: pieces.length }, false)}
      >
        {pieces.length === 0 ? "…" : ""}
      </button>
    </span>
  );
}

function Piece({ of, path, rank, piece }: { of: Making; path: Path; rank: number; piece: FormulaPiece }) {
  const at = { path, rank: rank + 1 };
  const isWrong = of.wrong === pathText([...path, rank]);
  const text = pieceText(piece, of.choices);
  const set = (piece: FormulaPiece) => of.setFormula(withPiece(of.formula, path, rank, piece));
  const chip = (children: ReactNode, name?: string) => (
    <button
      type="button"
      className={`formula-chip ${piece.kind}`}
      aria-pressed={of.chosen && isIn(path, of.cursor) && of.cursor.rank === at.rank}
      data-wrong={isWrong || undefined}
      {...(name && { "aria-label": name })}
      onClick={() => of.goTo(at, true)}
      onKeyDown={(event) => {
        if (event.key !== "Delete" && event.key !== "Backspace") return;
        event.preventDefault();
        of.remove(at);
      }}
    >
      {children}
    </button>
  );
  const input = (value: string, type: "text" | "date", label: string, onType: (text: string) => void) => (
    <input
      type={type}
      className="formula-input"
      aria-label={label}
      data-wrong={isWrong || undefined}
      {...(piece.kind === "number" && { inputMode: "decimal" as const })}
      // Just added: it is what is typed next.
      // oxlint-disable-next-line jsx-a11y/no-autofocus
      autoFocus={value === ""}
      value={value}
      onFocus={() => of.goTo(at, true)}
      onChange={(event) => onType(event.target.value)}
    />
  );
  const texts = t.formulas;
  switch (piece.kind) {
    case "number":
      return input(numberText(piece.value), "text", texts.number, (text) => set({ ...piece, value: numberTyped(text) }));
    case "text":
      return input(piece.value, "text", texts.text, (value) => set({ ...piece, value }));
    case "date":
      return input(piece.value, "date", texts.date, (value) => set({ ...piece, value }));
    case "yes_no":
      return (
        <select
          className="formula-input"
          aria-label={texts.yesNo}
          value={String(piece.value)}
          onFocus={() => of.goTo(at, true)}
          onChange={(event) => set({ ...piece, value: event.target.value === "true" })}
        >
          <option value="true">{t.common.yes}</option>
          <option value="false">{t.common.no}</option>
        </select>
      );
    case "function": {
      const names: readonly string[] = texts.takes[piece.name];
      return (
        <span className="formula-group">
          {chip(texts.functions[piece.name], text)}
          {piece.of.map((_, index) => (
            <Sequence
              // oxlint-disable-next-line react/no-array-index-key
              key={index}
              of={of}
              path={[...path, rank, "of", index]}
              label={names[index] ?? texts.another(index + 1)}
            />
          ))}
          {takesMore(piece.name) && (
            <Button
              onClick={() => {
                set({ ...piece, of: [...piece.of, []] });
                of.goTo({ path: [...path, rank, "of", piece.of.length], rank: 0 }, false);
              }}
            >
              {texts.addValue}
            </Button>
          )}
          {takesMore(piece.name) && piece.of.length > 2 && (
            <Button
              onClick={() => {
                set({ ...piece, of: piece.of.slice(0, -1) });
                of.goTo(at, true);
              }}
            >
              {texts.removeValue}
            </Button>
          )}
        </span>
      );
    }
    case "if":
      return (
        <span className="formula-group choice">
          <span className="formula-line">
            {chip(texts.if, text)}
            <Condition of={of} path={[...path, rank]} piece={piece} onChange={set} />
          </span>
          <Sequence of={of} path={[...path, rank, "then"]} label={texts.so} />
          <Sequence of={of} path={[...path, rank, "otherwise"]} label={texts.otherwise} />
        </span>
      );
    default:
      return chip(text, piece.kind === "sign" ? texts.signs[piece.sign] : undefined);
  }
}

/** No guard has an empty key. */
const COMPARE = "";

function Condition({
  of,
  path,
  piece,
  onChange,
}: {
  of: Making;
  path: Path;
  piece: Extract<FormulaPiece, { kind: "if" }>;
  onChange: (piece: FormulaPiece) => void;
}) {
  const texts = t.formulas;
  const { when } = piece;
  const guards = of.choices?.guards ?? [];
  const guard = when.kind === "guard" ? when.guard : COMPARE;
  return (
    <>
      {(guards.length > 0 || guard !== COMPARE) && (
        <select
          className="formula-input"
          aria-label={texts.condition}
          value={guard}
          onChange={({ target: { value } }) => {
            // The cursor may be in what is no longer there.
            of.goTo({ path: [...path, "then"], rank: piece.then.length }, false);
            onChange({
              ...piece,
              when:
                value === COMPARE
                  ? { kind: "compare", left: [], is: "is", right: [] }
                  : { kind: "guard", guard: value },
            });
          }}
        >
          <option value={COMPARE}>{texts.compare}</option>
          <optgroup label={texts.guards}>
            {guards.map(({ key, labels }) => (
              <option key={key} value={key}>
                {named(labels)}
              </option>
            ))}
            {guard !== COMPARE && !guards.some(({ key }) => key === guard) && <option value={guard}>{guard}</option>}
          </optgroup>
        </select>
      )}
      {when.kind === "compare" && (
        <>
          <Sequence of={of} path={[...path, "when", "left"]} label={texts.compared} />
          <select
            className="formula-input"
            aria-label={texts.comparison}
            value={when.is}
            onChange={({ target }) => {
              const is = target.value as FormulaComparison;
              if (isAlone(is)) of.goTo({ path: [...path, "then"], rank: piece.then.length }, false);
              onChange({ ...piece, when: { ...when, is, ...(isAlone(is) && { right: [] }) } });
            }}
          >
            {COMPARISONS.map((is) => (
              <option key={is} value={is}>
                {texts.comparisons[is]}
              </option>
            ))}
          </select>
          {!isAlone(when.is) && <Sequence of={of} path={[...path, "when", "right"]} label={texts.comparedTo} />}
        </>
      )}
    </>
  );
}

function FieldMenu({
  choices,
  onChoose,
}: {
  choices: FormulaChoices | undefined;
  onChoose: (piece: FormulaPiece) => void;
}) {
  const fields = choices?.fields ?? [];
  const links = [...new Set(fields.map(({ link }) => link))];
  return (
    <select
      className="formula-menu"
      aria-label={t.formulas.addField}
      disabled={fields.length === 0}
      value=""
      onChange={({ target }) => {
        const { link, key } = fields[Number(target.value)]!;
        onChoose({ kind: "field", link, key, empty_is_zero: false });
      }}
    >
      <option value="">{t.formulas.addField}</option>
      {links.map((link) => {
        const first = fields.find((one) => one.link === link)!;
        const title = first.through ? named(first.through) : link === null ? t.formulas.thisRecord : t.formulas.itsRecord;
        return (
          <optgroup key={link} label={title}>
            {fields.map((one, index) =>
              one.link === link ? (
                <option key={one.key} value={index}>
                  {named(one.labels)}
                </option>
              ) : null,
            )}
          </optgroup>
        );
      })}
    </select>
  );
}

const VALUES = {
  text: { kind: "text", value: "" },
  date: { kind: "date", value: "" },
  today: { kind: "today" },
  yesNo: { kind: "yes_no", value: true },
} satisfies Record<string, FormulaPiece>;

function FunctionMenu({ onChoose }: { onChoose: (piece: FormulaPiece) => void }) {
  const texts = t.formulas;
  return (
    <select
      className="formula-menu"
      aria-label={texts.more}
      value=""
      onChange={({ target: { value } }) =>
        onChoose(
          value in VALUES
            ? VALUES[value as keyof typeof VALUES]
            : functionPiece(value as FormulaFunctionName),
        )
      }
    >
      <option value="">{texts.more}</option>
      <optgroup label={texts.moreFunctions}>
        {FUNCTIONS.map((name) => (
          <option key={name} value={name}>
            {texts.functions[name]}
          </option>
        ))}
      </optgroup>
      <optgroup label={texts.moreValues}>
        {(Object.keys(VALUES) as (keyof typeof VALUES)[]).map((key) => (
          <option key={key} value={key}>
            {texts[key]}
          </option>
        ))}
      </optgroup>
    </select>
  );
}

/** What it gives for some records. */
function Tried({
  tried: { reads, records, masked, replaced },
  waits,
  isDate,
}: {
  tried: FormulaTried;
  waits: boolean;
  /** What it gives. */
  isDate: boolean;
}) {
  const texts = t.formulas;
  return (
    <>
      {records.length === 0 ? (
        <p className="muted">{texts.noRecord}</p>
      ) : (
        <div className="inner-table plain">
          <table aria-busy={waits}>
            <thead>
              <tr>
                <th scope="col">{texts.trial}</th>
                {reads.map((read) => (
                  <th key={`${read.link} ${read.key}`} scope="col">
                    {fieldName(read)}
                  </th>
                ))}
                <th scope="col">{texts.result}</th>
              </tr>
            </thead>
            <tbody>
              {records.map((record) => (
                <tr key={record.id}>
                  <th scope="row">{record.name}</th>
                  {reads.map((read, index) => (
                    <td key={`${read.link} ${read.key}`}>
                      <Shown value={record.values[index]!} isDate={read.kind === "date"} />
                    </td>
                  ))}
                  <td>
                    <strong>
                      <Shown value={record.result} isDate={isDate} />
                    </strong>
                    <Missing record={record} reads={reads} />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {replaced > 0 && <p className="warning">{texts.replaced(replaced)}</p>}
      {masked.length > 0 && <p className="warning">{texts.masked(masked.map(named))}</p>}
    </>
  );
}

function Missing({ record, reads }: { record: TriedRecord } & Pick<FormulaTried, "reads">) {
  if (record.missing.length === 0) return null;
  return (
    <span className="muted"> {t.formulas.missing(list(record.missing.map((rank) => fieldName(reads[rank]!))))}</span>
  );
}

function Shown({ value, isDate }: { value: TriedValue; isDate: boolean }) {
  if (value.state === "masked") return <span className="muted">{t.formulas.isMasked}</span>;
  if (value.state === "hidden") return <span className="muted">{t.formulas.isHidden}</span>;
  if (value.value === null) return <span className="muted">{t.formulas.nothing}</span>;
  return resultText(value.value, isDate);
}

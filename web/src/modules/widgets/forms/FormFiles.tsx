/** The code of a form: written here, or in files dropped here. */
import { type DragEvent, useRef, useState } from "react";
import { t } from "../../../i18n/index.ts";
import { Button, Dialog } from "../../../ui/controls.tsx";
import { Code } from "../../../ui/code/index.tsx";
import { type FormSettings, isCode, mainOf, STARTER } from "./draft.ts";

type Written = Pick<FormSettings, "main" | "others">;

interface Props extends Written {
  /** Of the form, for the name of its file. */
  formKey: string;
  readOnly: boolean;
  onChange: (written: Written) => void;
  problem: { file: string; line: number | null; text: string } | null;
}

interface Dropped {
  name: string;
  code: string;
}

export function FormFiles({ formKey, main, others, readOnly, onChange, problem }: Props) {
  /** `null`: the one of the form. */
  const [open, setOpen] = useState<string | null>(null);
  // The editor keeps what it has: it starts again when something else comes in.
  const [round, setRound] = useState(0);
  const [asked, setAsked] = useState<Dropped[] | null>(null);
  const [refused, setRefused] = useState<string | null>(null);
  const [over, setOver] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const mainName = mainOf(formKey);
  const shown = open !== null && open in others ? open : null;
  const names = Object.keys(others).toSorted();
  const wrong = problem && (problem.file === mainName ? null : problem.file);

  function take(files: Dropped[], first: string | null) {
    const next = { main, others: { ...others } };
    for (const { name, code } of files) {
      if (name === first || name === mainName) next.main = code;
      else next.others[name] = code;
    }
    onChange(next);
    setOpen(files.length === 1 && files[0]!.name !== first ? files[0]!.name : null);
    setRound(round + 1);
    setAsked(null);
  }

  async function drop(list: Iterable<File>) {
    const files = [...list];
    const others_ = files.filter(({ name }) => !isCode(name)).map(({ name }) => name);
    setRefused(others_.length > 0 ? t.forms.notCode(others_.join(", ")) : null);
    const read = await Promise.all(
      files
        .filter(({ name }) => isCode(name))
        .map(async (file) => ({ name: file.name, code: await file.text() })),
    );
    if (read.length === 0) return;
    const untouched = main.trim() === "" || main === STARTER;
    const alone = read.length === 1 && !(read[0]!.name in others);
    if (alone && untouched) return take(read, read[0]!.name);
    // Something is lost, or it is not clear where it goes.
    const lost = read.some(({ name }) => name in others || (name === mainName && !untouched));
    if (alone || lost) return setAsked(read);
    take(read, null);
  }

  const dragging = {
    onDragOver: (event: DragEvent) => {
      event.preventDefault();
      setOver(true);
    },
    onDragLeave: () => setOver(false),
    onDrop: (event: DragEvent) => {
      event.preventDefault();
      setOver(false);
      void drop(event.dataTransfer.files);
    },
  };
  const file = (name: string, label: string, key: string | null) => (
    <button type="button" aria-pressed={shown === key} onClick={() => setOpen(key)}>
      {label}
      {problem && wrong === key && <span aria-hidden="true"> ⚠</span>}
      <span className="visually-hidden">{name}</span>
    </button>
  );
  const single = asked?.length === 1 ? asked[0]! : null;
  const taken = asked?.filter(({ name }) => name in others || name === mainName) ?? [];
  return (
    <section className="stack tight" aria-label={t.forms.files}>
      <div className="form-files">
        <div className="files">
          <span className="file">{file("", mainName, null)}</span>
          {names.map((name) => (
            <span className="file" key={name}>
              {file("", name, name)}
              {!readOnly && (
                <button
                  type="button"
                  aria-label={t.common.removeThis(name)}
                  onClick={() => {
                    const { [name]: _, ...rest } = others;
                    onChange({ main, others: rest });
                    setOpen(null);
                  }}
                >
                  ×
                </button>
              )}
            </span>
          ))}
        </div>
        {!readOnly && (
          <>
            <Button onClick={() => input.current?.click()}>{t.forms.drop}</Button>
            <input
              ref={input}
              type="file"
              hidden
              multiple
              accept=".ts,.js,.mjs"
              aria-label={t.forms.drop}
              onChange={({ target }) => {
                void drop(target.files ?? []);
                target.value = "";
              }}
            />
          </>
        )}
      </div>
      {!readOnly && <p className="muted">{t.forms.dropHelp}</p>}
      {/* The button does the same without a mouse. */}
      {/* oxlint-disable-next-line jsx-a11y/no-static-element-interactions */}
      <div className={`form-code${over ? " over" : ""}`} {...(!readOnly && dragging)}>
        <Code
          key={`${round} ${shown ?? ""}`}
          label={t.forms.code(shown ?? mainName)}
          value={shown === null ? main : others[shown]!}
          onChange={
            readOnly
              ? undefined
              : (code) =>
                  onChange(
                    shown === null
                      ? { main: code, others }
                      : { main, others: { ...others, [shown]: code } },
                  )
          }
          problem={
            problem?.line && wrong === shown ? { line: problem.line, text: problem.text } : null
          }
        />
        <div role="alert">
          {refused && <p className="error">{refused}</p>}
          {problem && <p className="error">{wrong ? `${wrong} · ` : ""}{problem.text}</p>}
        </div>
      </div>
      {asked && (
        <Dialog
          title={t.forms.replace(
            single && taken.length === 0 ? mainName : taken.map(({ name }) => name).join(", "),
          )}
          onClose={() => setAsked(null)}
        >
          <p>{t.forms.replaceHelp}</p>
          {single && taken.length === 0 && <p>{t.forms.besideHelp(single.name)}</p>}
          <div className="row">
            <Button
              primary
              onClick={() => take(asked, single && taken.length === 0 ? single.name : null)}
            >
              {t.forms.replaceConfirm}
            </Button>
            {single && taken.length === 0 && (
              <Button onClick={() => take(asked, null)}>{t.forms.beside(single.name)}</Button>
            )}
            <Button onClick={() => setAsked(null)}>{t.common.cancel}</Button>
          </div>
        </Dialog>
      )}
    </section>
  );
}

/** The questions of a form, as a visitor has them: on its page, and in the preview of the CRM. */
import { useEffect, useId, useRef, useState } from "react";
import type { Language } from "../api/types/Language.ts";
import type { PublicForm } from "../api/types/PublicForm.ts";
import type { PublicFormAsked } from "../api/types/PublicFormAsked.ts";
import { nothingIn, said, type Typed } from "./answers.ts";
import { type Texts, texts } from "./texts.ts";
import "./questions.css";

interface QuestionsProps {
  form: PublicForm;
  language: Language;
  setLanguage: (language: Language) => void;
  /** What is wrong, by question. `consent` is not one. */
  faults?: Record<string, string>;
  problem?: string | null;
  busy?: boolean;
  /** Of the title: the preview is inside a page that has its own. */
  title?: "h1" | "h3";
  /** Without it, the form is only looked at. */
  onSend?: (typed: Record<string, Typed>, consent: boolean, fax: string) => void;
}

const NONE = {};

export function Questions({
  form,
  language,
  setLanguage,
  faults = NONE,
  problem = null,
  busy = false,
  title: Title = "h1",
  onSend,
}: QuestionsProps) {
  const words = texts[language];
  const id = useId();
  const [typed, setTyped] = useState<Record<string, Typed>>({});
  const [consent, setConsent] = useState(false);
  const fax = useRef<HTMLInputElement>(null);
  const all = useRef<HTMLFormElement>(null);
  const alert = useRef<HTMLParagraphElement>(null);
  const say = (labels: PublicForm["labels"]) => said(labels, language, form.languages);

  // To the first answer to correct, or to what happened.
  useEffect(() => {
    const wrong = all.current?.querySelector<HTMLElement>("[aria-invalid=true]");
    if (wrong) wrong.focus();
    else if (problem) alert.current?.focus();
  }, [faults, problem]);

  return (
    <form
      ref={all}
      className="questions"
      lang={language}
      // What is wrong is told by the server, in the language of the page.
      noValidate
      onSubmit={(event) => {
        event.preventDefault();
        if (!busy) onSend?.(typed, consent, fax.current?.value ?? "");
      }}
    >
      <div className="questions-head">
        <Title className="questions-title">{say(form.labels)}</Title>
        {form.languages.length > 1 && (
          <select
            aria-label={words.language}
            value={language}
            onChange={(event) => setLanguage(event.target.value as Language)}
          >
            {form.languages.map((one) => (
              <option key={one} value={one} lang={one}>
                {nameOf(one)}
              </option>
            ))}
          </select>
        )}
      </div>
      {problem && (
        <p ref={alert} className="problem" role="alert" tabIndex={-1}>
          {problem}
        </p>
      )}
      {form.questions.map((question) => (
        <Question
          key={question.field}
          question={question}
          id={`${id}${question.field}`}
          value={typed[question.field] ?? nothingIn(question)}
          onChange={(value) => setTyped((before) => ({ ...before, [question.field]: value }))}
          fault={faults[question.field]}
          {...{ words, say }}
        />
      ))}
      {form.consent && (
        <div className="question">
          <label className="box">
            <input
              type="checkbox"
              checked={consent}
              onChange={(event) => setConsent(event.target.checked)}
              required={form.consent.required}
              aria-invalid={faults.consent ? true : undefined}
              aria-describedby={faults.consent ? `${id}consent-wrong` : undefined}
            />
            <span>{say(form.consent.text)}</span>
          </label>
          {faults.consent && (
            <p className="wrong" id={`${id}consent-wrong`}>
              {faults.consent}
            </p>
          )}
        </div>
      )}
      {/* People never see it, nor does a screen reader: only a robot fills it in. */}
      <div className="unseen" aria-hidden="true">
        <label>
          {words.honeypot}
          <input ref={fax} name="fax" tabIndex={-1} autoComplete="off" />
        </label>
      </div>
      <button type="submit" aria-disabled={busy || !onSend || undefined}>
        {busy ? words.sending : words.send}
      </button>
    </form>
  );
}

const nameOf = (language: Language) => {
  const name = new Intl.DisplayNames(language, { type: "language" }).of(language) ?? language;
  return name.charAt(0).toLocaleUpperCase(language) + name.slice(1);
};

interface QuestionProps {
  question: PublicFormAsked;
  id: string;
  value: Typed;
  onChange: (value: Typed) => void;
  fault: string | undefined;
  words: Texts;
  say: (labels: PublicForm["labels"]) => string;
}

/** What a browser proposes for these. */
const COMPLETED = { email: "email", tel: "tel", url: "url", long: undefined };

function Question({ question, id, value, onChange, fault, words, say }: QuestionProps) {
  const { type, format, multiple, required, choices } = question;
  const help = question.help && say(question.help);
  const about = [help && `${id}-help`, fault && `${id}-wrong`].filter(Boolean).join(" ");
  const shared = {
    id,
    "aria-invalid": fault ? true : undefined,
    "aria-describedby": about || undefined,
  };
  const name = (
    <>
      {say(question.labels)}
      {!required && <span className="optional"> {words.optional}</span>}
    </>
  );
  const notes = (
    <>
      {help && (
        <p className="help" id={`${id}-help`}>
          {help}
        </p>
      )}
      {fault && (
        <p className="wrong" id={`${id}-wrong`}>
          {fault}
        </p>
      )}
    </>
  );

  if (type === "choice" && multiple) {
    const ticked = value as string[];
    return (
      <fieldset className="question" {...shared} tabIndex={-1}>
        <legend>{name}</legend>
        {choices.map((choice) => (
          <label key={choice.key} className="box">
            <input
              type="checkbox"
              checked={ticked.includes(choice.key)}
              onChange={(event) =>
                onChange(
                  event.target.checked
                    ? [...ticked, choice.key]
                    : ticked.filter((one) => one !== choice.key),
                )
              }
            />
            <span>{say(choice.labels)}</span>
          </label>
        ))}
        {notes}
      </fieldset>
    );
  }
  if (type === "boolean") {
    return (
      <div className="question">
        <label className="box">
          <input
            {...shared}
            type="checkbox"
            required={required}
            checked={value === true}
            onChange={(event) => onChange(event.target.checked)}
          />
          <span>{name}</span>
        </label>
        {notes}
      </div>
    );
  }
  const field = {
    ...shared,
    required,
    value: value as string,
    onChange: (event: { target: { value: string } }) => onChange(event.target.value),
  };
  return (
    <div className="question">
      <label htmlFor={id}>{name}</label>
      {type === "choice" ? (
        <select {...field}>
          <option value="">{words.choose}</option>
          {choices.map((choice) => (
            <option key={choice.key} value={choice.key}>
              {say(choice.labels)}
            </option>
          ))}
        </select>
      ) : format === "long" ? (
        <textarea {...field} rows={5} />
      ) : (
        <input
          {...field}
          type={type === "date" ? "date" : type === "number" ? "text" : (format ?? "text")}
          inputMode={type === "number" ? "decimal" : undefined}
          autoComplete={format ? COMPLETED[format] : undefined}
        />
      )}
      {notes}
    </div>
  );
}

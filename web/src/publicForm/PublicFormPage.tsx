import { useCallback, useEffect, useRef, useState } from "react";
import type { Language } from "../api/types/Language.ts";
import type { PublicForm } from "../api/types/PublicForm.ts";
import { answersOf, campaignIn, languageFor, said, type Typed } from "./answers.ts";
import { type Problem, readForm, Refusal, sendAnswers } from "./calls.ts";
import { Questions } from "./Questions.tsx";
import { told } from "./refusals.ts";
import { texts } from "./texts.ts";

const problemOf = (error: unknown) => (error instanceof Refusal ? error.problem : "down");

/** Before anything is known, in the language of the browser. */
const ALL: Language[] = ["fr", "en", "es", "de", "it"];

export function PublicFormPage({ token }: { token: string }) {
  const [form, setForm] = useState<PublicForm | null>(null);
  const [problem, setProblem] = useState<Problem | "wrong" | null>(null);
  const [language, setLanguage] = useState(() => languageFor(ALL, navigator.languages));

  const read = useCallback(
    () =>
      readForm(token).then(
        (found) => {
          setForm(found);
          setLanguage(languageFor(found.languages, navigator.languages));
        },
        (error: unknown) => setProblem(problemOf(error)),
      ),
    [token],
  );
  useEffect(() => void read(), [read]);

  function again() {
    setProblem(null);
    void read();
  }

  useEffect(() => {
    document.documentElement.lang = language;
    if (form) document.title = said(form.labels, language, form.languages);
  }, [form, language]);

  const words = texts[language];
  if (!form) {
    return (
      <main className="public-form">
        {problem === null ? (
          <output>{words.loading}</output>
        ) : problem === "unknown" ? (
          <p role="alert">{words.unknown}</p>
        ) : (
          <>
            <p role="alert">{problem === "tooMany" ? words.tooMany : words.down}</p>
            <button type="button" onClick={again}>
              {words.retry}
            </button>
          </>
        )}
      </main>
    );
  }
  return (
    <main className="public-form">
      <Open key={form.open ? "open" : "closed"} {...{ token, form, language, setLanguage, setForm }} />
    </main>
  );
}

interface OpenProps {
  token: string;
  form: PublicForm;
  language: Language;
  setLanguage: (language: Language) => void;
  setForm: (form: PublicForm) => void;
}

function Open({ token, form, language, setLanguage, setForm }: OpenProps) {
  const words = texts[language];
  const [faults, setFaults] = useState<Record<string, string>>({});
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [sent, setSent] = useState(false);
  /** When the page was there: the server refuses what comes before someone could read it. */
  const [since, setSince] = useState(() => performance.now());
  /** Two clicks come before the button is drawn again. */
  const isSending = useRef(false);
  const say = (labels: PublicForm["labels"]) => said(labels, language, form.languages);

  async function send(typed: Record<string, Typed>, consent: boolean, fax: string) {
    if (isSending.current) return;
    isSending.current = true;
    setBusy(true);
    setProblem(null);
    setFaults({});
    const left = form.wait + 100 - (performance.now() - since);
    if (left > 0) await new Promise((done) => setTimeout(done, left));
    const framed = window.parent !== window;
    try {
      await sendAnswers(token, {
        seal: form.seal ?? "",
        answers: answersOf(form.questions, typed),
        language,
        consent,
        page: document.referrer || null,
        campaign: form.campaign ? campaignIn(location.href, framed ? document.referrer : "") : [],
        fax,
      });
      setSent(true);
      if (form.page) window.open(form.page, "_top");
    } catch (error) {
      const why = problemOf(error);
      if (why === "expired" || why === "closed") {
        // With a new seal, what is typed can be sent. If it is closed now, the page tells it.
        const fresh = await readForm(token).catch(() => null);
        if (fresh) {
          setSince(performance.now());
          setForm(fresh);
        }
      }
      if (error instanceof Refusal && why === "wrong") {
        setFaults(await told(error.faults, language));
        setProblem(words.toCorrect);
      } else if (why !== "wrong" && why !== "down") setProblem(words[why]);
      else setProblem(words.downSending);
    } finally {
      isSending.current = false;
      setBusy(false);
    }
  }

  if (sent) return <Sent form={form} text={form.thanks ? say(form.thanks) : words.thanks} goOn={words.goOn} />;
  if (!form.open) {
    return (
      <>
        <h1>{say(form.labels)}</h1>
        <p className="told">{form.closed ? say(form.closed) : words.closed}</p>
      </>
    );
  }
  return (
    <Questions
      {...{ form, language, setLanguage, faults, problem, busy }}
      onSend={(typed, consent, fax) => void send(typed, consent, fax)}
    />
  );
}

function Sent({ form, text, goOn }: { form: PublicForm; text: string; goOn: string }) {
  const message = useRef<HTMLOutputElement>(null);
  // The button that had the focus is gone.
  useEffect(() => message.current?.focus(), []);
  return (
    <>
      <output ref={message} className="told" tabIndex={-1}>
        {text}
      </output>
      {/* A browser can refuse to go there by itself. */}
      {form.page && (
        <p>
          <a href={form.page} target="_top" rel="noreferrer">
            {goOn}
          </a>
        </p>
      )}
    </>
  );
}

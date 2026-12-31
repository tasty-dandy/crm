/**
 * Runs the code of a form in a frame of its own: `public/form.html`. The frame has another origin,
 * and no network: it only gets the rows of its widget, through a port. All that it sends back is
 * taken as coming from a stranger.
 */
import interAddress from "@fontsource-variable/inter/files/inter-latin-wght-normal.woff2?url";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { FormCall } from "../../../api/types/FormCall.ts";
import type { FormCode } from "../../../api/types/FormCode.ts";
import type { FormRight } from "../../../api/types/FormRight.ts";
import { culture, t } from "../../../i18n/index.ts";
import { Button } from "../../../ui/controls.tsx";
import { Nothing } from "../drawing.tsx";
import { useValueText } from "../values.ts";
import { type Rows, rowsFor, themeOf } from "./shown.ts";
import "./forms.css";

/** What the code asks the page to do. `row`: the record to open, among those shown. */
export type Asked = { action: FormRight; row: number | null } | ({ action: "call" } & FormCall);

type Failure =
  | { problem: "stuck" | "nothing" }
  | { problem: "error"; message: string }
  | { problem: "place"; place: string };

interface Props {
  /** Of the widget. */
  name: string;
  code: FormCode;
  data: Rows;
  /** Does it if the person may, and gives what the code gets back: nothing if refused. */
  ask: (asked: Asked) => Promise<unknown>;
  /** For whoever writes the code: tells what is wrong in it. */
  detailed?: boolean;
}

export function FormFrame({ name, code, data, ask, detailed = false }: Props) {
  const [round, setRound] = useState(0);
  const [failure, setFailure] = useState<Failure | null>(null);
  // Another code starts again.
  const [running, setRunning] = useState(code);
  if (running !== code) {
    setRunning(code);
    setRound(round + 1);
    setFailure(null);
  }
  if (!failure) {
    return (
      <Running key={round} name={name} code={code} data={data} ask={ask} onFailure={setFailure} />
    );
  }
  return (
    <div role="alert" className="stack tight">
      <p>{failure.problem === "stuck" ? t.forms.stuck : t.forms.failed}</p>
      {detailed && failure.problem !== "stuck" && (
        <p className="error">{told(failure, code.places)}</p>
      )}
      <div>
        <Button
          onClick={() => {
            setRound(round + 1);
            setFailure(null);
          }}
        >
          {t.common.retry}
        </Button>
      </div>
    </div>
  );
}

function told(failure: Failure, places: string[]): string {
  if (failure.problem === "place") return t.forms.unknownPlace(failure.place, places);
  return failure.problem === "error" ? failure.message : t.forms.drawsNothing;
}

/** Around what it drew. The same in `form.html`. */
const MARGIN = 8;
/** Below, a widget would be hard to see. Above, it would take the page: it scrolls instead. */
const HEIGHTS = { least: 40, most: 1200 };
/** Between two signs of life. */
const BEAT = 2500;
/** Beats without any, before it is taken away. Its own loops stop before that. */
const MISSED = 3;

let font: Promise<ArrayBuffer | null> | undefined;
/** The frame cannot load it. */
const readFont = () =>
  (font ??= fetch(interAddress).then(
    (answer) => (answer.ok ? answer.arrayBuffer() : null),
    () => null,
  ));

function Running({
  name,
  code,
  data,
  ask,
  onFailure,
}: Omit<Props, "detailed"> & { onFailure: (failure: Failure) => void }) {
  const frame = useRef<HTMLIFrameElement>(null);
  const port = useRef<MessagePort | null>(null);
  const [height, setHeight] = useState(120);
  const [blank, setBlank] = useState(false);
  const text = useValueText();
  const rows = rowsFor(code.places, data, text);
  // The same rows are not drawn twice.
  const written = JSON.stringify([rows, data.total]);
  const shown = useMemo(() => {
    const [these, total] = JSON.parse(written) as [typeof rows, number];
    return { rows: these, total, language: culture };
  }, [written]);
  const latest = useRef({ shown, ask, onFailure, count: rows.length });
  useLayoutEffect(() => {
    latest.current = { shown, ask, onFailure, count: rows.length };
  });

  // Before the frame has had time to say anything.
  useLayoutEffect(() => {
    const element = frame.current!;
    const { port1: ours, port2: theirs } = new MessageChannel();
    port.current = ours;
    let started = false;
    let missed = 0;
    let over = false;
    const fail = (failure: Failure) => {
      if (over) return;
      over = true;
      latest.current.onFailure(failure);
    };
    const start = ({ source, data: message }: MessageEvent) => {
      if (source !== element.contentWindow || typed(message) !== "ready") return;
      // It left, and came back: whatever was running is gone.
      if (started) return fail({ problem: "stuck" });
      started = true;
      const first = { ...latest.current.shown, theme: themeOf(element) };
      // Its origin has no name to give here. Only this frame gets it.
      element.contentWindow!.postMessage(
        { type: "start", scripts: code.scripts, shown: first },
        "*",
        [theirs],
      );
    };
    ours.onmessage = ({ data: message }: MessageEvent) => {
      missed = 0;
      switch (typed(message)) {
        case "height": {
          const asked = Number((message as { height: unknown }).height);
          if (Number.isFinite(asked)) {
            setBlank(asked <= MARGIN);
            setHeight(Math.min(Math.max(asked, HEIGHTS.least), HEIGHTS.most));
          }
          return;
        }
        case "failed":
          return fail(failureOf(message));
        case "ask": {
          const { id } = message as { id: unknown };
          const answer = (value: unknown) => ours.postMessage({ type: "answer", id, value });
          const asked = askedOf(message, latest.current.count);
          // Someone is in the frame: it does not take them elsewhere by itself.
          const inside = document.activeElement === element;
          const leaves = asked?.action === "open" || asked?.action === "create";
          if (!asked || (leaves && !inside)) return answer(null);
          void latest.current.ask(asked).then(answer, () => answer(null));
        }
      }
    };
    addEventListener("message", start);
    const beat = setInterval(() => {
      // A page that nobody looks at is slowed down.
      if (document.hidden) return;
      if (missed++ >= MISSED) return fail({ problem: "stuck" });
      ours.postMessage({ type: "ping" });
    }, BEAT);
    void readFont().then((read) => read && !over && ours.postMessage({ type: "font", font: read }));
    return () => {
      over = true;
      clearInterval(beat);
      removeEventListener("message", start);
      ours.close();
      port.current = null;
    };
  }, [code]);

  const first = useRef(shown);
  useEffect(() => {
    if (first.current === shown) return;
    first.current = shown;
    port.current?.postMessage({ type: "show", ...shown, theme: themeOf(frame.current!) });
  }, [shown]);

  // With nothing to draw, it may say so itself.
  const empty = blank && rows.length === 0;
  return (
    <>
      {empty && <Nothing />}
      <iframe
        ref={frame}
        className="form-frame"
        title={name}
        // Neither the session, nor the page around, nor other windows.
        sandbox="allow-scripts"
        referrerPolicy="no-referrer"
        src="/form.html"
        height={empty ? 0 : height}
      />
    </>
  );
}

const typed = (message: unknown) =>
  typeof message === "object" && message !== null ? (message as { type?: unknown }).type : null;

function failureOf(message: unknown): Failure {
  const { problem, message: words, place } = message as Record<string, unknown>;
  if (problem === "place") return { problem, place: String(place).slice(0, 80) };
  if (problem === "stuck" || problem === "nothing") return { problem };
  return { problem: "error", message: String(words).slice(0, 300) };
}

const ACTIONS: readonly unknown[] = ["open", "create", "position"] satisfies FormRight[];

function askedOf(message: unknown, count: number): Asked | null {
  const { action, row, service, inputs } = message as Record<string, unknown>;
  if (action === "call") return callOf(service, inputs);
  if (!ACTIONS.includes(action)) return null;
  if (action !== "open") return { action: action as FormRight, row: null };
  const known = Number.isInteger(row) && Number(row) >= 0 && Number(row) < count;
  return known ? { action, row: Number(row) } : null;
}

/** Only texts: the server says which ones the service takes. */
function callOf(service: unknown, inputs: unknown): Asked | null {
  if (typeof service !== "string" || typeof inputs !== "object" || inputs === null) return null;
  const given = Object.entries(inputs).filter(([, value]) => typeof value === "string");
  return { action: "call", service, inputs: Object.fromEntries(given) as Record<string, string> };
}

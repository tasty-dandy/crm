/** From the text of a diagram to an image. */

/** Of the worker. `refusal`: what Mermaid does not understand, in its words. */
export type Answer = { svg: string } | { refusal: string };

export interface Drawing {
  address: string;
  width: number;
  height: number;
}

/** A diagram that cannot be drawn, and the line to look at if it is known. */
export class NotDrawn extends Error {
  readonly line: number | null;
  constructor(line: number | null) {
    super("not drawn");
    this.line = line;
  }
}

/** Beyond, something in it never ends. */
const LONGEST = 10_000;

let worker: Worker | null = null;
/** One at a time: one that never ends only takes itself away. */
let last: Promise<unknown> = Promise.resolve();

export function draw(text: string): Promise<Drawing> {
  const drawing = last.then(() => ask(text)).then(drawingOf);
  last = drawing.catch(() => {});
  return drawing;
}

function ask(text: string): Promise<Answer> {
  const asked = (worker ??= new Worker(new URL("./drawing.worker.ts", import.meta.url), {
    type: "module",
  }));
  return new Promise((resolve) => {
    const giveUp = () => {
      asked.terminate();
      worker = null;
      over({ refusal: "" });
    };
    const timer = setTimeout(giveUp, LONGEST);
    function over(answer: Answer) {
      clearTimeout(timer);
      asked.onmessage = null;
      asked.onerror = null;
      resolve(answer);
    }
    asked.onmessage = ({ data }: MessageEvent<Answer>) => over(data);
    asked.onerror = giveUp;
    asked.postMessage(text);
  });
}

export function drawingOf(answer: Answer): Drawing {
  if ("refusal" in answer) {
    const line = /\bline (\d+)/i.exec(answer.refusal)?.[1];
    throw new NotDrawn(line ? Number(line) : null);
  }
  const box = /\bviewBox="([^"]*)"/.exec(answer.svg)?.[1]?.split(/[\s,]+/).map(Number);
  const [, , width, height] = box ?? [];
  if (!width || !height) throw new NotDrawn(null);
  return {
    address: `data:image/svg+xml;charset=utf-8,${encodeURIComponent(answer.svg)}`,
    width: Math.ceil(width),
    height: Math.ceil(height),
  };
}

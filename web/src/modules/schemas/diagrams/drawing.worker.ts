/**
 * Draws diagrams apart from the page, which neither waits for them nor lets them reach it. What
 * comes out is only shown as an image: nothing in it can run.
 */
import mermaid from "mermaid";
import type { Answer } from "./draw.ts";

mermaid.initialize({ startOnLoad: false, securityLevel: "strict" });

addEventListener("message", ({ data }: MessageEvent<string>) => {
  void answerTo(data).then((answer) => postMessage(answer));
});

async function answerTo(text: string): Promise<Answer> {
  try {
    const { svg } = await mermaid.render("diagram", text);
    return { svg };
  } catch (error) {
    return { refusal: error instanceof Error ? error.message : "" };
  }
}

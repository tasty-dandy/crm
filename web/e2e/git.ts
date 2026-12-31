import { createServer, type IncomingMessage } from "node:http";
import type { AddressInfo } from "node:net";

const line = (text: string) =>
  (Buffer.byteLength(text) + 4).toString(16).padStart(4, "0") + text;

/** Up to the first separation: the objects follow. */
function linesOf(body: string) {
  const lines: string[] = [];
  for (let at = 0; ; ) {
    const length = Number.parseInt(body.slice(at, at + 4), 16);
    if (!length) return lines;
    lines.push(body.slice(at + 4, at + length));
    at += length;
  }
}

async function bodyOf(request: IncomingMessage) {
  const chunks: Buffer[] = [];
  for await (const chunk of request) chunks.push(chunk as Buffer);
  return Buffer.concat(chunks).toString("latin1");
}

/**
 * A git service with an empty repository, `norelia/reglages`, and two keys. It
 * remembers the branches and tags, not what they hold.
 */
export async function startGit() {
  const refs = new Map<string, string>();
  const state = { address: "", writer: "écrit", reader: "lit", full: false, refs };
  const server = createServer(async (request, response) => {
    const given = Buffer.from(request.headers.authorization?.split(" ")[1] ?? "", "base64");
    const key = given.toString().split(":")[1];
    const answer = (status: number, body = "", type = "text/plain") => {
      response.writeHead(status, { "content-type": type });
      response.end(body);
    };
    const sent = await bodyOf(request);
    if (key !== state.writer && key !== state.reader) return answer(401);
    if (!request.url!.startsWith("/norelia/reglages.git/")) return answer(404);
    if (key === state.reader) return answer(403);
    if (request.method === "POST") {
      if (state.full) return answer(503);
      const commands = linesOf(sent).map((command) => command.split("\0")[0]!.split(" "));
      for (const [, id, name] of commands) {
        if (/^0+$/.test(id!)) refs.delete(name!);
        else refs.set(name!, id!);
      }
      const taken = commands.map(([, , name]) => line(`ok ${name}\n`));
      const report = `${line("unpack ok\n")}${taken.join("")}0000`;
      return answer(200, report, "application/x-git-receive-pack-result");
    }
    const known = [...refs].map(([name, id]) => `${id} ${name}`);
    if (!known.length) known.push(`${"0".repeat(40)} capabilities^{}`);
    known[0] += "\0report-status atomic";
    const lines = known.map((ref) => line(`${ref}\n`)).join("");
    const body = `${line("# service=git-receive-pack\n")}0000${lines}0000`;
    return answer(200, body, "application/x-git-receive-pack-advertisement");
  });
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  state.address = `http://127.0.0.1:${(server.address() as AddressInfo).port}/norelia/reglages`;
  return { state, stop: () => server.close() };
}

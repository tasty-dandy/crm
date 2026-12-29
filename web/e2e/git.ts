import { createServer } from "node:http";
import type { AddressInfo } from "node:net";

const line = (text: string) => (text.length + 4).toString(16).padStart(4, "0") + text;

/** A git service with an empty repository, `norelia/reglages`, and two keys. */
export async function startGit() {
  const state = { address: "", writer: "écrit", reader: "lit" };
  const server = createServer((request, response) => {
    const given = Buffer.from(request.headers.authorization?.split(" ")[1] ?? "", "base64");
    const key = given.toString().split(":")[1];
    const answer = (status: number, body = "", type = "text/plain") => {
      response.writeHead(status, { "content-type": type });
      response.end(body);
    };
    if (key !== state.writer && key !== state.reader) return answer(401);
    if (!request.url!.startsWith("/norelia/reglages.git/")) return answer(404);
    if (key === state.reader) return answer(403);
    const nothing = `${"0".repeat(40)} capabilities^{}\0report-status atomic\n`;
    const body = `${line("# service=git-receive-pack\n")}0000${line(nothing)}0000`;
    return answer(200, body, "application/x-git-receive-pack-advertisement");
  });
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  state.address = `http://127.0.0.1:${(server.address() as AddressInfo).port}/norelia/reglages`;
  return { state, stop: () => server.close() };
}

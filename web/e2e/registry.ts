import { createHash } from "node:crypto";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";

/** A registry of services on this machine, that asks for a key if it is given one. */
export async function startRegistry(key?: string) {
  const files = new Map<string, Buffer>();
  const packages = new Map<string, Map<string, string>>();
  const server = createServer((request, response) => {
    const url = new URL(request.url!, `http://${request.headers.host}`);
    const pass = request.headers.authorization;
    const json = (body: unknown) => response.end(JSON.stringify(body));
    const missing = () => response.writeHead(404).end();
    if (url.pathname === "/token") {
      const right = `Basic ${Buffer.from(`robot:${key}`).toString("base64")}`;
      return pass === right ? json({ token: "pass" }) : response.writeHead(401).end();
    }
    if (key && pass !== "Bearer pass") {
      const asked = `Bearer realm="${url.origin}/token",service="tests"`;
      return response.writeHead(401, { "www-authenticate": asked }).end();
    }
    if (url.pathname === "/v2/") return json({});
    const [, name, kind, what] =
      /^\/v2\/(.+)\/(tags|manifests|blobs)\/(.+)$/.exec(url.pathname) ?? [];
    const versions = packages.get(name ?? "");
    if (!versions || !what) return missing();
    if (kind === "tags") return json({ tags: [...versions.keys()] });
    if (kind === "blobs") return files.has(what) ? response.end(files.get(what)) : missing();
    const digest = versions.get(what);
    if (!digest) return missing();
    const size = files.get(digest)!.length;
    return json({ layers: [{ mediaType: "application/wasm", digest, size }] });
  });
  await new Promise<void>((ready) => server.listen(0, "127.0.0.1", ready));
  return {
    address: `127.0.0.1:${(server.address() as AddressInfo).port}`,
    publish(name: string, version: string, file: Buffer) {
      const digest = `sha256:${createHash("sha256").update(file).digest("hex")}`;
      files.set(digest, file);
      packages.set(name, (packages.get(name) ?? new Map()).set(version, digest));
    },
    stop: () => server.close(),
  };
}

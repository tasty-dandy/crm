import { generateKeyPairSync, randomUUID, sign } from "node:crypto";
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";

const encoded = (value: unknown) => Buffer.from(JSON.stringify(value)).toString("base64url");

/** A sign-in service that recognises whoever comes, as long as the secret is right. */
export async function startProvider() {
  const { privateKey, publicKey } = generateKeyPairSync("rsa", { modulusLength: 2048 });
  const jwk = { ...publicKey.export({ format: "jwk" }), kid: "1", alg: "RS256", use: "sig" };
  const nonces = new Map<string, { nonce: string; client: string }>();
  const state = {
    issuer: "",
    secret: "le bon secret",
    person: { sub: "claire", name: "Claire Morvan", email: "claire@norelia.fr" },
    /** Addresses told by the CRM. */
    hints: [] as (string | null)[],
  };
  const server = createServer((request, response) => {
    const url = new URL(request.url!, state.issuer);
    const json = (status: number, body: unknown) => {
      response.writeHead(status, { "content-type": "application/json" });
      response.end(JSON.stringify(body));
    };
    if (url.pathname === "/.well-known/openid-configuration") {
      return json(200, {
        issuer: state.issuer,
        authorization_endpoint: `${state.issuer}/authorize`,
        token_endpoint: `${state.issuer}/token`,
        jwks_uri: `${state.issuer}/keys`,
        response_types_supported: ["code"],
        subject_types_supported: ["public"],
        id_token_signing_alg_values_supported: ["RS256"],
      });
    }
    if (url.pathname === "/keys") return json(200, { keys: [jwk] });
    if (url.pathname === "/authorize") {
      const asked = url.searchParams;
      const code = randomUUID();
      nonces.set(code, { nonce: asked.get("nonce")!, client: asked.get("client_id")! });
      state.hints.push(asked.get("login_hint"));
      const back = new URL(asked.get("redirect_uri")!);
      back.searchParams.set("code", code);
      back.searchParams.set("state", asked.get("state")!);
      response.writeHead(302, { location: back.href });
      return response.end();
    }
    let sent = "";
    request.on("data", (chunk) => (sent += chunk));
    request.on("end", () => {
      const known = nonces.get(new URLSearchParams(sent).get("code") ?? "");
      const [, basic = ""] = (request.headers.authorization ?? "").split(" ");
      const [, secret = ""] = Buffer.from(basic, "base64").toString().split(":");
      // Form encoding, as the standard asks.
      if (!known || decodeURIComponent(secret.replaceAll("+", " ")) !== state.secret) {
        return json(401, { error: "invalid_client" });
      }
      const now = Math.floor(Date.now() / 1000);
      const claims = { iss: state.issuer, aud: known.client, iat: now, exp: now + 300 };
      const body = `${encoded({ alg: "RS256", kid: "1" })}.${encoded({ ...claims, nonce: known.nonce, ...state.person })}`;
      const signature = sign("RSA-SHA256", Buffer.from(body), privateKey).toString("base64url");
      json(200, { access_token: "a", token_type: "Bearer", id_token: `${body}.${signature}` });
    });
  });
  await new Promise<void>((listening) => server.listen(0, "127.0.0.1", listening));
  state.issuer = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  return { state, stop: () => void server.close() };
}

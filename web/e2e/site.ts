/** An outside site, on this machine, and the services that call it. */
import { createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { formOf } from "./forms.ts";
import type { copiesOn } from "./norelia.ts";

type Norelia = Awaited<ReturnType<ReturnType<typeof copiesOn>["norelia"]>>;

const FOUND = {
  features: [
    { street: "12 quai des Belges", postcode: "13001", city: "Marseille", geo: { lat: 43.29 } },
    { street: "12 quai du Port", postcode: "13002", city: "Marseille" },
  ],
};

/** `mood`: how it answers. */
export async function startSite() {
  const state = {
    url: "",
    key: "the right key",
    mood: "well" as "well" | "slow" | "large" | "other" | "nothing" | "broken",
    /** The OpenAPI contract that it publishes at `/openapi.yaml`. */
    contract: "",
    /** What it received: the method, the address and the body. */
    calls: [] as string[],
  };
  const server = createServer((request, response) => {
    const json = (status: number, body: unknown) => {
      response.writeHead(status, { "content-type": "application/json" });
      response.end(JSON.stringify(body));
    };
    if (request.url === "/openapi.yaml") return void response.end(state.contract);
    let sent = "";
    request.on("data", (chunk) => (sent += chunk));
    request.on("end", () => {
      state.calls.push(`${request.method} ${request.url} ${sent}`.trim());
      if (state.mood === "broken") return json(503, {});
      if (request.url!.startsWith("/sms")) return json(200, { id: "sent-1" });
      const right = request.headers.authorization === `Bearer ${state.key}`;
      if (request.url!.startsWith("/private") && !right) return json(401, {});
      if (state.mood === "large") return json(200, { features: ["a".repeat(600_000)] });
      if (state.mood === "other") return json(200, { features: [{ name: "x" }] });
      if (state.mood === "nothing") return json(200, { features: [] });
      // The CRM stops waiting after five seconds.
      if (state.mood === "slow") return void setTimeout(() => json(200, FOUND), 7000).unref();
      return json(200, FOUND);
    });
  });
  await new Promise<void>((listening) => server.listen(0, "127.0.0.1", listening));
  state.url = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  return {
    state,
    stop: () => {
      server.close();
      server.closeAllConnections();
    },
  };
}
export type Site = Awaited<ReturnType<typeof startSite>>;

const output = (key: string, name: string, path: string, example = "") => ({
  key,
  labels: { fr: name },
  path: [path],
  example,
});

/** « Trouver une adresse », that needs a key. */
export const find = (address: string) => ({
  module: "postal",
  key: "find_address",
  labels: { fr: "Trouver une adresse" },
  definition: {
    effect: "reads",
    several: true,
    inputs: [{ key: "text", labels: { fr: "Texte cherché" } }],
    method: "GET",
    address,
    body: "json",
    sent: [{ place: "query", name: "q", value: { input: "text" } }],
    access: { place: "bearer" },
    rows: ["features"],
    outputs: [
      output("street", "Rue", "street"),
      output("postcode", "Code postal", "postcode"),
      output("city", "Ville", "city"),
    ],
  },
});

/** « Envoyer un SMS », that changes something elsewhere. */
export const sms = (address: string) => ({
  module: "postal",
  key: "send_sms",
  labels: { fr: "Envoyer un SMS" },
  definition: {
    effect: "changes",
    several: false,
    inputs: [
      { key: "number", labels: { fr: "Numéro" } },
      { key: "message", labels: { fr: "Message" } },
    ],
    method: "POST",
    address,
    body: "json",
    sent: [
      { place: "body", name: "to", value: { input: "number" } },
      { place: "body", name: "text", value: { input: "message" } },
    ],
    access: null,
    rows: [],
    outputs: [output("id", "Identifiant", "id", "exemple-1")],
  },
});

/** In the addresses, what « Trouver une adresse » finds. */
export const FILL = {
  service: "m_postal:find_address",
  fields: [
    { output: "street", field: "line1" },
    { output: "postcode", field: "postal_code" },
    { output: "city", field: "city" },
  ],
};
export const FILL_PATH = "/services/fills/accounts.addresses";

/** A form that shows what the service finds, and how it calls it. */
export const LOOKUP = {
  ...formOf(
    "lookup",
    "Recherche",
    `import { line, widget } from "crm";

widget(async ({ call }) => {
  const found = await call("m_postal:find_address", { text: "12 quai" });
  line("Found", found ? found.map((one) => one.street).join(" / ") : "nothing");
});
`,
  ),
  module: "postal",
  places: [{ key: "label", labels: { fr: "Étiquette" }, type: "text", required: true }],
  services: ["m_postal:find_address"],
};

/** A module « Adresses postales » in the copy, and an open batch. */
export async function postal({ claire, copy }: Norelia) {
  await claire(copy.id, "POST", "/environments/batch");
  await claire(copy.id, "POST", "/schemas/modules", {
    key: "postal",
    labels: { fr: "Adresses postales" },
    descriptions: {},
    needs: ["base"],
  });
}

/** What a site that sends messages can be asked. */
export const MESSAGING = `openapi: 3.1.0
info: { title: Messagerie, version: "2.1" }
servers: [{ url: /v2 }, { url: /test }]
security: [{ key: [] }]
paths:
  /messages:
    post:
      summary: Envoyer un message
      requestBody:
        required: true
        content: { application/json: { schema: { $ref: "#/components/schemas/Message" } } }
      responses:
        "201":
          description: Le message est parti
          content:
            application/json:
              schema: { type: object, required: [id], properties: { id: { type: string } } }
  /messages/{id}:
    get:
      summary: Lire un message
      parameters: [{ name: id, in: path, required: true, schema: { type: string } }]
      responses: { "200": { description: Le message } }
  /contacts:
    get:
      summary: Chercher un contact
      parameters: [{ name: q, in: query, schema: { type: string } }]
      responses: { "200": { description: Les contacts } }
components:
  securitySchemes: { key: { type: http, scheme: bearer } }
  schemas:
    Message:
      type: object
      required: [to, body]
      properties:
        to: { type: string, description: Le numéro du destinataire }
        subject: { type: string }
        body: { type: string }
`;

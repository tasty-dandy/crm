/** A service while someone sets it. */
import type { KeyPlace } from "../../api/types/KeyPlace.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { Language } from "../../api/types/Language.ts";
import type { SentPlace } from "../../api/types/SentPlace.ts";
import type { ServiceBody } from "../../api/types/ServiceBody.ts";
import type { ServiceDefinition } from "../../api/types/ServiceDefinition.ts";
import type { ServiceEffect } from "../../api/types/ServiceEffect.ts";
import type { ServiceInputType } from "../../api/types/ServiceInputType.ts";
import type { ServiceMethod } from "../../api/types/ServiceMethod.ts";
import type { ServiceReceived } from "../../api/types/ServiceReceived.ts";
import type { ServiceTrial } from "../../api/types/ServiceTrial.ts";
import type { Service } from "../../api/types/Service.ts";
import { readNumber } from "../schemas/numbers.ts";
import { placeKeyFor } from "../schemas/keys.ts";
import { keyOf } from "../schemas/objects/naming.ts";

export const METHODS: ServiceMethod[] = ["GET", "POST", "PUT", "PATCH", "DELETE"];
export const hasBody = (method: ServiceMethod) => ["POST", "PUT", "PATCH"].includes(method);
/** The same on the server. */
export const MAX = { inputs: 10, sent: 30, outputs: 20 };

/** Something with a name and a key of its own. */
export interface DraftPart {
  /** Only here, to tell them apart. */
  id: number;
  /** Once it is saved: it never changes any more. */
  key: string | null;
  labels: Labels;
}

/** What the service is given. */
export interface DraftInput extends DraftPart {
  type: ServiceInputType;
  required: boolean;
  /** Key of a norm: only for a text. */
  norm: string | null;
}

export const INPUT_TYPES: ServiceInputType[] = ["text", "number", "date", "boolean"];
export const NEW_INPUT = { key: null, labels: {}, type: "text", required: false, norm: null } as const;

export interface DraftOutput extends DraftPart {
  path: string[];
  example: string;
}

export interface DraftSent {
  id: number;
  place: SentPlace;
  name: string;
  /** `id` of what is given, or `null` for a text that is always the same. */
  input: number | null;
  text: string;
}

export interface ServiceSettings {
  labels: Labels;
  effect: ServiceEffect;
  several: boolean;
  inputs: DraftInput[];
  method: ServiceMethod;
  address: string;
  body: ServiceBody;
  sent: DraftSent[];
  access: { place: KeyPlace; name: string } | null;
  rows: string[];
  outputs: DraftOutput[];
}

export const EMPTY: ServiceSettings = {
  labels: {},
  effect: "reads",
  several: true,
  inputs: [],
  method: "GET",
  address: "",
  body: "json",
  sent: [],
  access: null,
  rows: [],
  outputs: [],
};

/** The next one: never one that something had before. */
export const nextId = (parts: { id: number }[]) => Math.max(-1, ...parts.map(({ id }) => id)) + 1;

export function settingsOf({ labels, definition }: Pick<Service, "labels" | "definition">): ServiceSettings {
  const { inputs, sent, outputs, ...rest } = definition;
  return {
    ...rest,
    labels,
    inputs: inputs.map(({ key, labels: names, type = "text", required = false, norm = null }, id) => ({
      id,
      key,
      labels: names,
      type,
      required,
      norm,
    })),
    outputs: outputs.map((output, id) => ({ ...output, id })),
    sent: sent.map(({ place, name, value }, id) => ({
      id,
      place,
      name,
      input: "input" in value ? inputs.findIndex(({ key }) => key === value.input) : null,
      text: "text" in value ? value.text : "",
    })),
  };
}

/** Their keys, that come from their names in English until they are saved. */
export function keysOf(parts: DraftPart[]): string[] {
  const taken = parts.flatMap(({ key }) => (key === null ? [] : [key]));
  return parts.map(({ key, labels }) => {
    if (key !== null) return key;
    const made = keyOf(labels, taken, placeKeyFor);
    if (made) taken.push(made);
    return made;
  });
}

/** The names of what leads somewhere, typed or picked: « features.0.name ». */
export const written = (path: string[]) => path.join(".");
export const pathOf = (text: string) => (text === "" ? [] : text.split("."));
/** Without the end of one that is being typed. */
const clean = (path: string[]) => path.map((name) => name.trim()).filter((name) => name !== "");

/**
 * What the server knows. `names`: those to send for each part, that may refuse one that lacks
 * something. `trying`: whatever has no name yet gets one, for the time of a call.
 */
export function definitionOf(
  settings: ServiceSettings,
  names: (part: DraftPart, field: string) => Labels,
  trying: Language | null = null,
): ServiceDefinition {
  const { labels: _, inputs, outputs, sent, method, access, ...rest } = settings;
  const complete = (parts: DraftPart[], keys: string[], field: string) =>
    parts.map((part, index) => {
      const at = `definition.${field}[${index}]`;
      const key = keys[index]! || (trying === null ? "" : `unnamed_${part.id}`);
      if (trying === null) return { key, labels: names(part, `${at}.labels.`) };
      return { key, labels: { ...part.labels, [trying]: part.labels[trying]?.trim() || key } };
    });
  const given = complete(inputs, keysOf(inputs), "inputs");
  const kept = complete(outputs, keysOf(outputs), "outputs");
  return {
    ...rest,
    method,
    access,
    rows: clean(settings.rows),
    // As the server writes them: a text that nothing is asked of has nothing more to tell.
    inputs: given.map((part, index) => {
      const { type, required, norm } = inputs[index]!;
      return {
        ...part,
        ...(type !== "text" && { type }),
        ...(required && { required }),
        ...(norm !== null && { norm }),
      };
    }),
    outputs: kept.map((part, index) => ({
      ...part,
      path: clean(outputs[index]!.path),
      example: outputs[index]!.example,
    })),
    sent: sent.map(({ place, name, input, text }) => ({
      place,
      name,
      value:
        input === null
          ? { text }
          : { input: given[inputs.findIndex(({ id }) => id === input)]?.key ?? "" },
    })),
  };
}

const said = (path: string[]) => {
  const words = path
    .filter((name) => !/^\d+$/.test(name))
    .at(-1)
    ?.replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/[^\p{L}\p{N}]+/gu, " ")
    .trim()
    .toLowerCase();
  return words ? words.charAt(0).toUpperCase() + words.slice(1) : "";
};

/** Something that came, to keep. It is named after what the site calls it, to change at will. */
export const outputFrom = (
  { path }: Pick<ServiceReceived, "path">,
  outputs: DraftOutput[],
  language: Language,
): DraftOutput => ({
  id: nextId(outputs),
  key: null,
  labels: { en: said(path), [language]: said(path) },
  path,
  // What came may be about someone: it would go to git.
  example: "",
});

/** What came and is not kept yet. */
export const offered = ({ received }: ServiceTrial, outputs: DraftOutput[]) =>
  received.filter(({ path }) => !outputs.some((one) => written(one.path) === written(path)));

/** The values of what is kept, in one line, among those that came. */
export const samplesOf = (received: ServiceReceived[], outputs: DraftOutput[]) =>
  outputs
    .flatMap(({ path }) => received.find((one) => written(one.path) === written(path))?.sample || [])
    .join(", ");

/** One of the results, in a line: « 12 quai des Belges, 13001, Marseille ». */
export function resultText(result: Partial<Record<string, string>>, keys: string[]): string {
  return keys.flatMap((key) => result[key] ?? []).join(", ");
}

/** Whether it can fill in a table, where only one text is typed: the server refuses the others. */
export const takesOneText = ({ inputs }: Pick<ServiceDefinition, "inputs">) =>
  inputs.length === 1 && (inputs[0]!.type ?? "text") === "text";

/** What was typed, as the service takes it. The server says why it refuses the rest. */
export function givenAs(type: ServiceInputType, text: string): unknown {
  if (type === "number") return readNumber(text) ?? text;
  if (type === "boolean") return text === "" ? null : text === "true";
  return text;
}

/** The site of an address: `https://api.example.com`. `null` for what is no address. */
export function siteOf(address: string): string | null {
  try {
    return new URL(address).origin;
  } catch {
    return null;
  }
}

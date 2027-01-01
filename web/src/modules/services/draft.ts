/** A service while someone sets it. */
import type { ContractBody } from "../../api/types/ContractBody.ts";
import type { ContractModel } from "../../api/types/ContractModel.ts";
import type { ContractShape } from "../../api/types/ContractShape.ts";
import type { Labels } from "../../api/types/Labels.ts";
import type { Language } from "../../api/types/Language.ts";
import type { Service } from "../../api/types/Service.ts";
import type { ServiceDefinition } from "../../api/types/ServiceDefinition.ts";
import type { ServiceEffect } from "../../api/types/ServiceEffect.ts";
import type { ServiceInputType } from "../../api/types/ServiceInputType.ts";
import { placeKeyFor } from "../schemas/keys.ts";
import { readNumber } from "../schemas/numbers.ts";
import { keyOf } from "../schemas/objects/naming.ts";
import { type Readable, readableOf } from "../transactions/proposals.ts";

/** The same on the server. */
export const MAX_INPUTS = 10;

/** Something that whoever calls the service gives. */
export interface DraftInput {
  /** Only here, to tell them apart. */
  id: number;
  /** Once it is saved: it never changes any more. */
  key: string | null;
  labels: Labels;
  type: ServiceInputType;
  required: boolean;
  /** Key of a norm: only for a text. */
  norm: string | null;
}

export const INPUT_TYPES: ServiceInputType[] = ["text", "number", "date", "boolean"];
export const NEW_INPUT = { key: null, labels: {}, type: "text", required: false, norm: null } as const;

/** Those of a service, in the order that they run. */
export type Script = "parameters" | "body" | "keep";

export interface ServiceSettings extends Record<Script, string> {
  labels: Labels;
  effect: ServiceEffect;
  /** Full name of a contract, and key of one of its methods. */
  contract: string;
  method: string;
  object: string | null;
  inputs: DraftInput[];
}

/** What a service starts with, once someone chose what it calls. */
export const startedWith = (chosen: Pick<ServiceSettings, "contract" | "method" | "object">): ServiceSettings => ({
  ...chosen,
  labels: {},
  effect: effectOf(chosen.method),
  inputs: [],
  parameters: "",
  body: "",
  keep: "",
});

/** What a method does, as far as its verb tells. */
export const effectOf = (method: string): ServiceEffect => (/^(GET|HEAD) /.test(method) ? "reads" : "changes");

/** The next one: never one that something had before. */
export const nextId = (parts: { id: number }[]) => Math.max(-1, ...parts.map(({ id }) => id)) + 1;

export function settingsOf({ labels, definition }: Pick<Service, "labels" | "definition">): ServiceSettings {
  const { effect, contract, method, object, inputs, parameters, body, keep } = definition;
  return {
    labels,
    effect,
    contract,
    method,
    object,
    parameters,
    body,
    keep,
    inputs: inputs.map(({ key, labels: names, type = "text", required = false, norm = null }, id) => ({
      id,
      key,
      labels: names,
      type,
      required,
      norm,
    })),
  };
}

/** Their keys, that come from their names in English until they are saved. */
export function keysOf(inputs: Pick<DraftInput, "key" | "labels">[]): string[] {
  const taken = inputs.flatMap(({ key }) => (key === null ? [] : [key]));
  return inputs.map(({ key, labels }) => {
    if (key !== null) return key;
    const made = keyOf(labels, taken, placeKeyFor);
    if (made) taken.push(made);
    return made;
  });
}

/** The same while it is tried: whatever has no name yet has a key too. */
export const triedKeys = (inputs: DraftInput[]) =>
  keysOf(inputs).map((key, index) => key || `unnamed_${inputs[index]!.id}`);

/**
 * What the server knows. `names`: those to send for each input, that may refuse one that lacks
 * something. `trying`: whatever has no name yet gets one, for the time of a call.
 */
export function definitionOf(
  { effect, contract, method, object, inputs, parameters, body, keep }: ServiceSettings,
  names: (input: DraftInput, field: string) => Labels,
  trying: Language | null = null,
): ServiceDefinition {
  const keys = trying === null ? keysOf(inputs) : triedKeys(inputs);
  return {
    type: "open_api",
    effect,
    contract,
    method,
    object,
    parameters,
    body,
    keep,
    // As the server writes them: a text that nothing is asked of has nothing more to tell.
    inputs: inputs.map((input, index) => {
      const { type, required, norm } = input;
      const key = keys[index]!;
      return {
        key,
        labels:
          trying === null
            ? names(input, `definition.inputs[${index}].labels.`)
            : { ...input.labels, [trying]: input.labels[trying]?.trim() || key },
        ...(type !== "text" && { type }),
        ...(required && { required }),
        ...(norm !== null && { norm }),
      };
    }),
    // The server works them out.
    reads: [],
    gives: [],
  };
}

/** One of the results, in a line: « 12 quai des Belges, 13001, Marseille ». */
export const resultText = (result: Partial<Record<string, string>>): string =>
  Object.values(result).filter(Boolean).join(", ");

/** Whether it can fill in a table, where only one text is typed: the server refuses the others. */
export const takesOneText = ({ object, inputs }: Pick<ServiceDefinition, "object" | "inputs">) =>
  object === null && inputs.length === 1 && (inputs[0]!.type ?? "text") === "text";

/** What was typed, as the service takes it. The server says why it refuses the rest. */
export function givenAs(type: ServiceInputType, text: string): unknown {
  if (type === "number") return readNumber(text) ?? text;
  if (type === "boolean") return text === "" ? null : text === "true";
  return text;
}

/** What a script can read, or has to give, as a contract tells it. */
export const fieldsIn = (models: ContractModel[], shape: ContractShape | null | undefined): Readable[] =>
  shape ? readableOf({ models, methods: [{ name: "", body: shape }] }, "") : [];

/** Whether the CRM knows how to write it. */
export const isWritten = (body: ContractBody | null) => body !== null && body.writing !== "other";

/** In the order of reading, for people. */
export const pretty = (value: unknown) => JSON.stringify(value, null, 2);

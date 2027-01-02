/** What a button of a step asks for, while someone sets it, then while someone answers. */
import type { Field } from "../../api/types/Field.ts";
import type { FollowedButton } from "../../api/types/FollowedButton.ts";
import type { ServiceField } from "../../api/types/ServiceField.ts";
import type { WorkflowAsked } from "../../api/types/WorkflowAsked.ts";
import type { JsonValue } from "../../api/types/serde_json/JsonValue.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { type DraftObject, draftOf, valueOf } from "../schemas/values.ts";

const PROPERTY = "extended.";

/** Those that a button can ask for: the server refuses the others. */
export const askable = (fields: ServiceField[]) =>
  fields.filter(
    ({ key, type }) =>
      key.startsWith(PROPERTY) || (!key.startsWith("specializations.") && type !== "record"),
  );

/** One more field, that nobody chose yet. */
export const newAsked = (): WorkflowAsked => ({ field: "", required: true, filled: false });

/** The same in another order. */
export function movedAsked(asks: WorkflowAsked[], rank: number, by: -1 | 1): WorkflowAsked[] {
  const one = asks[rank];
  return one ? asks.toSpliced(rank, 1).toSpliced(rank + by, 0, one) : asks;
}

export interface Answers {
  /** Of the properties, by their own key. */
  drafts: DraftObject;
  /** Of the fields of the CRM. */
  own: Record<string, JsonValue>;
}

/** The property that it asks for, as the company made it. */
export function propertyOf(asked: ServiceField, properties: Field[]): Field | undefined {
  if (!asked.key.startsWith(PROPERTY)) return undefined;
  const key = asked.key.slice(PROPERTY.length);
  const found = properties.find((field) => field.key === key);
  // The button can need what the record does not.
  return found && { ...found, required: asked.required };
}

export function firstAnswers(
  { asks, start }: Pick<FollowedButton, "asks" | "start">,
  properties: Field[],
  schemas: ExtendedSchema[],
): Answers {
  const answers: Answers = { drafts: {}, own: {} };
  for (const field of asks) {
    const property = propertyOf(field, properties);
    const value = start[field.key];
    if (property) answers.drafts[property.key] = draftOf(property, value, schemas);
    else answers.own[field.key] = value ?? null;
  }
  return answers;
}

/** What is sent: each field, even empty, for what was there to go away. */
export const answersOf = (
  asks: ServiceField[],
  { drafts, own }: Answers,
  properties: Field[],
  schemas: ExtendedSchema[],
): { [key: string]: JsonValue } =>
  Object.fromEntries(
    asks.map((field) => {
      const property = propertyOf(field, properties);
      const value = property ? valueOf(property, drafts[property.key], schemas) : own[field.key];
      return [field.key, value ?? null];
    }),
  );

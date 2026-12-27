import type { Field } from "../../api/types/Field.ts";
import type { FieldType } from "../../api/types/FieldType.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { Color } from "../../ui/tiles.tsx";
import { nestedFields } from "./values.ts";

export const TYPES: Record<FieldType, { label: string; sign: string; color: Color }> = {
  text: { label: "Texte", sign: "Aa", color: "teal" },
  number: { label: "Nombre", sign: "N°", color: "blue" },
  date: { label: "Date", sign: "31", color: "green" },
  boolean: { label: "Oui ou non", sign: "✓", color: "orange" },
  choice: { label: "Choix dans une liste", sign: "A/B", color: "pink" },
  object: { label: "Groupe de champs", sign: "{ }", color: "purple" },
};

export function typeText(field: Field, schemas: SchemaDetail[]): string {
  if (field.type === "object") {
    const labels = nestedFields(field, schemas)
      .filter((nested) => !nested.archived_at)
      .map((nested) => nested.label);
    return `${field.multiple ? "Groupe répétable" : "Groupe"} : ${labels.join(", ") || "aucun champ"}`;
  }
  const text =
    field.type === "choice" ? `Choix : ${field.options.join(", ")}` : TYPES[field.type].label;
  return field.multiple ? `${text} (plusieurs valeurs)` : text;
}

/** One choice per line. */
export function choicesOf(text: string): string[] {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => line !== "");
}

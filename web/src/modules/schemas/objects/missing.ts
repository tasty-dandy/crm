import type { Property, Value } from "../../../property-grid/index.ts";

/**
 * The keys of the texts that must be typed and are not. What cannot be changed is never missing,
 * and the server says better than « à remplir » what to choose in a list.
 */
export const missingIn = (properties: Property[], values: Record<string, Value>): string[] =>
  properties.flatMap((property) =>
    property.type === "text" &&
    property.required &&
    !property.readOnly &&
    String(values[property.key] ?? "").trim() === ""
      ? [property.key]
      : [],
  );

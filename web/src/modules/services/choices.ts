/** What a service can be set on: the contracts and the objects within reach of its module. */
import type { ExternalContract } from "../../api/types/ExternalContract.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import { t } from "../../i18n/index.ts";
import { culture } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import type { ExtendedSchema } from "../schemas/schema.ts";
import { activeFields } from "../schemas/values.ts";
import type { Readable } from "../transactions/proposals.ts";
import type { Building } from "../widgets/arrange/queries.ts";
import { blockOf, reaches } from "../widgets/blocks.ts";
import { fullName } from "./queries.ts";

/** None chosen. */
export const NONE = "";

interface Choice {
  value: string;
  label: string;
}

const sorted = (choices: Choice[]) => choices.toSorted((a, b) => a.label.localeCompare(b.label, culture));

/** Those of the module, then of the ones that it needs, with the name of each. */
export function contractChoices(
  data: Pick<Building, "modules">,
  module: Pick<OwnModule, "key">,
  contracts: ExternalContract[],
): Choice[] {
  const near = contracts.filter((one) => reaches(data, module.key, one.module));
  const told = near.map((one) => {
    const from = one.module === module.key ? undefined : data.modules.find(({ key }) => key === one.module);
    return {
      own: one.module === module.key,
      value: fullName(one),
      label: from ? t.services.contractFrom(one.name, named(from.labels)) : one.name,
    };
  });
  return [...sorted(told.filter(({ own }) => own)), ...sorted(told.filter(({ own }) => !own))].map(
    ({ value, label }) => ({ value, label }),
  );
}

export const objectChoices = (data: Building, module: Pick<OwnModule, "key">): Choice[] =>
  sorted(
    data.objects
      .filter(({ object }) => reaches(data, module.key, blockOf(data.structure, object) ?? ""))
      .map(({ object, one }) => ({ value: object, label: named(one) })),
  );

/** What a script reads in a record of this object, and the table where they are found. */
export function recordOf(
  { structure, objects }: Pick<Building, "structure" | "objects">,
  object: string,
  schemas: ExtendedSchema[],
): { name: string; table: string; fields: Readable[] } | null {
  const table = structure.tables.find((one) => one.kind === "object" && one.object === object);
  const known = objects.find((one) => one.object === object);
  if (!table?.target || !known) return null;
  const properties = activeFields(schemas.find(({ target }) => target === table.target));
  return {
    name: named(known.one),
    table: table.target,
    fields: [
      { name: "id", about: t.services.recordId },
      ...table.fields.map(({ key, names }) => ({ name: key, about: ownName(names) })),
      ...properties.map(({ key, labels }) => ({ name: key, about: named(labels) })),
    ],
  };
}

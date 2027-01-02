import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { Family } from "../../schemas/objects/Family.tsx";
import { CATEGORIES_PATH, categoryPath, newCategoryPath } from "../address.ts";
import { useCategories } from "./queries.ts";

/** In « Modules », among what is common to the company. */
export function ItsCategories() {
  const { can } = useTenant();
  const reads = can("schemas.write");
  const { data, error } = useCategories(reads);
  if (!reads) return null;
  const items = data?.categories
    .map(({ id, labels }) => ({ key: id, label: named(labels), to: categoryPath(id), deletable: data.add.off === null }))
    .toSorted((a, b) => a.label.localeCompare(b.label, culture));
  return (
    <Family
      id="service-categories"
      title={t.categories.title}
      intro={t.categories.intro}
      error={error}
      items={items}
      all={{ label: t.objects.seeAll, to: CATEGORIES_PATH }}
      add={data && !data.add.off && { label: ownName(data.add.names), to: newCategoryPath }}
    />
  );
}

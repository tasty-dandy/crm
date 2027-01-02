import { type ReactNode, useEffect, useId, useMemo } from "react";
import type { ModuleArchive } from "../../../api/types/ModuleArchive.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { Structure } from "../../../api/types/Structure.ts";
import { useTenant } from "../../../core/tenant.ts";
import { culture, t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { ItsEvents } from "../../events/ItsEvents.tsx";
import { useGuards } from "../../guards/queries.ts";
import { usePresets } from "../../presets/queries.ts";
import { ItsCategories } from "../../services/categories/ItsCategories.tsx";
import { ItsContracts } from "../../services/contracts/ItsContracts.tsx";
import { ItsPublicForms } from "../../publicForms/ItsPublicForms.tsx";
import { ItsRelations } from "../../relations/ItsRelations.tsx";
import { ItsServices } from "../../services/ItsServices.tsx";
import { ItsTransactions } from "../../transactions/ItsTransactions.tsx";
import { ItsWidgets } from "../../widgets/build/ItsWidgets.tsx";
import { ItsForms } from "../../widgets/forms/ItsForms.tsx";
import { ItsPages } from "../../widgets/pages/ItsPages.tsx";
import { ItsAutomations } from "../../workflows/automations/ItsAutomations.tsx";
import { ItsWorkflows } from "../../workflows/ItsWorkflows.tsx";
import { useLists, useNorms, useSchemas } from "../queries.ts";
import { Family, type FamilyItem } from "./Family.tsx";
import { rememberModule } from "./lastModule.ts";
import { ItsObjects, OPENING, Side } from "./Layout.tsx";
import { listUsers, normUsers, objectOf, objectsOf, type Scope, scopeOf } from "./model.ts";
import { pathTo } from "./place.ts";

interface Props {
  structure: Structure;
  /** Those that the tenant made. */
  modules: OwnModule[];
  /** Key of the one on the screen, `null` for a new one. */
  module: string | null;
  /** The one on the screen, if it is archived. */
  archived?: ModuleArchive | undefined;
  /** The object on the screen, or the last one that was. */
  object?: string;
  /** What is on the screen, for what the address does not tell. */
  current?: {
    /** The name of an object, `NEW_OBJECT`, or where an archived one is. */
    object?: string | null;
    list?: string | null;
    norm?: string | null;
    newNorm?: boolean;
  };
}

/** On the left of « Modules »: all that a module has, then what is common to the company. */
export function ModuleSide({ structure, modules, module, archived, object, current = {} }: Props) {
  const { tenant, can } = useTenant();
  const schemas = useSchemas();
  const lists = useLists();
  const objects = objectsOf(structure);
  const main = object ?? (objects.find(({ block }) => block === module) ?? objects[0]!).object;
  const scope = useMemo(
    () => schemas.data && lists.data && scopeOf(structure, schemas.data, lists.data, main, can),
    [structure, schemas.data, lists.data, main, can],
  );
  useEffect(() => {
    if (module !== null && !archived) rememberModule(tenant.id, module);
  }, [tenant.id, module, archived]);
  /** One that the tenant made. */
  const own = modules.some(({ key }) => key === module) ? module : null;
  return (
    <Side structure={structure} modules={modules} module={module} archived={archived}>
      {module !== null && (
        <>
          <Group title={t.objects.groups.data}>
            <ItsObjects
              structure={structure}
              modules={modules}
              module={module}
              current={current.object ?? null}
            />
            {own !== null && <ItsRelations module={own} />}
            {scope && <ItsLists scope={scope} module={own} current={current.list ?? null} />}
          </Group>
          <Group title={t.objects.groups.screens}>
            <ItsPages structure={structure} module={module} />
            <ItsWidgets structure={structure} module={module} />
            {own !== null && <ItsForms module={own} />}
            {own !== null && <ItsPublicForms module={own} />}
          </Group>
          <Group title={t.objects.groups.automation}>
            {own !== null && (
              <>
                <ItsTransactions module={own} />
                <ItsContracts module={own} />
                <ItsServices module={own} />
                <ItsWorkflows module={own} />
                <ItsAutomations module={own} />
              </>
            )}
            {own === null && <ItsServices module={null} />}
            <ItsEvents module={module} own={own !== null} />
          </Group>
        </>
      )}
      <Group title={t.objects.groups.company}>
        <Guards />
        <Presets />
        <Norms
          scope={scope ?? undefined}
          object={main}
          current={current.norm ?? null}
          making={current.newNorm ?? false}
        />
        <ItsCategories />
      </Group>
    </Side>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="objects-group">
      <h2 id={id}>{title}</h2>
      {children}
    </section>
  );
}

const byName = (items: FamilyItem[]) =>
  items.toSorted((a, b) => a.label.localeCompare(b.label, culture));

/** The lists of values that the tenant made. A field makes its own, and so does the diagram. */
function ItsLists({
  scope,
  module,
  current,
}: {
  scope: Scope;
  /** `null`: those that nothing says the module of, which are with the objects of the CRM. */
  module: string | null;
  current: string | null;
}) {
  const { tenant, can } = useTenant();
  const writes = can("schemas.write") && !tenant.settings_locked;
  const lists = scope.ownLists.filter((list) => list.module === module);
  if (lists.length === 0) return null;
  return (
    <Family
      id="lists"
      title={t.objects.lists}
      intro=""
      items={byName(
        lists.map(({ key, labels }) => ({
          key,
          label: named(labels),
          detail: listUsers(scope, key).length > 0 ? undefined : t.objects.noUser,
          // One that is used stays: its grid names what uses it.
          deletable: writes && listUsers(scope, key).length === 0,
          to: pathTo(objectOf(scope, key), { kind: "table", table: key }),
          state: OPENING,
          current: key === current,
        })),
      )}
    />
  );
}

function Guards() {
  const { tenant, can } = useTenant();
  const { data, error } = useGuards();
  const deletable = can("guards.write") && !tenant.settings_locked;
  const texts = t.guards;
  return (
    <Family
      id="guards"
      title={texts.title}
      intro={texts.intro}
      error={error}
      items={
        data &&
        byName(data.map(({ id, labels }) => ({ key: id, label: named(labels), to: `objets/guards/${id}`, deletable })))
      }
      all={{ label: t.objects.seeAll, to: "objets/guards" }}
      add={
        deletable && { label: texts.create, to: "objets/guards/nouveau" }
      }
    />
  );
}

function Presets() {
  const { tenant, can } = useTenant();
  const { data, error } = usePresets();
  const deletable = can("presets.write") && !tenant.settings_locked;
  const texts = t.presets;
  return (
    <Family
      id="presets"
      title={texts.title}
      intro={texts.intro}
      error={error}
      items={
        data &&
        byName(data.map(({ id, labels }) => ({ key: id, label: named(labels), to: `objets/presets/${id}`, deletable })))
      }
      all={{ label: t.objects.seeAll, to: "objets/presets" }}
      add={
        deletable && { label: texts.create, to: "objets/presets/nouveau" }
      }
    />
  );
}

/** Those that the tenant made for all its modules. */
function Norms({
  scope,
  object,
  current,
  making,
}: {
  scope: Scope | undefined;
  /** Beside which they are shown. */
  object: string;
  current: string | null;
  making: boolean;
}) {
  const { tenant, can } = useTenant();
  const { data, error } = useNorms();
  const writes = can("schemas.write") && !tenant.settings_locked;
  return (
    <Family
      id="norms"
      title={t.norms.title}
      intro={t.norms.intro}
      error={error}
      items={
        data && scope &&
        byName(
          data
            .filter(({ module }) => !module)
            .map(({ key, labels }) => ({
              key,
              label: named(labels),
              detail: normUsers(scope, key).length > 0 ? undefined : t.objects.noUser,
              // One that is used stays: its grid names what uses it.
              deletable: writes && normUsers(scope, key).length === 0,
              to: pathTo(object, { kind: "norm", norm: key }),
              state: OPENING,
              current: key === current,
            })),
        )
      }
      add={
        writes && {
          label: t.norms.add,
          to: pathTo(object, { kind: "newNorm" }),
          state: OPENING,
          current: making,
        }
      }
    />
  );
}

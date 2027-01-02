import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Family } from "../schemas/objects/Family.tsx";
import { useOwnModules } from "../schemas/queries.ts";
import { newServicePath, servicePath } from "./address.ts";
import { offersOf } from "./offers.ts";
import { fullName, useOffers, useServices } from "./queries.ts";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";

/** The service of the CRM for the addresses. */
const FIND_ADDRESS = "crm:find_address";

/**
 * In « Modules »: the services that one of them can call, and who proposes each. `module`: `null`
 * for the base one, which has those of the CRM.
 */
export function ItsServices({ module }: { module: string | null }) {
  const { can } = useTenant();
  const deletable = useModuleLock() === null;
  const reads = can("schemas.write");
  const { data, error } = useOffers(module, reads);
  const services = useServices(reads);
  const modules = useOwnModules().data ?? [];
  if (!reads) return null;
  const known = data && services.data;
  const by = (key: string | null) => {
    if (key === null) return t.services.byCrm;
    const labels = modules.find((one) => one.key === key)?.labels;
    return t.services.byModule(labels ? named(labels) : key);
  };
  return (
    <Family
      id="services"
      title={t.services.title}
      intro={t.services.intro}
      error={error ?? services.error}
      items={
        known &&
        offersOf(
          data.filter((offer) => module !== null || offer.module === null),
          module,
        ).map((offer) => {
          const described = known.find((one) => fullName(one) === offer.name);
          return {
            key: offer.name,
            label: named(offer.labels),
            detail: [offer.category && named(offer.category), by(offer.module)].filter(Boolean).join(" · "),
            // It is used, or not, where the addresses are.
            ...(offer.name === FIND_ADDRESS && { to: "objets/account/tables/accounts.addresses", current: false }),
            // The CRM's own: there is nothing to set.
            ...(described && {
              to: servicePath(described.id),
              // One of another module is deleted there.
              deletable: deletable && offer.module === module,
            }),
          };
        })
      }
      add={
        module !== null &&
        can("schemas.create_modules") && { label: t.services.create, to: newServicePath(module) }
      }
    />
  );
}

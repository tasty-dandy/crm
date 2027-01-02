import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { Family } from "../../schemas/objects/Family.tsx";
import { contractPath, newContractPath } from "../address.ts";
import { useExternalContracts } from "./queries.ts";
import { useModuleLock } from "../../schemas/objects/ModuleGrid.tsx";

/** In « Modules »: what the services of one of them can ask other programs. */
export function ItsContracts({ module }: { module: string }) {
  const { can } = useTenant();
  const deletable = useModuleLock() === null;
  const reads = can("schemas.write");
  const { data, error } = useExternalContracts(reads);
  if (!reads) return null;
  const its = data?.contracts.filter((contract) => contract.module === module);
  return (
    <Family
      id="external-contracts"
      title={t.contracts.title}
      intro={t.contracts.intro}
      error={error}
      items={its?.map(({ id, name, to_approve }) => ({
        key: id,
        label: name,
        to: contractPath(id),
        deletable,
        ...(to_approve && { waits: t.contracts.approval.waits }),
      }))}
      add={
        can("schemas.create_modules") && { label: t.contracts.create, to: newContractPath(module) }
      }
    />
  );
}

import type { SpaceLevel } from "../api/types/SpaceLevel.ts";
import { t } from "../i18n/index.ts";
import { ENTRY_NOTE } from "../ui/controls.tsx";
import { size } from "../ui/format.ts";
import { GeneralLink } from "./moves.tsx";
import { GIGABYTE } from "./servers.ts";
import { useTenant } from "./tenant.ts";

export const LEVEL_LOOKS: Record<SpaceLevel, string> = {
  soon_full: "warm",
  full: "grave",
  blocked: "stop",
};

export const LEVEL_CHIPS: Record<SpaceLevel, string> = {
  soon_full: "prospect",
  full: "grave",
  blocked: "stop",
};

/** From this share of the space on, nobody can add nor change anything. */
const BLOCKED_FROM = 1.1;

/** What is about to happen, or happened, for those who can ask for more space. */
export function spaceHelp(level: SpaceLevel, spaceGb: number | null): string {
  const texts = t.customers.warnings;
  if (level === "blocked") return texts.blockedHelp;
  if (level === "soon_full" || spaceGb === null) return texts.soonHelp;
  return texts.fullHelp(size(spaceGb * GIGABYTE * BLOCKED_FROM));
}

/** Told on every page of a tenant, as long as the server says so. */
export function TenantSpaceNote() {
  const { space } = useTenant().tenant;
  if (!space) return null;
  const { level, details } = space;
  const texts = t.customers.warnings;
  return (
    <output className={`banner ${LEVEL_LOOKS[level]}`}>
      <span id={ENTRY_NOTE}>
        <strong>{texts[level]}</strong>{" "}
        {details ? (
          <>
            {details.space_gb !== null &&
              `${t.servers.usedOf(size(details.used), size(details.space_gb * GIGABYTE))}. `}
            {spaceHelp(level, details.space_gb)}
          </>
        ) : (
          texts.blockedForMembers
        )}
      </span>
      {details && <GeneralLink page="/?choix">{t.core.seeMyTenants}</GeneralLink>}
    </output>
  );
}

import type { Environment } from "../api/types/Environment.ts";
import type { SettingsVersion } from "../api/types/SettingsVersion.ts";

/** The number of a version, dark for the one that the production has. */
export function VersionTile({
  version,
  production,
  used = true,
}: {
  version: SettingsVersion | null;
  production: Environment | undefined;
  used?: boolean;
}) {
  const same = version && version.number === production?.version?.number;
  return (
    <span className={`tile version ${!version || !used ? "none" : same ? "ink" : "blue"}`}>
      {version ? `v${version.number}` : "–"}
    </span>
  );
}

import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router";
import type { Profile } from "../api/types/Profile.ts";
import { t } from "../i18n/index.ts";
import { size } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { colorOf, LetterTile } from "../ui/tiles.tsx";
import { accessQuery } from "./queries.ts";
import { roleOf } from "./tenant.ts";
import { UnfinishedTenant } from "./UnfinishedTenant.tsx";

/** What the person is in one of their tenants, as soon as it tells it. */
function Role({ tenant }: { tenant: string }) {
  const { data, error } = useQuery(accessQuery(tenant));
  if (data) return <span className="muted">{roleOf(data)}</span>;
  return <span className="muted">{error ? t.core.outOfReach : "\u00a0"}</span>;
}

const weight = (bytes: number | null | undefined) =>
  typeof bytes === "number" && <span className="muted">{size(bytes)}</span>;

export const goesOn = (profile: Profile | undefined) =>
  profile?.creations.find((tenant) => !tenant.failure);

/** Those that the person may enter, then those that they are creating. */
export function TenantList({
  profile,
  sizes,
}: {
  profile: Profile;
  /** In bytes, for those that are known. */
  sizes?: Map<string, number | null>;
}) {
  const inProgress = goesOn(profile);
  return (
    <>
      <h2>{t.core.where}</h2>
      <ul className="stack tight">
        {profile.tenants.map((tenant) => (
          <li key={tenant.id}>
            <Link className="choice" to={`/${tenant.slug}`}>
              <LetterTile name={tenant.name} color={colorOf(tenant.id)} />
              <span className="lines grow">
                <strong>{tenant.name}</strong>
                <Role tenant={tenant.id} />
              </span>
              {weight(sizes?.get(tenant.id))}
              <Icon name="right" />
            </Link>
          </li>
        ))}
        {profile.creations.map((tenant) => (
          <li key={tenant.id}>
            <UnfinishedTenant tenant={tenant} />
          </li>
        ))}
      </ul>
      {inProgress && <p className="muted">{t.core.creationGoesOn(inProgress.name)}</p>}
    </>
  );
}

import { useParams } from "react-router";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { LinkButton, LoadFailure, Loading, usePageTitle } from "../../../ui/controls.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import type { OwnPage } from "../../../api/types/OwnPage.ts";
import { pathToPage } from "../address.ts";
import { useOwnPages } from "../arrange/queries.ts";
import { Shown } from "./Shown.tsx";

/** A page that the tenant made, for those who may open it. */
export function SeenPage() {
  const { module, page: key } = useParams();
  const { can } = useTenant();
  const { data, error, refetch } = useOwnPages();
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const page = data.find((one) => one.module === module && one.key === key);
  // The server refuses it too.
  return page && can(page.read) ? <Seen key={page.id} page={page} /> : <UnknownPage />;
}

function Seen({ page }: { page: OwnPage }) {
  const { path, can } = useTenant();
  const name = named(page.labels);
  usePageTitle(name);
  return (
    <div className="stack">
      <div className="row apart">
        <h1>{name}</h1>
        {can("schemas.create_modules") && (
          <LinkButton to={path(pathToPage(page.module, page.key))}>
            <Icon name="pen" /> {t.pages.compose}
          </LinkButton>
        )}
      </div>
      <Shown page={page} />
    </div>
  );
}

import { type ReactNode, useState } from "react";
import { useLocation, useParams } from "react-router";
import type { OwnPage } from "../../../api/types/OwnPage.ts";
import { useTenant } from "../../../core/tenant.ts";
import { UnknownPage } from "../../../core/TenantShell.tsx";
import { t } from "../../../i18n/index.ts";
import { named } from "../../../i18n/names.ts";
import { BackLink, LinkButton, LoadFailure, Loading, usePageTitle } from "../../../ui/controls.tsx";
import { Icon } from "../../../ui/Icon.tsx";
import { OwnList } from "../../own/OwnList.tsx";
import { useKinds } from "../../own/queries.ts";
import { readOf } from "../../records/kind.ts";
import { type Linked, pathToPage } from "../address.ts";
import { useOwnPages } from "../arrange/queries.ts";
import { Shown } from "./Shown.tsx";

/** A page that the tenant made, for those who may open it. */
export function SeenPage() {
  const { module, page: key } = useParams();
  const { can } = useTenant();
  const { data, error, refetch } = useOwnPages();
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const page = data.find((one) => one.module === module && one.key === key);
  // The server refuses it too. A title is no page.
  return page && page.kind !== "title" && can(page.read) ? (
    <Seen key={page.id} page={page} />
  ) : (
    <UnknownPage />
  );
}

function Seen({ page }: { page: OwnPage }) {
  const { path, can } = useTenant();
  // It stays there while the address changes, with a search for instance.
  const [from] = useState((useLocation().state as Linked | null)?.from);
  const name = named(page.labels);
  const compose = can("schemas.create_modules") && (
    <LinkButton to={path(pathToPage(page.module, page.key))}>
      <Icon name="pen" /> {page.kind === "list" ? t.pages.set : t.pages.compose}
    </LinkButton>
  );
  return (
    <div className="stack">
      {from && <BackLink to={from}>{t.pages.back}</BackLink>}
      {page.kind === "list" ? (
        <SeenList object={page.object} name={name} tools={compose} />
      ) : (
        <>
          <Titled name={name} tools={compose} />
          <Shown page={page} />
        </>
      )}
    </div>
  );
}

function Titled({ name, tools }: { name: string; tools: ReactNode }) {
  usePageTitle(name);
  return (
    <div className="row apart">
      <h1>{name}</h1>
      {tools}
    </div>
  );
}

/** The page gives no right on the records. */
function SeenList({
  object,
  name,
  tools,
}: {
  object: string | null;
  name: string;
  tools: ReactNode;
}) {
  const { can } = useTenant();
  const { data, error, refetch } = useKinds();
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const kind = data.find((one) => one.name === object);
  if (kind && can(readOf(kind))) return <OwnList kind={kind} title={name} tools={tools} />;
  return (
    <>
      <Titled name={name} tools={tools} />
      <p className="card">{t.pages.nothingForYou}</p>
    </>
  );
}

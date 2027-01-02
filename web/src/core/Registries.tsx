import { useQuery } from "@tanstack/react-query";
import { Link } from "react-router";
import type { AllowedRegistry } from "../api/types/AllowedRegistry.ts";
import type { RegistryChange } from "../api/types/RegistryChange.ts";
import { t } from "../i18n/index.ts";
import { LinkButton, LoadFailure, Loading, usePageTitle } from "../ui/controls.tsx";
import { list, moment } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { IconTile } from "../ui/tiles.tsx";
import { REGISTRIES_PAGE, registriesQuery } from "./registries.ts";

/** Where the modules of all the companies may take services written in Rust. */
export function Registries() {
  usePageTitle(t.registries.title);
  const content = useQuery(registriesQuery);
  const add = (
    <LinkButton primary to={`${REGISTRIES_PAGE}/nouveau`}>
      <Icon name="plus" />
      {t.registries.add}
    </LinkButton>
  );
  const none = content.data?.registries.length === 0;
  return (
    <div className="stack">
      <div className="row apart">
        <div className="page-title">
          <IconTile icon="code" color="teal" size="large" />
          <h1>{t.registries.title}</h1>
        </div>
        {content.data && !none && add}
      </div>
      {!none && <p className="muted">{t.registries.intro}</p>}
      {content.data ? (
        <>
          {none ? (
            <div className="card centered">
              <h2>{t.registries.none}</h2>
              <p className="muted">{t.registries.noneHelp}</p>
              {add}
            </div>
          ) : (
            <>
              <Silent count={content.data.silent} />
              <div className="card table-card scroll">
                <Table registries={content.data.registries} />
              </div>
            </>
          )}
          <Changes changes={content.data.changes} named />
        </>
      ) : content.error ? (
        <LoadFailure error={content.error} retry={() => void content.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function Table({ registries }: { registries: AllowedRegistry[] }) {
  return (
    <table aria-label={t.registries.title}>
      <thead>
        <tr>
          <th scope="col">{t.common.name}</th>
          <th scope="col">{t.registries.address}</th>
          <th scope="col">{t.registries.access}</th>
          <th scope="col">{t.registries.usedBy}</th>
        </tr>
      </thead>
      <tbody>
        {registries.map((registry) => (
          <tr key={registry.id}>
            <th scope="row">
              <Link to={`${REGISTRIES_PAGE}/${registry.id}`}>{registry.name}</Link>
            </th>
            <td>{registry.address}</td>
            <td>{accessOf(registry)}</td>
            <td>{t.registries.services(registry.uses)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

export const accessOf = ({ username }: AllowedRegistry) =>
  username === null ? t.registries.public : t.registries.keyKept;

export function Silent({ count }: { count: number }) {
  return count > 0 && <output className="banner warm">{t.registries.silent(count)}</output>;
}

/** Who did what, the newest first. */
export function Changes({ changes, named }: { changes: RegistryChange[]; named?: boolean }) {
  if (changes.length === 0) return null;
  return (
    <section className="card stack" aria-label={t.registries.changes}>
      <h2>{t.registries.changes}</h2>
      <ul className="databases">
        {changes.map((change) => (
          <li key={`${change.at} ${change.name}`} className="row apart">
            <span className="grow lines">
              <strong>{toldAs(change)}</strong>
              {named && (
                <span className="muted">
                  {change.name} · {change.address}
                </span>
              )}
            </span>
            <span className="muted">{t.registries.by(change.by, moment(change.at))}</span>
          </li>
        ))}
      </ul>
    </section>
  );
}

function toldAs({ change, what }: RegistryChange): string {
  if (change !== "changed") return t.registries[change];
  return t.registries.changed(list(what.map((one) => t.registries.parts[one])));
}

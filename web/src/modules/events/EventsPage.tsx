/** All that can happen in the application, with what makes use of it. */
import type { ReactNode } from "react";
import { Link, useLocation } from "react-router";
import type { ApplicationEvents } from "../../api/types/ApplicationEvents.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import type { StandardEvent } from "../../api/types/StandardEvent.ts";
import type { Usage } from "../../api/types/Usage.ts";
import { useTenant } from "../../core/tenant.ts";
import { Uses } from "../../core/Uses.tsx";
import { culture, t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { BackLink, LinkButton, LoadFailure, Loading, usePageTitle } from "../../ui/controls.tsx";
import { lastModule, placeOfModule } from "../schemas/objects/lastModule.ts";
import { Layout } from "../schemas/objects/Layout.tsx";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import { useStructure } from "../schemas/objects/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import { eventPath, newEventPath } from "./address.ts";
import { useApplicationEvents } from "./queries.ts";
import "../widgets/build/build.css";

export function EventList() {
  const { tenant, path } = useTenant();
  const { pathname } = useLocation();
  usePageTitle(t.events.title);
  const [events, modules, structure] = [useApplicationEvents(), useOwnModules(), useStructure()];
  const lock = useModuleLock();
  if (!events.data || !modules.data || !structure.data) {
    const error = events.error ?? modules.error ?? structure.error;
    const again = () =>
      void Promise.all([events.refetch(), modules.refetch(), structure.refetch()]);
    return error ? <LoadFailure error={error} retry={again} /> : <Loading />;
  }
  const { own, standard } = events.data;
  // They are of every module: the one where someone was stays beside them.
  const known = { structure: structure.data, modules: modules.data };
  const module = lastModule(tenant.id, known);
  const from = placeOfModule(known, module);
  const isOwn = modules.data.some(({ key }) => key === module);
  const create = !lock && (
    <LinkButton primary to={path(newEventPath(isOwn ? module : undefined))}>
      {t.events.create}
    </LinkButton>
  );
  return (
    <Layout side={<ModuleSide {...known} module={module} />} path={pathname}>
    <div className="building stack">
      <BackLink to={path(from.to)}>{t.objects.backTo(from.name)}</BackLink>
      <div className="row apart">
        <h2>{t.events.title}</h2>
        {own.length > 0 && create}
      </div>
      {lock && (
        <div className="banner warm">
          <span>{lock.why}</span>
          {lock.action}
        </div>
      )}
      <section className="stack tight">
        <h3>{t.events.own}</h3>
        {own.length === 0 ? (
          <div className="card stack">
            <p>
              {t.events.none} {t.events.intro}
            </p>
            {create && <div className="row">{create}</div>}
          </div>
        ) : (
          <Own events={own} modules={modules.data} />
        )}
      </section>
      <section className="stack tight">
        <h3>{t.events.standard}</h3>
        <Table
          label={t.events.standard}
          rows={standard.map((event) => ({
            key: event.name,
            name: standardName(event),
            from: t.events.crm,
            sent: t.events.automatic,
            heard: event.heard_by,
          }))}
        />
      </section>
    </div>
    </Layout>
  );
}

function Own({ events, modules }: { events: ApplicationEvents["own"]; modules: OwnModule[] }) {
  const { path } = useTenant();
  const sorted = events.toSorted((a, b) =>
    named(a.labels).localeCompare(named(b.labels), culture),
  );
  return (
    <Table
      label={t.events.own}
      rows={sorted.map(({ id, labels, key, module, sent_by, heard_by }) => ({
        key,
        name: (
          <Link className="link" to={path(eventPath(id))}>
            {named(labels)}
          </Link>
        ),
        from: t.events.module(
          named(modules.find((one) => one.key === module)?.labels ?? {}) || module,
        ),
        sent:
          sent_by.length > 0 ? (
            <Uses uses={sent_by} />
          ) : (
            <span className="muted">{t.events.unused}</span>
          ),
        heard: heard_by,
      }))}
    />
  );
}

/** « Fiche modifiée », or what only happens to one type of record. */
function standardName({ name, object, names }: StandardEvent): string {
  if (object && names) return t.workflows.eventOf(ownName(object), ownName(names));
  return t.events.facts[name as keyof typeof t.events.facts] ?? name;
}

interface Row {
  key: string;
  name: ReactNode;
  from: string;
  sent: ReactNode;
  heard: Usage[];
}

function Table({ label, rows }: { label: string; rows: Row[] }) {
  const texts = t.events;
  return (
    <div className="card table-card">
      <table aria-label={label}>
        <thead>
          <tr>
            <th scope="col">{texts.event}</th>
            <th scope="col">{texts.from}</th>
            <th scope="col">{texts.sentBy}</th>
            <th scope="col">{texts.heardBy}</th>
          </tr>
        </thead>
        <tbody>
          {rows.map(({ key, name, from, sent, heard }) => (
            <tr key={key}>
              <th scope="row">{name}</th>
              <td data-label={texts.from}>{from}</td>
              <td data-label={texts.sentBy}>{sent}</td>
              <td data-label={texts.heardBy}>
                {heard.length > 0 ? (
                  <Uses uses={heard} />
                ) : (
                  <span className="muted">{texts.nobody}</span>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

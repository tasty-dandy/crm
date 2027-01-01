/** The types of relation of a module, which change in the production too. */
import { useLocation, useNavigate, useSearchParams } from "react-router";
import type { RelationTypeDetail } from "../../api/types/RelationTypeDetail.ts";
import { useTenant } from "../../core/tenant.ts";
import { UnknownPage } from "../../core/TenantShell.tsx";
import { culture, t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { Button, LoadFailure, Loading, Opener, usePageTitle } from "../../ui/controls.tsx";
import { Layout } from "../schemas/objects/Layout.tsx";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import { useStructure } from "../schemas/objects/queries.ts";
import { useOwnModules } from "../schemas/queries.ts";
import "../widgets/build/build.css";
import { MODULE } from "../widgets/roundTrip.ts";
import { itsTypesPath, NEW, OPEN } from "./address.ts";
import { useObjects, useRelationTypes } from "./queries.ts";
import { EditType, NewType } from "./TypeDialog.tsx";

export function RelationTypeList() {
  const [params] = useSearchParams();
  const { pathname } = useLocation();
  const navigate = useNavigate();
  const { tenant, path, production } = useTenant();
  const texts = t.relations;
  usePageTitle(texts.types);
  const all = [useStructure(), useOwnModules(), useRelationTypes()] as const;
  const [structure, modules, types] = all;
  if (!structure.data || !modules.data || !types.data) {
    const error = all.find((one) => one.error)?.error;
    const again = () => void Promise.all(all.map((one) => one.refetch()));
    return error ? <LoadFailure error={error} retry={again} /> : <Loading />;
  }
  const module = modules.data.find(({ key }) => key === params.get(MODULE));
  if (!module) return <UnknownPage />;
  const { add } = types.data;
  const its = types.data.types
    .filter((one) => one.module === module.key)
    .toSorted(
      (a, b) =>
        Number(a.archived_at !== null) - Number(b.archived_at !== null) ||
        named(a.labels).localeCompare(named(b.labels), culture),
    );
  const open = params.get(OPEN);
  const opened = its.find(({ id }) => id === open);
  const show = (type?: string) =>
    void navigate(path(itsTypesPath(module.key, type)), { replace: true });
  const close = () => show();
  return (
    <Layout
      side={<ModuleSide structure={structure.data} modules={modules.data} module={module.key} />}
      path={pathname}
    >
      <div className="building stack">
        {tenant.settings_locked && !production && (
          <p className="banner plain">
            <span>
              <strong>{t.environments.production}.</strong> {texts.inProduction}
            </span>
          </p>
        )}
        <div className="row apart">
          <h2>{texts.typesOf(named(module.labels))}</h2>
          <Button primary locked={add.off !== null} onClick={() => show(NEW)}>
            {ownName(add.names)}
          </Button>
        </div>
        {its.length === 0 ? (
          <p className="card">
            {texts.none} {texts.intro}
          </p>
        ) : (
          <Table types={its} onOpen={show} />
        )}
      </div>
      {open === NEW && add.off === null && (
        <NewType from={{ module: module.key }} onClose={close} onDone={close} />
      )}
      {opened && <EditType key={opened.id} type={opened} onClose={close} />}
    </Layout>
  );
}

function Table({
  types,
  onOpen,
}: {
  types: RelationTypeDetail[];
  onOpen: (id: string) => void;
}) {
  const objects = useObjects();
  const texts = t.relations;
  const nameOf = (object: string) => {
    const names = objects(object)?.names;
    return names ? ownName(names) : object;
  };
  return (
    <div className="card table-card">
      <table>
        <thead>
          <tr>
            <th scope="col">{texts.oneWay}</th>
            <th scope="col">{texts.otherWay}</th>
            <th scope="col">{texts.between}</th>
            <th scope="col">{texts.usage}</th>
          </tr>
        </thead>
        <tbody>
          {types.map(({ id, labels, inverse, source, target, used, count, archived_at }) => (
            <tr key={id} className="opens">
              <th scope="row">
                <Opener onOpen={() => onOpen(id)}>{named(labels)}</Opener>{" "}
                {archived_at !== null && <span className="chip inactive">{texts.archived}</span>}
              </th>
              <td data-label={texts.otherWay}>{named(inverse)}</td>
              <td data-label={texts.between}>
                {nameOf(source)} ↔ {nameOf(target)}
              </td>
              <td data-label={texts.usage}>{!used ? texts.never : count > 0 ? texts.used(count) : texts.usedBefore}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

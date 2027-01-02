import type { ZoneSet } from "../../api/types/ZoneSet.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { number } from "../../i18n/words.ts";
import { LinkButton, LoadFailure, Loading, Opener, usePageTitle } from "../../ui/controls.tsx";
import { IconTile } from "../../ui/tiles.tsx";
import { draftPath, zoneSetPath } from "./address.ts";
import { BringFile } from "./BringFile.tsx";
import { useZoneSets } from "./queries.ts";
import "./territories.css";

/** What the company knows of its territory. */
export function TerritoryPage() {
  const texts = t.territories;
  usePageTitle(texts.title);
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="pin" color="teal" size="large" />
        <h1>{texts.title}</h1>
      </div>
      <ZoneSets />
    </div>
  );
}

function ZoneSets() {
  const texts = t.territories.zones;
  const { path } = useTenant();
  const found = useZoneSets();
  if (!found.data) {
    if (!found.error) return <Loading />;
    return <LoadFailure error={found.error} retry={() => void found.refetch()} />;
  }
  const { sets, drafts, bring } = found.data;
  return (
    <section className="stack tight" aria-labelledby="zone-sets">
      <h2 id="zone-sets">{texts.title}</h2>
      <p className="muted">{texts.intro}</p>
      {drafts.map((draft) => (
        <div key={draft.id} className="banner warm">
          <span>{texts.waiting(draft.name, draft.file_name)}</span>{" "}
          <LinkButton to={path(draftPath(draft.id))}>{texts.goOn}</LinkButton>
        </div>
      ))}
      {sets.length > 0 && <List sets={sets} />}
      {!bring.off && <BringFile action={bring} />}
      {bring.off && sets.length === 0 && <p className="card muted">{texts.none}</p>}
    </section>
  );
}

function List({ sets }: { sets: ZoneSet[] }) {
  const texts = t.territories.zones;
  const { path } = useTenant();
  return (
    <div className="card table-card">
      <table aria-labelledby="zone-sets">
        <thead>
          <tr>
            <th scope="col">{texts.set}</th>
            <th scope="col">{texts.source}</th>
            <th scope="col">{texts.zones}</th>
            <th scope="col">{texts.propertiesOf}</th>
          </tr>
        </thead>
        <tbody>
          {sets.map((set) => (
            <tr key={set.id} className="opens">
              <th scope="row">
                <Opener to={path(zoneSetPath(set.id))}>
                  <strong>{set.name}</strong>
                </Opener>
              </th>
              <td data-label={texts.source}>
                {set.source ?? set.file_name}
                {set.notice && <small className="muted zone-notice">{set.notice}</small>}
              </td>
              <td data-label={texts.zones}>{number(set.zones)}</td>
              <td data-label={texts.propertiesOf}>{set.columns.map(({ name }) => name).join(", ")}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import type { ZoneSet } from "../../api/types/ZoneSet.ts";
import type { ZoneSetInput } from "../../api/types/ZoneSetInput.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf } from "../../i18n/messages.ts";
import { ownName } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import {
  BackLink,
  Button,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  SavingButton,
  TextInput,
  usePageTitle,
} from "../../ui/controls.tsx";
import { Pages } from "../../ui/Pages.tsx";
import { useSettled } from "../../ui/useSettled.ts";
import { TERRITORY_PATH } from "./address.ts";
import { BringFile } from "./BringFile.tsx";
import { useRefreshZones, useZones, useZoneSet, ZONE_SETS, ZONES_SHOWN } from "./queries.ts";
import "./territories.css";
import { Progress, TwoMaps } from "./TwoMaps.tsx";
import { Together } from "./ZoneMap.tsx";

export function ZoneSetPage() {
  const { id } = useParams();
  const { path } = useTenant();
  const set = useZoneSet(id!);
  usePageTitle(set.data?.name ?? t.territories.zones.title);
  return (
    <div className="stack">
      <BackLink to={path(TERRITORY_PATH)}>{t.territories.title}</BackLink>
      {set.data ? (
        <One key={set.data.id} set={set.data} />
      ) : set.error ? (
        <LoadFailure error={set.error} retry={() => void set.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function One({ set }: { set: ZoneSet }) {
  const texts = t.territories.zones;
  const [together] = useState(() => new Together());
  const [doing, setDoing] = useState<"rename" | "delete" | null>(null);
  return (
    <>
      <div className="row apart">
        <div>
          <h1>{set.name}</h1>
          <p className="muted">{texts.zonesIn(set.zones, set.file_name)}</p>
          {set.source && (
            <p>
              {texts.source}
              {t.common.colon}
              {set.source}
            </p>
          )}
          {set.notice && <p>{set.notice}</p>}
        </div>
        <div className="row">
          {!set.delete.off && (
            <Button danger writes onClick={() => setDoing("delete")}>
              {ownName(set.delete.names)}
            </Button>
          )}
          {!set.rename.off && (
            <Button writes onClick={() => setDoing("rename")}>
              {ownName(set.rename.names)}
            </Button>
          )}
          {!set.replace.off && <BringFile action={set.replace} set={set.id} primary />}
        </div>
      </div>
      {set.computing && <Progress progress={set.computing} />}
      {set.without_cells > 0 && (
        <p className="banner warm">{texts.withoutCells(set.without_cells)}</p>
      )}
      <TwoMaps
        key={set.file_id}
        file={set.file_id}
        box={set.around}
        version={set.computing ? "before" : "done"}
        together={together}
      />
      <Zones set={set} />
      {doing === "rename" && <Renaming set={set} onClose={() => setDoing(null)} />}
      {doing === "delete" && <Deleting set={set} onClose={() => setDoing(null)} />}
    </>
  );
}

const told = (value: string | number | boolean | undefined) => {
  if (value === undefined) return "–";
  if (typeof value === "number") return number(value);
  return typeof value === "string" ? value : value ? t.common.yes : t.common.no;
};

function Zones({ set }: { set: ZoneSet }) {
  const texts = t.territories.zones;
  const [search, setSearch] = useState("");
  const [page, setPage] = useState(0);
  const zones = useZones(set.id, useSettled(search), page);
  const total = zones.data?.total ?? 0;
  return (
    <section className="stack tight" aria-labelledby="zones">
      <h2 id="zones">{texts.zones}</h2>
      <input
        type="search"
        aria-label={texts.search}
        placeholder={texts.search}
        value={search}
        onChange={({ target }) => {
          setSearch(target.value);
          setPage(0);
        }}
      />
      {zones.error && <LoadFailure error={zones.error} retry={() => void zones.refetch()} />}
      {zones.data && total === 0 && <p className="card muted">{texts.nothingFound}</p>}
      {zones.data && total > 0 && (
        <div className="card table-card scroll">
          <table aria-labelledby="zones">
            <thead>
              <tr>
                {set.columns.map(({ key, name }) => (
                  <th key={key} scope="col">
                    {name}
                  </th>
                ))}
                <th scope="col">{texts.cells}</th>
              </tr>
            </thead>
            <tbody>
              {zones.data.items.map((zone) => (
                <tr key={zone.id}>
                  {set.columns.map(({ key, name }) => (
                    <td key={key} data-label={name}>
                      {told(zone.properties[key])}
                    </td>
                  ))}
                  <td data-label={texts.cells}>{number(zone.cells)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <Pages page={page} size={ZONES_SHOWN} total={total} onChange={setPage} />
    </section>
  );
}

function Renaming({ set, onClose }: { set: ZoneSet; onClose: () => void }) {
  const texts = t.territories.zones;
  const { perform } = useTenant();
  const refresh = useRefreshZones();
  const [input, setInput] = useState<ZoneSetInput>({
    name: set.name,
    source: set.source,
    notice: set.notice,
  });
  const save = useAction({
    mutationFn: () => perform<ZoneSet>(set.rename, "PUT", `${ZONE_SETS}/${set.id}`, input),
    onSuccess: refresh,
    onDone: onClose,
  });
  const problem = (field: keyof ZoneSetInput) => problemOf(save.error, field);
  const beside = (["name", "source", "notice"] as const).some(problem);
  return (
    <Dialog title={t.common.editing(set.name)} onClose={onClose}>
      <form
        className="stack"
        onSubmit={(event) => {
          event.preventDefault();
          save.mutate();
        }}
      >
        <TextInput
          label={t.common.name}
          value={input.name}
          error={problem("name")}
          onChange={(name) => setInput({ ...input, name })}
        />
        <TextInput
          label={texts.source}
          optional
          help={texts.sourceHelp}
          value={input.source ?? ""}
          error={problem("source")}
          onChange={(source) => setInput({ ...input, source })}
        />
        <TextInput
          label={texts.notice}
          optional
          help={texts.noticeHelp}
          value={input.notice ?? ""}
          error={problem("notice")}
          onChange={(notice) => setInput({ ...input, notice })}
        />
        {!beside && <ErrorNote error={save.error} />}
        <div className="row end">
          <Button onClick={onClose}>{t.common.cancel}</Button>
          <SavingButton busy={save.isPending}>{t.common.save}</SavingButton>
        </div>
      </form>
    </Dialog>
  );
}

function Deleting({ set, onClose }: { set: ZoneSet; onClose: () => void }) {
  const texts = t.territories.zones;
  const { path, perform } = useTenant();
  const navigate = useNavigate();
  const refresh = useRefreshZones();
  const remove = useAction({
    mutationFn: () => perform<void>(set.delete, "DELETE", `${ZONE_SETS}/${set.id}`),
    onDone: () => {
      void navigate(path(TERRITORY_PATH), { replace: true });
      void refresh();
    },
  });
  return (
    <Dialog title={t.common.deleting(set.name)} onClose={onClose}>
      <p>{texts.deleteHelp}</p>
      <ErrorNote error={remove.error} />
      <div className="row end">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button danger primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {ownName(set.delete.names)}
        </Button>
      </div>
    </Dialog>
  );
}

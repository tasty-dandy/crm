import { useMutation } from "@tanstack/react-query";
import { useState } from "react";
import { useNavigate, useParams } from "react-router";
import type { ZoneFile } from "../../api/types/ZoneFile.ts";
import type { ZoneFileInput } from "../../api/types/ZoneFileInput.ts";
import type { ZoneOverlap } from "../../api/types/ZoneOverlap.ts";
import type { ZoneProblem } from "../../api/types/ZoneProblem.ts";
import type { ZonePropertyKind } from "../../api/types/ZonePropertyKind.ts";
import type { ZoneSet } from "../../api/types/ZoneSet.ts";
import { useAction } from "../../api/useAction.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { problemOf, textOf } from "../../i18n/messages.ts";
import { ownName } from "../../i18n/names.ts";
import { number, type Reason } from "../../i18n/words.ts";
import type { Box } from "../../map/places.ts";
import {
  BackLink,
  Button,
  Checkbox,
  Dialog,
  ErrorNote,
  LoadFailure,
  Loading,
  TextInput,
  usePageTitle,
} from "../../ui/controls.tsx";
import { equal } from "../../ui/typing.ts";
import { TERRITORY_PATH, zoneSetPath } from "./address.ts";
import { inputOf, type Use, usedAs } from "./choices.ts";
import { useKeepZoneFile, useRefreshZones, useZoneFile, ZONE_FILES } from "./queries.ts";
import "./territories.css";
import { Progress, TwoMaps } from "./TwoMaps.tsx";
import { Together } from "./ZoneMap.tsx";

/** In the order in which they are told. */
const PROBLEMS: ZoneProblem[] = [
  "overlapping",
  "too_small",
  "same_identifier",
  "no_identifier",
  "no_contour",
];
const USES: Use[] = ["identifier", "title", "property", "none"];
const KINDS: ZonePropertyKind[] = ["text", "number", "boolean"];

/** What a file of contours gives, before anything is saved. */
export function ZoneFilePage() {
  const { id } = useParams();
  const { path } = useTenant();
  const file = useZoneFile(id!);
  usePageTitle(file.data?.name ?? t.territories.zones.title);
  return (
    <div className="stack">
      <BackLink to={path(TERRITORY_PATH)}>{t.territories.title}</BackLink>
      {file.data ? (
        <Draft key={file.data.id} file={file.data} />
      ) : file.error ? (
        <LoadFailure error={file.error} retry={() => void file.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function Draft({ file }: { file: ZoneFile }) {
  const texts = t.territories.zones;
  const { path, perform } = useTenant();
  const navigate = useNavigate();
  const keep = useKeepZoneFile();
  const refresh = useRefreshZones();
  const [input, setInput] = useState(() => inputOf(file));
  const [together] = useState(() => new Together());
  const [opened, setOpened] = useState(false);
  const [discarding, setDiscarding] = useState(false);
  const address = `${ZONE_FILES}/${file.id}`;
  const put = (body: ZoneFileInput) => perform<ZoneFile>(file.change, "PUT", address, body);
  // One after the other: each choice counts, even while the previous one is being saved.
  const scope = { id: `zone-file ${file.id}` };
  const change = useMutation({ scope, mutationFn: put, onSuccess: keep });
  const save = useAction({
    scope,
    mutationFn: async () => {
      // With what was just typed.
      const now = await put(input);
      keep(now);
      return perform<ZoneSet>(now.save, "POST", `${address}/save`);
    },
    onSuccess: refresh,
    onDone: (set) => void navigate(path(zoneSetPath(set.id)), { replace: true }),
  });
  /** What is chosen is tried at once, what is typed when its field is left. */
  const choose = (changes: Partial<ZoneFileInput>) => {
    const next = { ...input, ...changes };
    // What was chosen for two zones is only said once.
    setInput({ ...next, winners: [] });
    save.reset();
    change.mutate(next);
  };
  const type = (changes: Partial<ZoneFileInput>) => setInput({ ...input, ...changes });
  const leave = () => {
    if (!equal(input, inputOf(file))) change.mutate(input);
  };
  const error = save.error ?? change.error;
  const aside = file.contours - file.ready;
  const off = file.save.off && textOf(file.save.off as Reason);
  const fields = ["name", "source", "notice", ...input.columns.flatMap((_, rank) => [`columns.${rank}.name`])];
  const isBeside = fields.some((field) => problemOf(error, field));
  return (
    <>
      <div className="row apart">
        <div>
          <h1>{file.name}</h1>
          <p className="muted">{texts.contoursIn(file.contours, file.file_name)}</p>
        </div>
        <Button danger writes onClick={() => setDiscarding(true)}>
          {ownName(file.discard.names)}
        </Button>
      </div>
      {file.computing && <Progress progress={file.computing} />}
      {file.around && (
        <TwoMaps
          file={file.id}
          box={file.around}
          version={`${file.computing?.done ?? "done"} ${file.columns.map(({ source, role }) => source + role).join()}`}
          together={together}
          marked={file.aside.map((one) => one.number)}
        />
      )}
      <div className="zone-parts">
        <section className="card stack" aria-labelledby="zone-properties">
          <h2 id="zone-properties">{texts.properties}</h2>
          <Properties
            file={file}
            input={input}
            problem={(rank) => problemOf(error, `columns.${rank}.name`)}
            onChoose={choose}
            onType={type}
            onLeave={leave}
          />
          <p className="muted">{texts.choicesKept}</p>
        </section>
        <section className="card stack" aria-labelledby="zone-before">
          <h2 id="zone-before">{texts.before}</h2>
          <div onBlur={leave} className="stack">
            <TextInput
              label={texts.set}
              value={input.name}
              error={problemOf(error, "name")}
              onChange={(name) => type({ name })}
            />
            <TextInput
              label={texts.source}
              optional
              help={texts.sourceHelp}
              value={input.source ?? ""}
              error={problemOf(error, "source")}
              onChange={(source) => type({ source: source || null })}
            />
            <TextInput
              label={texts.notice}
              optional
              help={texts.noticeHelp}
              value={input.notice ?? ""}
              error={problemOf(error, "notice")}
              onChange={(notice) => type({ notice: notice || null })}
            />
          </div>
          {!file.computing && <Counts file={file} />}
          {file.changes && <Changes changes={file.changes} />}
          {!isBeside && <ErrorNote error={error} />}
          {off && !file.computing && <p className="muted">{off}</p>}
          <div className="row end">
            {!file.computing && (aside > 0 || file.overlapping > 0) && (
              <Button aria-expanded={opened} onClick={() => setOpened(!opened)}>
                {opened ? texts.hideProblems : aside > 0 ? texts.see(aside) : texts.seeOverlaps}
              </Button>
            )}
            <Button
              primary
              writes
              idle={Boolean(off)}
              busy={save.isPending}
              onClick={() => save.mutate()}
            >
              {file.ready > 0 ? texts.save(file.ready) : ownName(file.save.names)}
            </Button>
          </div>
        </section>
      </div>
      {opened && (
        <Problems
          file={file}
          input={input}
          onChoose={choose}
          onShow={(box) => together.show(box)}
        />
      )}
      {discarding && <Discarding file={file} onClose={() => setDiscarding(false)} />}
    </>
  );
}

function Properties({
  file,
  input: { columns },
  problem,
  onChoose,
  onType,
  onLeave,
}: {
  file: ZoneFile;
  input: ZoneFileInput;
  /** About the name of a property, by its rank among those that are kept. */
  problem: (rank: number) => string | null;
  onChoose: (changes: Partial<ZoneFileInput>) => void;
  onType: (changes: Partial<ZoneFileInput>) => void;
  onLeave: () => void;
}) {
  const texts = t.territories.zones;
  return (
    <div className="inner-table zone-properties">
      <table aria-labelledby="zone-properties">
        <thead>
          <tr>
            <th scope="col">{texts.inFile}</th>
            <th scope="col">{texts.inCrm}</th>
          </tr>
        </thead>
        <tbody>
          {file.found.map(({ source, samples }) => {
            const rank = columns.findIndex((one) => one.source === source);
            const column = columns[rank];
            const change = (changes: object) =>
              columns.map((one, at) => (at === rank ? { ...one, ...changes } : one));
            const wrong = column && problem(rank);
            return (
              <tr key={source}>
                <th scope="row">
                  {source}
                  <small className="muted zone-samples">{samples.join(", ")}</small>
                </th>
                <td>
                  <div className="stack tight">
                    <select
                      aria-label={texts.useOf(source)}
                      value={column?.role ?? "none"}
                      onChange={({ target }) =>
                        onChoose({ columns: usedAs(columns, file.found, source, target.value as Use) })
                      }
                    >
                      {USES.map((use) => (
                        <option key={use} value={use}>
                          {texts.uses[use]}
                        </option>
                      ))}
                    </select>
                    {column && (
                      <div className="zone-property">
                        <input
                          aria-label={texts.nameOf(source)}
                          aria-invalid={wrong ? true : undefined}
                          value={column.name}
                          onBlur={onLeave}
                          onChange={({ target }) => onType({ columns: change({ name: target.value }) })}
                        />
                        {column.role === "property" && (
                          <select
                            aria-label={texts.kindOf(source)}
                            value={column.kind}
                            onChange={({ target }) =>
                              onChoose({ columns: change({ kind: target.value }) })
                            }
                          >
                            {KINDS.map((kind) => (
                              <option key={kind} value={kind}>
                                {texts.kinds[kind]}
                              </option>
                            ))}
                          </select>
                        )}
                      </div>
                    )}
                    {wrong && <span className="error">{wrong}</span>}
                  </div>
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

function Counts({ file }: { file: ZoneFile }) {
  const texts = t.territories.zones;
  return (
    <div className="inner-table">
      <table aria-labelledby="zone-before">
        <thead>
          <tr>
            <th scope="col">
              <span className="visually-hidden">{texts.state}</span>
            </th>
            <th scope="col">{texts.zones}</th>
          </tr>
        </thead>
        <tbody>
          <tr>
            <th scope="row">{texts.ready}</th>
            <td>{number(file.ready)}</td>
          </tr>
          {PROBLEMS.filter((problem) => file.problems[problem]).map((problem) => (
            <tr key={problem}>
              <th scope="row">
                <span className="chip grave">{texts.problems[problem]}</span>
              </th>
              <td>{number(file.problems[problem]!)}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

function Changes({ changes }: { changes: NonNullable<ZoneFile["changes"]> }) {
  const texts = t.territories.zones;
  const { added, changed, gone, gone_labels: labels } = changes;
  return (
    <div className="banner info">
      <div>
        <strong>{texts.changes}</strong>
        <ul>
          <li>{texts.added(added)}</li>
          <li>{texts.changed(changed)}</li>
          <li>
            {texts.gone(gone)}
            {gone > 0 && `${t.common.colon}${labels.join(", ")}${gone > labels.length ? "…" : ""}`}
          </li>
        </ul>
      </div>
    </div>
  );
}

function Problems({
  file,
  input,
  onChoose,
  onShow,
}: {
  file: ZoneFile;
  input: ZoneFileInput;
  onChoose: (changes: Partial<ZoneFileInput>) => void;
  onShow: (box: Box) => void;
}) {
  const texts = t.territories.zones;
  const nameOf = (label: string, contour: number) => label || texts.contour(String(contour));
  const alone = file.aside.filter(({ problem }) => problem !== "overlapping");
  return (
    <section className="card stack" aria-labelledby="zone-problems">
      <h2 id="zone-problems">{texts.problemsTitle}</h2>
      {file.overlapping > 0 && (
        <>
          <p>{texts.overlapHelp}</p>
          <Checkbox
            label={texts.smallestWins}
            checked={input.smallest_wins}
            onChange={(wins) => onChoose({ smallest_wins: wins })}
          />
          <ul className="stack tight zone-overlaps">
            {file.overlaps.map((pair) => (
              <Pair
                key={`${pair.first} ${pair.second}`}
                pair={pair}
                nameOf={nameOf}
                onShow={onShow}
                onChoose={(wins, loses) => onChoose({ winners: [[wins, loses]] })}
              />
            ))}
          </ul>
          {file.overlapping > file.overlaps.length && (
            <p className="muted">{texts.firstOnes(file.overlaps.length, file.overlapping)}</p>
          )}
        </>
      )}
      {alone.length > 0 && (
        <ul className="stack tight zone-aside">
          {alone.map((one) => (
            <li key={one.number} className="row">
              <strong>{nameOf(one.label, one.number)}</strong>
              <span className="chip grave">{texts.problems[one.problem]}</span>
              <span className="muted">{texts.why[one.problem]}</span>
              {one.around && (
                <Button onClick={() => onShow(one.around!)}>{texts.onMap}</Button>
              )}
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}

function Pair({
  pair,
  nameOf,
  onShow,
  onChoose,
}: {
  pair: ZoneOverlap;
  nameOf: (label: string, contour: number) => string;
  onShow: (box: Box) => void;
  onChoose: (wins: number, loses: number) => void;
}) {
  const texts = t.territories.zones;
  const { first, second, labels, cells, wins, around } = pair;
  const [one, other] = [nameOf(labels[0], first), nameOf(labels[1], second)];
  return (
    <li className="row">
      <span>{texts.shared(one, other, cells)}</span>
      <select
        aria-label={texts.whoWins(one, other)}
        value={wins ?? ""}
        onChange={({ target }) => {
          const winner = Number(target.value);
          onChoose(winner, winner === first ? second : first);
        }}
      >
        <option value="" disabled>
          {texts.choose}
        </option>
        <option value={first}>{texts.wins(one)}</option>
        <option value={second}>{texts.wins(other)}</option>
      </select>
      {around && <Button onClick={() => onShow(around)}>{texts.onMap}</Button>}
    </li>
  );
}

function Discarding({ file, onClose }: { file: ZoneFile; onClose: () => void }) {
  const texts = t.territories.zones;
  const { path, perform } = useTenant();
  const navigate = useNavigate();
  const refresh = useRefreshZones();
  const discard = useAction({
    mutationFn: () => perform<void>(file.discard, "DELETE", `${ZONE_FILES}/${file.id}`),
    onDone: () => {
      void navigate(path(file.set_id ? zoneSetPath(file.set_id) : TERRITORY_PATH), { replace: true });
      void refresh();
    },
  });
  return (
    <Dialog title={texts.discarding(file.file_name)} onClose={onClose}>
      <p>{file.set_id ? texts.discardKeeps : texts.discardHelp}</p>
      <ErrorNote error={discard.error} />
      <div className="row end">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button danger primary busy={discard.isPending} onClick={() => discard.mutate()}>
          {ownName(file.discard.names)}
        </Button>
      </div>
    </Dialog>
  );
}

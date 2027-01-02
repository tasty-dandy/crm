/** Someone of a team, chosen when it is done: in turn, or whoever has the fewest records. */
import type { PresetFill } from "../../api/types/PresetFill.ts";
import type { Team } from "../../api/types/Team.ts";
import type { TeamTurn } from "../../api/types/TeamTurn.ts";
import { useMembers } from "../../core/queries.ts";
import { t } from "../../i18n/index.ts";
import { number } from "../../i18n/words.ts";
import { Labeled, Select, TextInput } from "../../ui/controls.tsx";
import { calendarDate, moment } from "../../ui/format.ts";
import { GuardChoice } from "../guards/GuardChoice.tsx";
import type { Counted } from "./actions.ts";
import type { Guards } from "./Cases.tsx";
import { useTurns } from "./queries.ts";

type Fill = Extract<PresetFill, { mode: "team" }>;

export function TeamFill({
  fill,
  teams,
  counted,
  guards: { guards, trip },
  readOnly,
  problem,
  onChange,
  onLeave,
}: {
  fill: Fill;
  teams: Team[];
  counted: Counted | null;
  guards: Guards;
  readOnly: boolean;
  /** Of what is there: « .team ». */
  problem: (part: string) => string | null;
  onChange: (fill: Fill) => void;
  /** Goes to the page of a guard. */
  onLeave: (path: string) => void;
}) {
  const texts = t.workflows.team;
  const members = useMembers().data ?? [];
  const isThere = teams.some(({ id }) => id === fill.team);
  const possible = members.filter(({ id, active }) => active || id === fill.otherwise);
  const isCounted = fill.way === "least" || fill.most !== null;
  return (
    <>
      <div className="workflow-team">
        <Select
          label={texts.team}
          value={fill.team}
          error={problem(".team") ?? (isThere ? null : t.reasons.unknown_team)}
          options={[
            ...(isThere ? [] : [{ value: fill.team, label: t.workflows.notThere }]),
            ...teams.map(({ id, name }) => ({ value: id, label: name })),
          ]}
          onChange={(team) => onChange({ ...fill, team })}
        />
        <Select
          label={texts.choose}
          value={fill.way}
          error={problem(".way")}
          options={(["turn", "least"] as const).map((way) => ({ value: way, label: texts.ways[way] }))}
          onChange={(way) => onChange({ ...fill, way: way as Fill["way"] })}
        />
        <TextInput
          label={texts.most}
          help={texts.mostHelp}
          type="number"
          min={1}
          value={fill.most === null ? "" : String(fill.most)}
          error={problem(".most")}
          onChange={(most) => onChange({ ...fill, most: most ? Math.max(0, Math.trunc(Number(most))) : null })}
        />
        <Select
          label={texts.otherwise}
          value={fill.otherwise ?? ""}
          error={problem(".otherwise")}
          options={[
            { value: "", label: texts.nobody },
            ...possible.map(({ id, name }) => ({ value: id, label: name })),
          ]}
          onChange={(otherwise) => onChange({ ...fill, otherwise: otherwise || null })}
        />
        {/* Without anything to count, it would change nothing. */}
        {(isCounted || fill.guard) && counted && (
          <Labeled label={texts.counted} error={problem(".guard")}>
            {(attributes) => (
              <div className="guard-field">
                <GuardChoice
                  control={{ ...attributes, "aria-labelledby": "" }}
                  value={fill.guard ?? undefined}
                  guards={guards}
                  none={texts.all}
                  trip={{ ...trip, object: counted.object }}
                  onChange={(guard) => onChange({ ...fill, guard })}
                  onLeave={onLeave}
                />
              </div>
            )}
          </Labeled>
        )}
      </div>
      {isThere && counted && <Turns fill={fill} counted={counted} muted={readOnly} />}
    </>
  );
}

/** Where everyone of the team is, as things are now. */
function Turns({ fill, counted, muted }: { fill: Fill; counted: Counted; muted: boolean }) {
  const texts = t.workflows.team;
  const turns = useTurns(fill, counted);
  // What cannot be counted yet is told next to its field, once it is saved.
  if (!turns.data) return null;
  if (turns.data.length === 0) return <p className="warning">{texts.empty}</p>;
  const counts = turns.data.some(({ count }) => count !== null);
  return (
    <>
      {!muted && !turns.data.some(({ next }) => next) && <p className="warning">{texts.allBusy}</p>}
      <table className="workflow-turns" aria-label={texts.now}>
        <thead>
          <tr>
            <th>{texts.person}</th>
            {counts && <th>{texts.count}</th>}
            <th>{texts.received}</th>
          </tr>
        </thead>
        <tbody>
          {turns.data.map((one) => (
            <tr key={one.person}>
              <td>
                {one.name} <State turn={one} />
              </td>
              {counts && <td>{one.count === null ? "" : number(one.count)}</td>}
              <td>{one.received_at ? moment(one.received_at) : texts.never}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </>
  );
}

function State({ turn: { next, barred, away_until: away, full } }: { turn: TeamTurn }) {
  const texts = t.workflows.team;
  if (next) return <span className="chip primary">{texts.next}</span>;
  if (barred) return <span className="chip inactive">{texts.barred}</span>;
  if (away) return <span className="chip inactive">{t.members.absence.until(calendarDate(away))}</span>;
  return full ? <span className="chip prospect">{texts.full}</span> : null;
}

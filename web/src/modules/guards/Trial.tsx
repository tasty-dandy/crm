import { useState } from "react";
import type { GuardCondition } from "../../api/types/GuardCondition.ts";
import type { GuardGroup } from "../../api/types/GuardGroup.ts";
import type { GuardOutcome } from "../../api/types/GuardOutcome.ts";
import type { GuardRecord } from "../../api/types/GuardRecord.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, LoadFailure, Loading } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { SearchBox } from "../records/SearchBox.tsx";
import { type Known, phrase, typeOf } from "./definition.ts";
import { useFound, useOutcome } from "./queries.ts";

interface Props {
  known: Known;
  object: string;
  definition: GuardGroup;
}

/** Tells whether a record meets the conditions being changed, and why. */
export function Trial(props: Props) {
  const texts = t.guards;
  const [chosen, setChosen] = useState<GuardRecord | null>(null);
  const one = named(typeOf(props.known, props.object)!.one).toLocaleLowerCase();
  return (
    <section className="card stack tight">
      <h2>{texts.tryOn(one)}</h2>
      {chosen ? (
        <>
          <div className="choice">
            <strong className="grow">{chosen.name}</strong>
            <Button onClick={() => setChosen(null)}>{t.common.change}</Button>
          </div>
          <Result {...props} record={chosen.id} />
        </>
      ) : (
        <Search object={props.object} label={texts.search(one)} onChoose={setChosen} />
      )}
    </section>
  );
}

function Search({
  object,
  label,
  onChoose,
}: {
  object: string;
  label: string;
  onChoose: (record: GuardRecord) => void;
}) {
  const [search, setSearch] = useState("");
  const found = useFound(object, search);
  return (
    <>
      <SearchBox label={label} value={search} onChange={setSearch} />
      {found.error ? (
        <LoadFailure error={found.error} retry={() => void found.refetch()} />
      ) : !found.data ? (
        <Loading />
      ) : found.data.length === 0 ? (
        <p className="muted">{t.guards.noMatch}</p>
      ) : (
        <ul className={`choices ${found.isPlaceholderData ? "stale" : ""}`}>
          {found.data.map((record) => (
            <li key={record.id}>
              <button type="button" className="choice" onClick={() => onChoose(record)}>
                <strong className="grow">{record.name}</strong>
              </button>
            </li>
          ))}
        </ul>
      )}
    </>
  );
}

function Result({ known, object, definition, record }: Props & { record: string }) {
  const { data, error, refetch } = useOutcome({ object, definition }, record);
  if (!data) {
    return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  }
  return (
    <>
      <output>
        <span className={`chip ${data.met ? "customer" : "inactive"}`}>
          {data.met ? t.guards.met : t.guards.notMet}
        </span>
      </output>
      <Reasons known={known} object={object} conditions={definition.conditions} of={data} />
    </>
  );
}

function Reasons({
  known,
  object,
  conditions,
  of,
}: {
  known: Known;
  object: string;
  conditions: GuardCondition[];
  of: GuardOutcome;
}) {
  const texts = t.guards;
  return (
    <ul className="guard-reasons">
      {conditions.map((condition, index) => {
        const outcome = of.conditions[index];
        if (!outcome) return null;
        const { met, found, matching } = outcome;
        const text =
          condition.type === "group"
            ? condition.matching === "all"
              ? texts.all
              : texts.any
            : phrase(known, object, condition);
        return (
          // They only change all together.
          // oxlint-disable-next-line react/no-array-index-key
          <li key={index} className={met ? "met" : "not-met"}>
            {met ? <Icon name="check" /> : <span aria-hidden="true">×</span>}
            <span className="lines">
              <span>
                <span className="visually-hidden">
                  {(met ? texts.met : texts.notMet) + t.common.colon}
                </span>
                {text}
              </span>
              {condition.type === "related" && found !== null && (
                <span className="muted">
                  {condition.conditions.length > 0
                    ? texts.foundMatching(found, matching ?? 0)
                    : texts.found(found)}
                </span>
              )}
              {condition.type === "group" && (
                <Reasons
                  known={known}
                  object={object}
                  conditions={condition.conditions}
                  of={outcome}
                />
              )}
            </span>
          </li>
        );
      })}
    </ul>
  );
}

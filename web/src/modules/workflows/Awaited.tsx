/** On the page of a record: the records of its workflow that a step waits for. */
import { type ReactNode, useContext, useId } from "react";
import { Link } from "react-router";
import type { FollowedRecords } from "../../api/types/FollowedRecords.ts";
import { Modules } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import { LinkButton } from "../../ui/controls.tsx";
import { addPath } from "./address.ts";
import { boundText } from "./words.ts";

export function Awaited({
  expected,
  workflow,
  followed,
  canAdd,
}: {
  expected: FollowedRecords;
  /** `id` of the workflow of the record. */
  workflow: string;
  followed: { object: string; id: string };
  /** The record can be changed. */
  canAdd: boolean;
}) {
  const texts = t.workflows.records;
  const title = useId();
  const { path } = useTenant();
  const modules = useContext(Modules);
  const lookOf = (object: string) =>
    modules.map(({ objects }) => objects?.[object]).find(Boolean)?.path;
  const [there, back] = [lookOf(expected.object), lookOf(followed.object)?.(followed.id)];
  const { all, hidden, records, total } = expected;
  const guard = expected.expected && named(expected.expected.guard);
  const others = all - hidden - records.length;
  return (
    <section className="workflow-records stack tight" aria-labelledby={title}>
      <h3 id={title}>{texts.ofWorkflow(named(expected.names))}</h3>
      {records.length > 0 && (
        <ul>
          {records.map(({ id, name, met }) => (
            <li key={id}>
              {there ? <Link to={path(there(id))}>{name}</Link> : <strong>{name}</strong>}
              {guard !== null && (
                <State met={met} wanted={expected.expected!.quantity !== "none"} guard={guard} />
              )}
            </li>
          ))}
        </ul>
      )}
      {others > 0 && <p className="muted">{texts.others(others)}</p>}
      {hidden > 0 && <p className="muted">{texts.hidden(hidden)}</p>}
      {/* Always there: a screen reader only tells what changes inside. */}
      <output className={expected.is_met ? "workflow-ready" : "workflow-missing"}>
        <Progress expected={expected} />
        {total && (
          <span>
            {total.sum === null
              ? texts.sumHidden(named(total.field), ...boundText(total))
              : texts.sum(named(total.field), number(total.sum), ...boundText(total))}
          </span>
        )}
      </output>
      {canAdd && expected.can_add && there && back && (
        <div>
          <LinkButton writes to={path(addPath(there("nouveau"), { workflow, back }))}>
            {texts.add(named(expected.one))}
          </LinkButton>
        </div>
      )}
    </section>
  );
}

/** `wanted`: it has to meet the guard, instead of not. */
function State({ met, wanted, guard }: { met: boolean; wanted: boolean; guard: string }): ReactNode {
  const texts = t.workflows.records;
  if (met) return <span className={wanted ? "is-met" : "is-missing"}>{wanted ? texts.met(guard) : guard}</span>;
  return wanted && <span className="is-missing">{texts.notYet}</span>;
}

/** « 2 sur 3 ». */
function Progress({ expected: { expected, all, met } }: { expected: FollowedRecords }) {
  const texts = t.workflows.records;
  if (!expected) return all === 0 && <span>{texts.noRecord}</span>;
  const guard = named(expected.guard);
  if (all === 0 && expected.quantity === "all") return <span>{texts.noneYet(guard)}</span>;
  return (
    <span>
      {texts.progress(met, all, guard)}{" "}
      {expected.quantity === "at_least"
        ? texts.expected.at_least(expected.least ?? 1)
        : texts.expected[expected.quantity]}
    </span>
  );
}

/** « Prochains départs »: which records have the event leave, when, and why. */
import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { useContext, useId, useState } from "react";
import { Link } from "react-router";
import type { DateRule } from "../../api/types/DateRule.ts";
import type { Departure } from "../../api/types/Departure.ts";
import type { Departures } from "../../api/types/Departures.ts";
import type { GuardDetail } from "../../api/types/GuardDetail.ts";
import { Modules } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { cityOf } from "../../core/timezones.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, LoadFailure, Loading } from "../../ui/controls.tsx";
import { leavesAt, shortDay, whyText } from "./dateRules.ts";

/** Those that the server gives at once. */
const PAGE = 25;
/** While the records that already exist are being looked at. */
const SOON = 2000;

export function DeparturesOf({ rule, guards }: { rule: DateRule; guards: GuardDetail[] }) {
  const { tenant, api } = useTenant();
  const [offset, setOffset] = useState(0);
  const title = useId();
  const { data, error, refetch } = useQuery({
    // They change with the rule.
    queryKey: [tenant.id, "schemas", "dates", "departures", rule.id, offset],
    queryFn: () =>
      api<Departures>("GET", `/agenda/rules/${rule.id}/departures?offset=${offset}`),
    placeholderData: keepPreviousData,
    refetchOnMount: "always",
    refetchInterval: ({ state }) => (state.data?.filling && !tenant.records_locked ? SOON : false),
  });
  const texts = t.dates;
  const labels = guards.find(({ key }) => key === rule.guard)?.labels;
  return (
    <section className="card stack" aria-labelledby={title}>
      <h2 id={title}>{texts.departures}</h2>
      {!data ? (
        error ? (
          <LoadFailure error={error} retry={() => void refetch()} />
        ) : (
          <Loading />
        )
      ) : !data.visible ? (
        <p className="muted">{texts.hidden}</p>
      ) : (
        <>
          <output className="muted">{data.filling && texts.filling}</output>
          {data.items.length === 0 && !data.filling && (
            <p className="muted">{texts.noDeparture}</p>
          )}
          {data.items.length > 0 && (
            <Table
              label={title}
              rule={rule}
              guard={labels ? named(labels) : texts.guard}
              items={data.items}
            />
          )}
          {(offset > 0 || data.more) && (
            <div className="row">
              <Button idle={offset === 0} onClick={() => setOffset(offset - PAGE)}>
                {texts.previous}
              </Button>
              <Button idle={!data.more} onClick={() => setOffset(offset + PAGE)}>
                {texts.next}
              </Button>
            </div>
          )}
        </>
      )}
    </section>
  );
}

function Table({
  label,
  rule,
  guard,
  items,
}: {
  label: string;
  rule: DateRule;
  guard: string;
  items: Departure[];
}) {
  const { tenant, path } = useTenant();
  const modules = useContext(Modules);
  const look = modules.map(({ objects }) => objects?.[rule.object]).find(Boolean);
  const texts = t.dates;
  const date = named(rule.labels);
  return (
    <div className="table-card">
      <table aria-labelledby={label}>
        <thead>
          <tr>
            <th scope="col">{texts.record}</th>
            <th scope="col">{date}</th>
            <th scope="col">{texts.leaves}</th>
            <th scope="col">{texts.why}</th>
          </tr>
        </thead>
        <tbody>
          {items.map((item) => {
            const to = look?.path?.(item.id);
            return (
              <tr key={item.id}>
                <th scope="row">
                  {to ? (
                    <Link className="link" to={path(to)}>
                      {item.name}
                    </Link>
                  ) : (
                    item.name
                  )}
                </th>
                <td data-label={date}>{shortDay(item.day)}</td>
                <td data-label={texts.leaves}>
                  {item.state === "planned" ? (
                    <>
                      <strong>{leavesAt(item)}</strong>
                      {item.timezone !== tenant.timezone && (
                        <span className="muted"> {texts.inZone(cityOf(item.timezone))}</span>
                      )}
                    </>
                  ) : (
                    <span className="muted">{texts.leavesNot}</span>
                  )}
                </td>
                <td data-label={texts.why}>{whyText(item, rule, guard)}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

/** What visitors sent to a form, and what became of it. */
import { useContext } from "react";
import { Link } from "react-router";
import type { PublicFormDeposit } from "../../api/types/PublicFormDeposit.ts";
import { BLOCKAGES } from "../../core/blockages.ts";
import { lookOf } from "../../core/events.ts";
import { IncomingProblem } from "../../core/IncomingProblem.tsx";
import { Modules } from "../../core/module.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { Button, LoadFailure, Loading } from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { useDeposits } from "./queries.ts";

export function Deposits({ id }: { id: string }) {
  const texts = t.publicForms;
  const deposits = useDeposits(id);
  const all = deposits.data?.pages.flatMap(({ items }) => items);
  return (
    <section className="card stack" aria-label={texts.came}>
      <h2>{texts.came}</h2>
      <p className="muted">{texts.cameHelp}</p>
      {!all ? (
        deposits.error ? (
          <LoadFailure error={deposits.error} retry={() => void deposits.refetch()} />
        ) : (
          <Loading />
        )
      ) : all.length === 0 ? (
        <p>{texts.nothingCame}</p>
      ) : (
        <div className="scroll">
          <table className="inner-table" aria-label={texts.came}>
            <thead>
              <tr>
                <th scope="col">{texts.when}</th>
                <th scope="col">{texts.from}</th>
                <th scope="col">{texts.result}</th>
              </tr>
            </thead>
            <tbody>
              {all.map((one) => (
                <tr key={one.id}>
                  <td>
                    <time dateTime={one.received_at}>{moment(one.received_at)}</time>
                  </td>
                  <td>{one.from ?? <span className="muted">{texts.erased}</span>}</td>
                  <td>
                    <Result deposit={one} />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      {deposits.hasNextPage && (
        <div className="row">
          <Button busy={deposits.isFetchingNextPage} onClick={() => void deposits.fetchNextPage()}>
            {texts.older}
          </Button>
        </div>
      )}
    </section>
  );
}

function Result({ deposit: { id, state, record, filled, alike, error } }: { deposit: PublicFormDeposit }) {
  const texts = t.publicForms;
  const { path } = useTenant();
  const modules = useContext(Modules);
  const to = record && lookOf(record.object, modules).path?.(record.id);
  return (
    <div className="lines">
      <span>
        {texts.became[state]}
        {state === "found" && `, ${filled > 0 ? texts.filled(filled) : texts.nothingFilled}`}
        {record && t.common.colon}
        {record && (to ? <Link to={path(to)}>{record.name}</Link> : record.name)}
      </span>
      {alike > 0 && <span>{texts.alike(alike)}</span>}
      {state === "waiting" && (
        <>
          {error && (
            <ul>
              <IncomingProblem error={error} />
            </ul>
          )}
          <Link to={path(`${BLOCKAGES}/${id}`)}>{texts.correct}</Link>
        </>
      )}
    </div>
  );
}

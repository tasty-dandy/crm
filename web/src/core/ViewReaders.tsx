import { type ReactNode, useCallback, useState } from "react";
import type { ReadView } from "../api/types/ReadView.ts";
import type { ViewLoss } from "../api/types/ViewLoss.ts";
import { t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import { enumeration } from "../i18n/words.ts";
import { Button, Dialog } from "../ui/controls.tsx";
import { daysAgo } from "../ui/format.ts";
import { AskAboutViews } from "./tenant.ts";

interface Asked {
  views: ReadView[];
  answer: (goesOn: boolean) => void;
}

/**
 * Whatever the page, a change that takes something from a view that connections read is only
 * saved once someone who knows it goes on. The server tells it: no page has to.
 */
export function WithViewsWarning({ children }: { children: ReactNode }) {
  const [waiting, setWaiting] = useState<Asked[]>([]);
  const ask = useCallback(
    (views: ReadView[]) =>
      new Promise<boolean>((resolve) => {
        const one: Asked = {
          views,
          answer: (goesOn) => {
            setWaiting((all) => all.filter((other) => other !== one));
            resolve(goesOn);
          },
        };
        setWaiting((all) => [...all, one]);
      }),
    [],
  );
  const [first] = waiting;
  return (
    <AskAboutViews value={ask}>
      {children}
      {first && <Warning key={first.views[0]?.name} {...first} />}
    </AskAboutViews>
  );
}

const columnsOf = (losses: ViewLoss[]) =>
  losses.flatMap((loss) => (loss.kind === "column" ? [named(loss.labels)] : []));

function Warning({ views, answer }: Asked) {
  const texts = t.readers;
  const [only] = views.length === 1 ? columnsOf(views[0]!.losses) : [];
  const isOne = only !== undefined && views[0]!.losses.length === 1;
  return (
    <Dialog
      title={isOne ? texts.removeColumn(only) : texts.title}
      onClose={() => answer(false)}
    >
      {views.map((view) => (
        <ViewReaders key={view.name} view={view} />
      ))}
      <div className="row">
        <Button primary onClick={() => answer(true)}>
          {texts.saveAnyway}
        </Button>
        <Button onClick={() => answer(false)}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

function ViewReaders({ view: { labels, losses, count, connections } }: { view: ReadView }) {
  const texts = t.readers;
  const columns = columnsOf(losses);
  const name = named(labels);
  return (
    <section className="stack tight">
      <p>
        {texts.read(count, name)}{" "}
        {columns.length > 0 ? texts.without(count, columns) : texts.gone(count)}
      </p>
      {connections ? (
        <table aria-label={name}>
          <thead>
            <tr>
              <th scope="col">{texts.connection}</th>
              <th scope="col">{t.connections.owner}</th>
              <th scope="col">{texts.lastRead}</th>
            </tr>
          </thead>
          <tbody>
            {connections.map((one) => (
              <tr key={one.id}>
                <th scope="row">
                  <span className="lines">
                    <strong>{one.name}</strong>
                    <small className="muted">{t.access.kinds[one.kind]}</small>
                  </span>
                </th>
                <td data-label={t.connections.owner}>{one.owner}</td>
                <td data-label={texts.lastRead}>{daysAgo(one.days)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : (
        <p className="muted">{texts.onlyCount}</p>
      )}
    </section>
  );
}

function lossText(loss: ViewLoss): string {
  const texts = t.readers.losses;
  switch (loss.kind) {
    case "column":
    case "object":
    case "module":
      return texts[loss.kind](named(loss.labels));
    default:
      return texts[loss.kind];
  }
}

/** The same for the connections of the production, before a version is put there. */
export function BrokenViews({ views }: { views: ReadView[] }) {
  const texts = t.readers;
  if (views.length === 0) return null;
  return (
    <section className="card stack">
      <p className="banner warm">
        <span>
          <strong>{texts.broken}</strong> {texts.brokenHelp}
        </span>
      </p>
      <div className="scroll">
        <table aria-label={texts.broken}>
          <thead>
            <tr>
              <th scope="col">{texts.view}</th>
              <th scope="col">{texts.whatChanges}</th>
              <th scope="col">{texts.readBy}</th>
            </tr>
          </thead>
          <tbody>
            {views.map(({ name, labels, losses, count, connections }) => (
              <tr key={name}>
                <th scope="row">
                  <strong>{named(labels)}</strong>
                </th>
                <td data-label={texts.whatChanges}>
                  <span className="lines">
                    {losses.map((loss) => (
                      <span key={lossText(loss)}>{lossText(loss)}</span>
                    ))}
                  </span>
                </td>
                <td data-label={texts.readBy}>
                  {texts.by(
                    count,
                    connections && enumeration(connections.map((one) => one.name)),
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

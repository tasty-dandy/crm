import { type ReactNode, useCallback, useState } from "react";
import { Link } from "react-router";
import type { Similar } from "../../api/types/Similar.ts";
import type { SimilarRecord } from "../../api/types/SimilarRecord.ts";
import type { SimilarValue } from "../../api/types/SimilarValue.ts";
import { AskAboutSimilar, useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named, ownName } from "../../i18n/names.ts";
import { number } from "../../i18n/words.ts";
import { Button, Dialog } from "../../ui/controls.tsx";
import { useTarget } from "../schemas/FieldText.tsx";

interface Asked {
  similar: Similar;
  answer: (another: boolean) => void;
}

/**
 * Whatever the page, a record that looks like others is only saved once the person says that it
 * is another one. The server tells it: no page has to.
 */
export function WithSimilarWarning({ children }: { children: ReactNode }) {
  const [waiting, setWaiting] = useState<Asked[]>([]);
  const ask = useCallback(
    (similar: Similar) =>
      new Promise<boolean>((resolve) => {
        const one: Asked = {
          similar,
          answer: (another) => {
            setWaiting((all) => all.filter((other) => other !== one));
            resolve(another);
          },
        };
        setWaiting((all) => [...all, one]);
      }),
    [],
  );
  const [first] = waiting;
  return (
    <AskAboutSimilar value={ask}>
      {children}
      {first && <Warning key={first.similar.records[0]?.id} {...first} />}
    </AskAboutSimilar>
  );
}

function Warning({ similar: { object, new: isNew, columns, records }, answer }: Asked) {
  const texts = t.duplicates.alike;
  const title = texts.title(records.length > 1);
  return (
    <Dialog title={title} onClose={() => answer(false)}>
      <p className="muted">{texts.help}</p>
      <div className="scroll">
        <table aria-label={title}>
          <thead>
            <tr>
              <th scope="col">{ownName(object)}</th>
              {columns.map((labels) => (
                <th key={named(labels)} scope="col">
                  {named(labels)}
                </th>
              ))}
              <th scope="col">{texts.open}</th>
            </tr>
          </thead>
          <tbody>
            {records.map((record) => (
              <Near key={record.id} record={record} columns={columns.map(named)} />
            ))}
          </tbody>
        </table>
      </div>
      <div className="row">
        <Button primary onClick={() => answer(false)}>
          {texts.back}
        </Button>
        <Button onClick={() => answer(true)}>{isNew ? t.duplicates.anyway : texts.save}</Button>
      </div>
    </Dialog>
  );
}

const textOf = (value: SimilarValue | null | undefined) =>
  typeof value === "number"
    ? number(value)
    : typeof value === "string"
      ? value
      : value
        ? named(value)
        : "";

function Near({ record, columns }: { record: SimilarRecord; columns: string[] }) {
  const { path } = useTenant();
  const { target, id, name, archived, values } = record;
  const to = useTarget(target).path;
  const texts = t.duplicates.alike;
  return (
    <tr>
      <th scope="row">
        <strong>{name}</strong> {archived && <span className="chip inactive">{texts.archived}</span>}
      </th>
      {columns.map((column, index) => (
        <td key={column} data-label={column}>
          {textOf(values[index])}
        </td>
      ))}
      <td data-label={texts.open}>
        {to !== null && (
          <Link
            className="link"
            target="_blank"
            to={path(`${to}/${id}`)}
            aria-label={texts.openBeside(name)}
          >
            {texts.open}
          </Link>
        )}
      </td>
    </tr>
  );
}

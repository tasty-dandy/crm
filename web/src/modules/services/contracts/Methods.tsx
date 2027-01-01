import { Fragment, useDeferredValue, useId, useMemo, useState } from "react";
import type { ExternalContractView } from "../../../api/types/ExternalContractView.ts";
import { Uses } from "../../../core/Uses.tsx";
import { t } from "../../../i18n/index.ts";
import { TextInput } from "../../../ui/controls.tsx";
import { Exchange } from "./Exchange.tsx";
import { matching } from "./methods.ts";

/** Shown at once: a contract can have hundreds of them. */
const SHOWN = 200;

/** All that a contract has. One opens on what it asks for and answers. */
export function Methods({ contract }: { contract: ExternalContractView }) {
  const texts = t.contracts;
  const [search, setSearch] = useState("");
  const wanted = useDeferredValue(search);
  const [opened, setOpened] = useState<string | null>(null);
  const id = useId();
  const { methods } = contract;
  const found = useMemo(() => matching(methods, wanted), [methods, wanted]);
  return (
    <section className="card stack" aria-labelledby={`${id}-title`}>
      <div>
        <h2 id={`${id}-title`}>{texts.methods}</h2>
        <p className="muted">{texts.methodsHelp}</p>
      </div>
      <TextInput label={texts.search} type="search" value={search} onChange={setSearch} />
      <output className="muted">
        {wanted.trim() ? texts.found(found.length, methods.length) : texts.count(methods.length)}
      </output>
      {found.length > 0 && (
        <table className="contract-methods">
          <thead>
            <tr>
              <th scope="col">{texts.method}</th>
              <th scope="col">{texts.does}</th>
              <th scope="col">{texts.usedBy}</th>
            </tr>
          </thead>
          <tbody>
            {found.slice(0, SHOWN).map(({ key, verb, path, summary, deprecated, used_by }, index) => {
              const open = opened === key;
              const detail = `${id}-${index}`;
              return (
                <Fragment key={key}>
                  <tr>
                    <th scope="row">
                      <button
                        type="button"
                        className="contract-method"
                        aria-expanded={open}
                        aria-controls={open ? detail : undefined}
                        onClick={() => setOpened(open ? null : key)}
                      >
                        <strong>{verb}</strong> <code>{path}</code>
                      </button>
                    </th>
                    <td>
                      {summary ?? <span className="muted">{texts.unsaid}</span>}
                      {deprecated && <span className="muted"> {texts.deprecated}</span>}
                    </td>
                    <td>
                      {used_by.length > 0 ? (
                        <Uses uses={used_by} />
                      ) : (
                        <span className="muted">{texts.byNone}</span>
                      )}
                    </td>
                  </tr>
                  {open && (
                    <tr id={detail}>
                      <td colSpan={3}>
                        <Exchange contract={contract.id} method={key} version={contract.version} />
                      </td>
                    </tr>
                  )}
                </Fragment>
              );
            })}
          </tbody>
        </table>
      )}
      {found.length > SHOWN && <p className="muted">{texts.more(SHOWN)}</p>}
    </section>
  );
}

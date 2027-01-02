/** « Nouveau service »: its type, a contract, one of its methods, and the object that it works on. */
import { useDeferredValue, useId, useState } from "react";
import { useLocation } from "react-router";
import type { ExternalContract } from "../../api/types/ExternalContract.ts";
import type { OwnModule } from "../../api/types/OwnModule.ts";
import { useOrigin } from "../../core/origin.ts";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { Button, LinkButton, LoadFailure, Loading, LOCK_NOTE, Select, TextInput, usePageTitle } from "../../ui/controls.tsx";
import { Layout } from "../schemas/objects/Layout.tsx";
import { useModuleLock } from "../schemas/objects/ModuleGrid.tsx";
import { ModuleSide } from "../schemas/objects/ModuleSide.tsx";
import { pathToModule } from "../schemas/objects/place.ts";
import type { Building } from "../widgets/arrange/queries.ts";
import { newContractPath } from "./address.ts";
import { matching } from "./contracts/methods.ts";
import { useExternalContract } from "./contracts/queries.ts";
import { contractChoices, NONE, objectChoices } from "./choices.ts";
import type { ServiceSettings } from "./draft.ts";
import { fullName } from "./queries.ts";
import { RustSteps } from "./rust/RustSteps.tsx";

/** Shown at once: a contract can have hundreds of them. */
const SHOWN = 100;

export type Chosen = Pick<ServiceSettings, "contract" | "method" | "object">;

export function NewSteps({
  data,
  module,
  contracts,
  first,
  onChosen,
}: {
  data: Building;
  module: OwnModule;
  /** Those of every module. */
  contracts: ExternalContract[];
  /** Full name of the one that someone just added for it. */
  first: string | null;
  onChosen: (chosen: Chosen) => void;
}) {
  const texts = t.services;
  const { path } = useTenant();
  const { pathname } = useLocation();
  const origin = useOrigin();
  const lock = useModuleLock();
  const id = useId();
  const choices = contractChoices(data, module, contracts);
  const [contract, setContract] = useState(
    () => choices.find(({ value }) => value === first)?.value ?? (choices.length === 1 ? choices[0]!.value : NONE),
  );
  const [method, setMethod] = useState<string | null>(null);
  const [object, setObject] = useState(NONE);
  const [asked, setAsked] = useState(false);
  const [type, setType] = useState("open_api");
  usePageTitle(texts.create);
  const chosen = contracts.find((one) => fullName(one) === contract);
  const adding = <LinkButton to={path(newContractPath(module.key, true))}>{t.contracts.create}</LinkButton>;
  const kinds = (
    <section className="card stack tight">
      <h2 id={`${id}-type`}>{texts.steps.type}</h2>
      <div className="arrange-cards" role="radiogroup" aria-labelledby={`${id}-type`}>
        {[
          { key: "open_api", name: "OpenAPI", under: texts.openApi },
          { key: "rust", name: t.rust.type, under: t.rust.typeHelp },
        ].map(({ key, name, under }) => (
          <label key={key}>
            <input type="radio" name={`${id}-type`} checked={key === type} onChange={() => setType(key)} />
            <span>
              <strong>{name}</strong>
              {under && <small>{under}</small>}
            </span>
          </label>
        ))}
      </div>
      <p className="muted">{texts.onlyType}</p>
    </section>
  );
  return (
    <Layout
      side={<ModuleSide structure={data.structure} modules={data.modules} module={module.key} />}
      path={pathname}
    >
      <div className="building stack">
        {lock ? (
          <>
            <p id={LOCK_NOTE} className="banner warm">
              <span>{lock.why}</span>
            </p>
            <div className="row">{lock.action}</div>
          </>
        ) : (
          kinds
        )}
        {lock ? null : type === "rust" ? (
          <RustSteps module={module} />
        ) : (
          <form
            noValidate
            className="stack"
            aria-label={texts.create}
            onSubmit={(event) => {
              event.preventDefault();
              setAsked(true);
              if (contract && method) onChosen({ contract, method, object: object || null });
            }}
          >
            <section className="card stack tight">
              <h2>{texts.steps.contract}</h2>
              {choices.length > 0 ? (
                <>
                  <Select
                    label={texts.contract}
                    value={contract}
                    onChange={(value) => {
                      setContract(value);
                      setMethod(null);
                    }}
                    options={[{ value: NONE, label: texts.chooseContract }, ...choices]}
                    error={asked && !contract ? t.reasons.required : null}
                  />
                  <p className="muted">
                    {texts.otherContract} {adding}
                  </p>
                </>
              ) : (
                <>
                  <p>{texts.noContract}</p>
                  <div className="row">{adding}</div>
                </>
              )}
            </section>
            {chosen && (
              <MethodStep
                key={chosen.id}
                contract={chosen.id}
                method={method}
                onChoose={setMethod}
                error={asked && !method ? texts.chooseMethod : null}
              />
            )}
            {chosen && (
              <section className="card stack tight">
                <h2>{texts.steps.object}</h2>
                <Select
                  label={texts.object}
                  optional
                  value={object}
                  onChange={setObject}
                  options={[{ value: NONE, label: texts.noObject }, ...objectChoices(data, module)]}
                  help={texts.objectHelp}
                />
              </section>
            )}
            <div className="row">
              {choices.length > 0 && (
                <Button type="submit" primary>
                  {texts.continue}
                </Button>
              )}
              <LinkButton to={path(origin ?? pathToModule(module.key))}>{t.common.cancel}</LinkButton>
            </div>
          </form>
        )}
        {!lock && type !== "rust" && choices.length === 0 && <p className="muted">{texts.contractsOf(named(module.labels))}</p>}
      </div>
    </Layout>
  );
}

function MethodStep({
  contract,
  method,
  onChoose,
  error,
}: {
  contract: string;
  method: string | null;
  onChoose: (method: string) => void;
  error: string | null;
}) {
  const texts = t.services;
  const id = useId();
  const [search, setSearch] = useState("");
  const wanted = useDeferredValue(search);
  const { data, error: failed, refetch } = useExternalContract(contract);
  const methods = data?.methods ?? [];
  const found = matching(methods, wanted);
  // What is chosen stays in sight.
  const shown = found.slice(0, SHOWN);
  const kept = method !== null && !shown.some(({ key }) => key === method);
  const all = [...methods.filter(({ key }) => kept && key === method), ...shown];
  return (
    <section className="card stack tight">
      <h2 id={`${id}-method`}>{texts.steps.method}</h2>
      {!data ? (
        failed ? <LoadFailure error={failed} retry={() => void refetch()} /> : <Loading />
      ) : (
        <>
          <TextInput label={t.contracts.search} type="search" value={search} onChange={setSearch} />
          <output className="muted">
            {wanted.trim() ? t.contracts.found(found.length, methods.length) : t.contracts.count(methods.length)}
          </output>
          <div
            className="arrange-cards known"
            role="radiogroup"
            aria-labelledby={`${id}-method`}
            aria-describedby={error ? `${id}-error` : undefined}
          >
            {all.map(({ key, verb, path, summary, deprecated }) => (
              <label key={key}>
                <input type="radio" name={`${id}-method`} checked={key === method} onChange={() => onChoose(key)} />
                <span>
                  <strong>
                    {verb} <code>{path}</code>
                  </strong>
                  <small>{summary ?? t.contracts.unsaid}</small>
                  {deprecated && <small>{t.contracts.deprecated}</small>}
                </span>
              </label>
            ))}
          </div>
          {found.length > SHOWN && <p className="muted">{t.contracts.more(SHOWN)}</p>}
          {error && (
            <p role="alert" id={`${id}-error`} className="error">
              {error}
            </p>
          )}
        </>
      )}
    </section>
  );
}

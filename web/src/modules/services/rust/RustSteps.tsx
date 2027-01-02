/** A new service in Rust: its registry, its package and its version. The file tells the rest. */
import { useId, useState } from "react";
import { ApiError } from "../../../api/error.ts";
import type { OwnModule } from "../../../api/types/OwnModule.ts";
import type { RustServiceInput } from "../../../api/types/RustServiceInput.ts";
import type { RustServiceView } from "../../../api/types/RustServiceView.ts";
import { useOrigin } from "../../../core/origin.ts";
import { useTenant } from "../../../core/tenant.ts";
import { t } from "../../../i18n/index.ts";
import { messageOf } from "../../../i18n/messages.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { Button, ErrorNote, LinkButton, LoadFailure, Loading, Select, TextInput, useUnsavedChanges } from "../../../ui/controls.tsx";
import { pathToModule } from "../../schemas/objects/place.ts";
import type { Arrival } from "../../schemas/objects/scope.ts";
import { rustPath } from "../address.ts";
import { NONE } from "../choices.ts";
import { useServiceChange } from "../queries.ts";
import { Content } from "./Content.tsx";
import { type Package, RUST, useContent, useRustServices, useVersions } from "./queries.ts";

export function RustSteps({ module }: { module: OwnModule }) {
  const texts = t.rust;
  const { path } = useTenant();
  const origin = useOrigin();
  const id = useId();
  const { data, error, refetch } = useRustServices();
  const [registry, setRegistry] = useState<string | null>(null);
  const [name, setName] = useState("");
  /** What the registry was asked. */
  const [searched, setSearched] = useState<Package | null>(null);
  const [wanted, setWanted] = useState<string | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const unsaved = useUnsavedChanges(name.trim() !== "", null);
  const versions = useVersions(searched);
  const version = wanted ?? versions.data?.[0] ?? "";
  const content = useContent(searched, version);
  const offers = content.data ?? [];
  const offer = offers.length === 1 ? offers[0] : offers.find(({ service }) => service === chosen);
  const add = useServiceChange<RustServiceInput, RustServiceView>(
    ({ perform }, input) => perform<RustServiceView>(data!.add, "POST", RUST, input),
    {
      onSaved: () => unsaved.release(),
      onDone: (saved) => {
        const arrival: Arrival = { notice: texts.created };
        unsaved.leave(path(rustPath(saved.id)), { replace: true, state: arrival });
      },
    },
  );
  if (!data) return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
  const cancel = <LinkButton to={path(origin ?? pathToModule(module.key))}>{t.common.cancel}</LinkButton>;
  if (data.registries.length === 0) {
    return (
      <section className="card stack tight">
        <h2>{texts.steps.from}</h2>
        <p>{texts.noRegistry}</p>
        <div className="row">{cancel}</div>
      </section>
    );
  }
  const at = registry ?? (data.registries.length === 1 ? data.registries[0]!.address : NONE);
  const forget = () => {
    setSearched(null);
    setWanted(null);
    setChosen(null);
    if (add.error) add.reset();
  };
  const failure = versions.error ?? null;
  const about = failure instanceof ApiError ? failure.field : null;
  return (
    <>
      <form
        noValidate
        className="card stack tight"
        aria-labelledby={`${id}-from`}
        onSubmit={(event) => {
          event.preventDefault();
          if (!at || !name.trim()) return;
          const asked = { registry: at, package: name.trim() };
          const same = searched?.registry === asked.registry && searched.package === asked.package;
          if (same) void versions.refetch();
          else setSearched(asked);
        }}
      >
        <h2 id={`${id}-from`}>{texts.steps.from}</h2>
        <Select
          label={texts.registry}
          value={at}
          onChange={(value) => {
            setRegistry(value);
            forget();
          }}
          options={[
            ...(at ? [] : [{ value: NONE, label: texts.chooseRegistry }]),
            ...data.registries.map(({ name: label, address }) => ({ value: address, label: `${label} (${address})` })),
          ]}
          error={about === "registry" ? messageOf(failure) : null}
        />
        <TextInput
          label={texts.package}
          value={name}
          onChange={(value) => {
            setName(value);
            forget();
          }}
          help={texts.packageHelp}
          autoComplete="off"
          spellCheck={false}
          error={about === "package" ? messageOf(failure) : null}
        />
        <div>
          <Button type="submit" data-continues idle={!at || !name.trim()} busy={versions.isFetching}>
            {texts.seeVersions}
          </Button>
        </div>
        {failure && about !== "registry" && about !== "package" && <ErrorNote error={failure} />}
        {versions.data && (
          <Select
            label={texts.version}
            value={version}
            onChange={(value) => {
              setWanted(value);
              setChosen(null);
              if (add.error) add.reset();
            }}
            options={versions.data.map((one) => ({ value: one, label: one }))}
          />
        )}
      </form>
      {versions.data && content.isFetching && <Loading />}
      {!content.isFetching && <ErrorNote error={content.error} />}
      {offers.length > 1 && (
        <section className="card stack tight">
          <h2 id={`${id}-which`}>{texts.steps.which}</h2>
          <div className="arrange-cards" role="radiogroup" aria-labelledby={`${id}-which`}>
            {offers.map(({ service, labels, description }) => (
              <label key={service}>
                <input
                  type="radio"
                  name={`${id}-which`}
                  checked={service === chosen}
                  onChange={() => setChosen(service)}
                />
                <span>
                  <strong>{named(labels)}</strong>
                  {named(description) && <small>{named(description)}</small>}
                </span>
              </label>
            ))}
          </div>
        </section>
      )}
      {offer && (
        <>
          <h2>{named(offer.labels)}</h2>
          <Content content={offer} />
        </>
      )}
      <ErrorNote error={add.error} />
      <div className="row">
        {offer && (
          <Button
            primary
            writes
            busy={add.isPending}
            onClick={() => add.mutate({ module: module.key, ...searched!, version, service: offer.service })}
          >
            {ownName(data.add.names)}
          </Button>
        )}
        {cancel}
      </div>
      {unsaved.dialog}
    </>
  );
}

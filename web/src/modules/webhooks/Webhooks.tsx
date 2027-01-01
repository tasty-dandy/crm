import { useState } from "react";
import type { WebhookContractRow } from "../../api/types/WebhookContractRow.ts";
import type { Webhooks as All } from "../../api/types/Webhooks.ts";
import type { WebhookServiceRow } from "../../api/types/WebhookServiceRow.ts";
import { useAction } from "../../api/useAction.ts";
import { SettingsLockNote, useSettingsLock } from "../../core/SettingsLock.tsx";
import { useTenant } from "../../core/tenant.ts";
import { t } from "../../i18n/index.ts";
import {
  Button,
  Dialog,
  ErrorNote,
  LinkButton,
  LoadFailure,
  Loading,
  Opener,
  usePageTitle,
} from "../../ui/controls.tsx";
import { list } from "../../ui/format.ts";
import { Icon } from "../../ui/Icon.tsx";
import { Deposit } from "./Deposit.tsx";
import { Maximum } from "./Retention.tsx";
import { PAGE, servicePage, useRefreshWebhooks, useWebhooks } from "./queries.ts";

/** What sends data to the company. */
export function Webhooks() {
  usePageTitle(t.webhooks.title);
  const { tenant } = useTenant();
  // The frame of the settings says whom they are for.
  return tenant.is_admin ? <Loaded /> : null;
}

function Loaded() {
  const { data, error, refetch } = useWebhooks();
  if (data) return <Lists {...data} />;
  return error ? <LoadFailure error={error} retry={() => void refetch()} /> : <Loading />;
}

function Lists({ services, contracts, retention }: All) {
  const texts = t.webhooks;
  const { path } = useTenant();
  const locked = useSettingsLock();
  const add = (
    <LinkButton primary writes locked={locked} to={path(`${PAGE}/nouveau`)}>
      <Icon name="plus" /> {texts.add}
    </LinkButton>
  );
  return (
    <>
      <SettingsLockNote />
      <Maximum limit={retention} />
      {services.length ? (
        <>
          <p className="muted">{texts.intro}</p>
          <ul className="stack tight">
            {services.map((service) => (
              <ServiceLine key={service.id} service={service} />
            ))}
          </ul>
          <div className="row">{add}</div>
        </>
      ) : (
        <section className="card centered">
          <h2>{texts.none}</h2>
          <p className="muted">{texts.intro}</p>
          {add}
        </section>
      )}
      <section className="stack tight">
        <h2>{texts.space}</h2>
        <p className="muted">{texts.spaceHelp}</p>
        {contracts.length > 0 && (
          <ul className="stack tight">
            {contracts.map((contract) => (
              <ContractLine key={contract.id} contract={contract} />
            ))}
          </ul>
        )}
        <Deposit />
      </section>
    </>
  );
}

function ServiceLine({ service: { id, name, url, file, exposed } }: { service: WebhookServiceRow }) {
  const { path } = useTenant();
  return (
    <li className="card row apart opens">
      <span className="identity">
        <span className="lines grow">
          <strong>
            <Opener to={path(servicePage(id))}>{name}</Opener>
          </strong>
          <span className="muted">
            {t.webhooks.exposes(exposed)} · {url ?? file}
          </span>
        </span>
      </span>
      <Icon name="right" />
    </li>
  );
}

function ContractLine({ contract }: { contract: WebhookContractRow }) {
  const texts = t.webhooks;
  const locked = useSettingsLock();
  const [deleting, setDeleting] = useState(false);
  const { name, services } = contract;
  return (
    <li className="card row apart">
      <span className="identity">
        <span className="lines grow">
          <strong>{name}</strong>
          <span className="muted">{services.length ? texts.usedBy(list(services)) : texts.unused}</span>
        </span>
      </span>
      <Button
        writes
        locked={locked}
        aria-label={t.common.deleting(name).replace(/\s*\?$/, "…")}
        onClick={() => setDeleting(true)}
      >
        {t.common.delete}
      </Button>
      {deleting && <ContractDeletion contract={contract} onClose={() => setDeleting(false)} />}
    </li>
  );
}

function ContractDeletion({
  contract,
  onClose,
}: {
  contract: WebhookContractRow;
  onClose: () => void;
}) {
  const { api } = useTenant();
  const refresh = useRefreshWebhooks();
  const remove = useAction({
    mutationFn: () => api<void>("DELETE", `/webhooks/contracts/${contract.id}`),
    onSuccess: refresh,
    onDone: onClose,
  });
  return (
    <Dialog title={t.common.deleting(contract.name)} onClose={onClose}>
      <p>{t.common.noWayBack}</p>
      <ErrorNote error={remove.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary busy={remove.isPending} onClick={() => remove.mutate()}>
          {t.webhooks.deleteContract}
        </Button>
      </div>
    </Dialog>
  );
}

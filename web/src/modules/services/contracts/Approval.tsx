/**
 * A contract that an agent added, or that it made lead elsewhere: nothing calls its sites before a
 * person said so, in each environment.
 */
import { useState } from "react";
import type { ContractApproval } from "../../../api/types/ContractApproval.ts";
import type { ExternalContractView } from "../../../api/types/ExternalContractView.ts";
import { t } from "../../../i18n/index.ts";
import { named, ownName } from "../../../i18n/names.ts";
import { enumeration } from "../../../i18n/words.ts";
import { Button, Dialog, ErrorNote } from "../../../ui/controls.tsx";
import { moment } from "../../../ui/format.ts";
import { contractAddress, useContractChange } from "./queries.ts";

type Props = { contract: ExternalContractView; approval: ContractApproval };

const approvalAddress = (id: string) => `${contractAddress(id)}/approval`;

/** What to read before, above its methods. Nothing once it is approved. */
export function ToApprove({ contract, approval }: Props) {
  const texts = t.contracts.approval;
  const [asking, setAsking] = useState(false);
  const { waiting, moved, approve } = approval;
  if (waiting.length === 0) return null;
  const sites = enumeration(waiting);
  return (
    <div className="banner warm">
      <span>
        {moved ? (
          texts.moved(contract.contract_version, sites)
        ) : (
          <>
            <strong>{texts.agent}</strong> {texts.none(sites)}
          </>
        )}
        {!approve && ` ${texts.who}`}
      </span>
      {approve && <Button onClick={() => setAsking(true)}>{texts.open}</Button>}
      {asking && approve && (
        <Approving contract={contract} approval={approval} action={approve} onClose={() => setAsking(false)} />
      )}
    </div>
  );
}

/** « Claude, pour Claire Morvan »: what did it, and who it works for. */
function byWhom({ by, program }: ContractApproval) {
  return by?.name ? t.contracts.approval.forSomeone(by.program, by.name) : program;
}

function Approving({
  contract,
  approval,
  action,
  onClose,
}: Props & { action: NonNullable<ContractApproval["approve"]>; onClose: () => void }) {
  const texts = t.contracts.approval;
  const { waiting, by, services } = approval;
  const save = useContractChange<void>(
    ({ perform }) => perform(action, "POST", approvalAddress(contract.id), { sites: waiting }),
    { onDone: onClose },
  );
  return (
    <Dialog title={texts.ask(enumeration(waiting))} onClose={onClose}>
      <p>{texts.means}</p>
      <dl className="details">
        <div>
          <dt>{by && !by.made ? texts.changedBy : texts.added}</dt>
          <dd>
            {byWhom(approval)}
            {by && <div className="muted">{moment(by.at)}</div>}
          </dd>
        </div>
        <div>
          <dt>{texts.waiting}</dt>
          <dd>{services.length > 0 ? enumeration(services.map(nameOf)) : texts.noService}</dd>
        </div>
        {services.map(({ service, object, sends }) => (
          <div key={service.id}>
            <dt>{services.length > 1 ? `${texts.would} (${named(service.labels)})` : texts.would}</dt>
            <dd>{sentBy(object, sends)}</dd>
          </div>
        ))}
      </dl>
      <p className="muted">{texts.production}</p>
      <ErrorNote error={save.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button primary busy={save.isPending} onClick={() => save.mutate()}>
          {ownName(action.names)}
        </Button>
      </div>
    </Dialog>
  );
}

const nameOf = ({ service }: ContractApproval["services"][number]) => named(service.labels);

/** « Compte : Nom, E-mail ». */
function sentBy(
  object: ContractApproval["services"][number]["object"],
  sends: ContractApproval["services"][number]["sends"],
) {
  const what = sends?.what.map((one) => named(one)) ?? [];
  const told = what.length > 0 ? enumeration(what) : t.services.sendsNothing;
  return object && what.length > 0 ? `${named(object)}${t.common.colon}${told}` : told;
}

/** In the grid: who let it call there, and going back on it. */
export function Approved({ contract, approval }: Props) {
  const texts = t.contracts.approval;
  const [asking, setAsking] = useState(false);
  const { waiting, approved, withdraw, services } = approval;
  return (
    <span className="lines">
      <span>
        <span className={`chip ${waiting.length > 0 ? "to-change" : "customer"}`}>
          {waiting.length > 0 ? texts.waits : texts.done}
        </span>
      </span>
      {approved.map(({ site, name, at }) => (
        <span key={site}>
          {(approved.length > 1 || waiting.length > 0) && `${site}${t.common.colon}`}
          {name === null ? moment(at) : texts.approvedBy(name)}
          {name !== null && (
            <>
              <br />
              <span className="muted">{moment(at)}</span>
            </>
          )}
        </span>
      ))}
      {withdraw && (
        <>
          <span>
            <Button onClick={() => setAsking(true)}>{texts.withdraw}</Button>
          </span>
          {asking && (
            <Withdrawing
              contract={contract}
              action={withdraw}
              sites={approved.map(({ site }) => site)}
              services={services.map(nameOf)}
              onClose={() => setAsking(false)}
            />
          )}
        </>
      )}
    </span>
  );
}

function Withdrawing({
  contract,
  action,
  sites,
  services,
  onClose,
}: {
  contract: ExternalContractView;
  action: NonNullable<ContractApproval["withdraw"]>;
  sites: string[];
  services: string[];
  onClose: () => void;
}) {
  const texts = t.contracts.approval;
  const save = useContractChange<void>(
    ({ perform }) => perform(action, "DELETE", approvalAddress(contract.id)),
    { onDone: onClose },
  );
  return (
    <Dialog title={texts.askWithdraw(enumeration(sites))} onClose={onClose}>
      <p>{texts.withdrawHelp}</p>
      {services.length > 0 && (
        <p>
          {texts.stops}
          {t.common.colon}
          {enumeration(services)}
        </p>
      )}
      <ErrorNote error={save.error} />
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
        <Button danger busy={save.isPending} onClick={() => save.mutate()}>
          {ownName(action.names)}
        </Button>
      </div>
    </Dialog>
  );
}

/** « Claire Morvan, via Claude ». */
export function addedBy({ by, program }: ContractApproval) {
  return by?.name ? t.records.through(by.name, by.program) : program;
}

import { useState } from "react";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { AccountInput } from "../../api/types/AccountInput.ts";
import type { Status } from "../../api/types/Status.ts";
import { useSections } from "../../core/module.ts";
import { Confetti } from "../../ui/art.tsx";
import { Button, usePageTitle } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { Avatar, colorOf, LetterTile } from "../../ui/tiles.tsx";
import { History } from "../records/History.tsx";
import { propertiesOf } from "../records/kind.ts";
import { useSave } from "../records/queries.ts";
import {
  Fact,
  RecordActions,
  RecordNotices,
  RecordPage,
  RecordProperties,
  type RecordProps,
  useRecordState,
} from "../records/RecordPage.tsx";
import { Addresses } from "./Addresses.tsx";
import { describe, ownWords } from "./changes.ts";
import { GroupLink } from "./GroupLink.tsx";
import { useIndustryNames } from "./industries.ts";
import { useTypeNames } from "../schemas/typeLists.ts";
import { ACCOUNTS, ADDRESS_TYPES } from "./kind.ts";
import { inputOf, useMemberNames } from "./queries.ts";
import { t } from "../../i18n/index.ts";

export function AccountPage() {
  return (
    <RecordPage<AccountDetail> kind={ACCOUNTS}>
      {(props) => <Account key={props.record.id} {...props} />}
    </RecordPage>
  );
}

function Account({ record: account, at, schemas }: RecordProps<AccountDetail>) {
  usePageTitle(account.name);
  const member = useMemberNames();
  const industry = useIndustryNames().full;
  const addressType = useTypeNames(ADDRESS_TYPES);
  const sections = useSections(ACCOUNTS.name);
  // What was just done here, and can be undone at once.
  const [statusBefore, setStatusBefore] = useState<Status | null>(null);
  const save = useSave<AccountInput>(ACCOUNTS, account.id);
  const archiving = useRecordState(ACCOUNTS, account, at);
  const state = {
    ...archiving,
    archive: (archived: boolean) => {
      save.reset();
      setStatusBefore(null);
      archiving.archive(archived);
    },
  };
  const { frozen, locked } = state;
  const { labels } = ACCOUNTS;
  const words = { schemas, fields: propertiesOf(ACCOUNTS, schemas), own: ownWords({ member, industry }) };

  function changeStatus(status: Status, undo = false) {
    state.archiving.reset();
    save.mutate(
      { version: account.version, input: inputOf(account, { status }) },
      { onSuccess: () => setStatusBefore(undo ? null : account.status) },
    );
  }

  const owner = account.assigned_user_id && member(account.assigned_user_id);
  const city = (account.addresses.find(({ kind }) => kind === "billing") ?? account.addresses[0])
    ?.city;
  const website = account.website && /^https?:\/\//i.test(account.website) && (
    <a href={account.website} target="_blank" rel="noreferrer">
      {account.website}
    </a>
  );

  return (
    <>
      <RecordNotices
        kind={ACCOUNTS}
        record={account}
        at={at}
        schemas={schemas}
        state={state}
        error={save.error}
      />

      <section className="card stack">
        <div className="row apart">
          <div className="page-title">
            <LetterTile
              name={account.name}
              color={colorOf(account.industry_id ?? account.name)}
              size="large"
            />
            <h1>{account.name}</h1>
          </div>
          <RecordActions kind={ACCOUNTS} id={account.id} state={state} />
        </div>
        <dl className="facts">
          <Fact
            icon="building"
            color="blue"
            label={labels.industry_id}
            value={account.industry_id && industry(account.industry_id)}
          />
          <Fact icon="pin" color="pink" label={t.accounts.city} value={city} />
          {account.website && (
            <Fact icon="globe" color="teal" label={labels.website} value={website || account.website} />
          )}
          {account.registration_number && (
            <Fact
              icon="box"
              color="purple"
              label={labels.registration_number}
              value={account.registration_number}
            />
          )}
          {account.vat_number && (
            <Fact
              icon="box"
              color="purple"
              label={labels.vat_number}
              value={account.vat_number}
            />
          )}
          {account.parent_id && (
            <Fact
              icon="building"
              color="orange"
              label={labels.parent_id}
              value={<GroupLink id={account.parent_id} />}
            />
          )}
        </dl>
        <div className="row">
          {account.status === "inactive" ? (
            <span className="grow">
              <span className="chip inactive">{t.accounts.statuses.inactive}</span>
            </span>
          ) : (
            <Path status={account.status} />
          )}
          {!frozen && account.status !== "customer" && (
            <Button
              writes
              primary
              locked={locked}
              busy={save.isPending}
              onClick={() => changeStatus("customer")}
            >
              <Icon name="check" />
              {account.status === "inactive" ? t.accounts.makeCustomerAgain : t.accounts.makeCustomer}
            </Button>
          )}
        </div>
        {!frozen && statusBefore && account.status === "customer" && (
          <>
            {statusBefore === "prospect" && <Confetti />}
            <output className="banner good">
              <span>
                {statusBefore === "prospect" ? (
                  <>
                    <strong>{t.accounts.bravo}</strong> {t.accounts.nowCustomer(account.name)}
                  </>
                ) : (
                  t.accounts.customerAgain(account.name)
                )}
              </span>
              <Button writes busy={save.isPending} onClick={() => changeStatus(statusBefore, true)}>
                {t.common.cancel}
              </Button>
            </output>
          </>
        )}
      </section>

      <div className="columns">
        <div className="wide stack">
          {/* Those of other blocks are only known as they are now. */}
          {at === null &&
            sections.map((Section, index) => (
              <Section key={index} id={account.id} name={account.name} frozen={frozen} />
            ))}
          <RecordProperties kind={ACCOUNTS} record={account} schemas={schemas} />
          <Addresses account={account} frozen={frozen} locked={locked} />
          <section className="card stack">
            <h2>{labels.assigned_user_id}</h2>
            {owner ? (
              <span className="owner">
                <Avatar name={owner} size="medium" />
                <strong>{owner}</strong>
              </span>
            ) : (
              <p className="muted">{t.accounts.noOwner}</p>
            )}
          </section>
        </div>
        <div className="narrow">
          <History
            kind={ACCOUNTS}
            id={account.id}
            at={at}
            describe={(event) => describe(event, words, { member, addressType, industry })}
          />
        </div>
      </div>
    </>
  );
}

/** From prospect to customer. */
function Path({ status }: { status: Exclude<Status, "inactive"> }) {
  const customer = status === "customer";
  return (
    <ol className="path" aria-label={t.accounts.progress}>
      <li className={customer ? "done" : undefined} aria-current={customer ? undefined : "step"}>
        {customer && <Icon name="check" />}
        {t.accounts.statuses.prospect}
      </li>
      <li aria-current={customer ? "step" : undefined}>{t.accounts.statuses.customer}</li>
    </ol>
  );
}

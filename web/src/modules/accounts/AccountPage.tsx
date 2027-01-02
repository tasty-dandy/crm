import { Fragment, type ReactNode, useState } from "react";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { AccountInput } from "../../api/types/AccountInput.ts";
import type { ScreenAction } from "../../api/types/ScreenAction.ts";
import type { Status } from "../../api/types/Status.ts";
import { useCountryName } from "../../core/countries.ts";
import { useSupplied } from "../../core/module.ts";
import { Confetti } from "../../ui/art.tsx";
import { Button, usePageTitle } from "../../ui/controls.tsx";
import { Icon } from "../../ui/Icon.tsx";
import { colorOf, LetterTile } from "../../ui/tiles.tsx";
import { ChooseAnother } from "../records/ChooseAnother.tsx";
import { propertiesOf } from "../records/kind.ts";
import { MergedChip } from "../records/merging/Merged.tsx";
import { useSave } from "../records/queries.ts";
import {
  Fact,
  RecordActions,
  RecordMenu,
  RecordNotices,
  RecordPage,
  type PageProps,
  useRecordState,
} from "../records/RecordPage.tsx";
import { RecordImage } from "../schemas/files/Files.tsx";
import { ToChange, ToChoose } from "../schemas/Withdrawn.tsx";
import { CustomizeButton } from "../widgets/CustomizeButton.tsx";
import { Screen } from "../widgets/Screen.tsx";
import { IndustryInput } from "./IndustryInput.tsx";
import { useIndustryNames, useWithdrawnIndustry } from "./industries.ts";
import { ParentLink } from "./ParentLink.tsx";
import { ACCOUNTS, cityOf } from "./kind.ts";
import { inputOf } from "./queries.ts";
import { ownWidgets } from "./supplied.tsx";
import { t } from "../../i18n/index.ts";
import { named } from "../../i18n/names.ts";
import { problemOf } from "../../i18n/messages.ts";

export function AccountPage() {
  return (
    <RecordPage<AccountDetail> kind={ACCOUNTS}>
      {(props) => <Account key={props.record.id} {...props} />}
    </RecordPage>
  );
}

function Account({ record: account, at, schemas, head }: PageProps<AccountDetail>) {
  usePageTitle(account.name);
  const industry = useIndustryNames().full;
  const withdrawn = useWithdrawnIndustry();
  const toChange = account.industry !== null && withdrawn(account.industry);
  /** Another industry is being chosen. */
  const [choosing, setChoosing] = useState(false);
  const country = useCountryName();
  // What was just done here, and can be undone at once.
  const [statusBefore, setStatusBefore] = useState<Status | null>(null);
  const save = useSave<AccountInput>(ACCOUNTS, account.id);
  const archiving = useRecordState(ACCOUNTS, account, at);
  const state = {
    ...archiving,
    turn: () => {
      save.reset();
      setStatusBefore(null);
      archiving.turn();
    },
  };
  const { frozen, locked } = state;
  const makeCustomer = state.actions.of("make_customer");
  const { labels } = ACCOUNTS;
  const supplied = useSupplied({
    object: ACCOUNTS.one,
    id: account.id,
    name: account.name,
    frozen,
    at,
  });

  /** `as`: what does it. Going back is a change like another. */
  function changeStatus(status: Status, as?: ScreenAction) {
    state.archiving.reset();
    save.mutate(
      { version: account.version, input: inputOf(account, { status }), ...(as && { as }) },
      { onSuccess: () => setStatusBefore(as ? account.status : null) },
    );
  }

  const website = account.website && /^https?:\/\//i.test(account.website) && (
    <a href={account.website} target="_blank" rel="noreferrer">
      {account.website}
    </a>
  );

  // The status has its own look, below.
  const facts: Partial<Record<string, (label: string) => ReactNode>> = {
    industry: (label) => (
      <Fact
        icon="building"
        color="blue"
        label={label}
        value={
          account.industry && (
            <>
              {industry(account.industry)}
              {toChange && <ToChange />}
              <ToChoose
                names={toChange ? [industry(account.industry)] : []}
                label={label}
                onChoose={frozen || locked ? undefined : () => setChoosing(true)}
              />
            </>
          )
        }
      />
    ),
    city: (label) => (
      <Fact icon="pin" color="pink" label={label} value={cityOf(account.addresses)} />
    ),
    website: (label) =>
      account.website && (
        <Fact icon="globe" color="teal" label={label} value={website || account.website} />
      ),
    country: (label) =>
      account.country && (
        <Fact icon="pin" color="teal" label={label} value={country(account.country)} />
      ),
    registration_number: (label) =>
      account.registration_number && (
        <Fact
          icon="box"
          color="purple"
          // Each country has its own name for it.
          label={ACCOUNTS.labelIn?.("registration_number", { country: account.country }) ?? label}
          value={account.registration_number}
        />
      ),
    vat_number: (label) =>
      account.vat_number && (
        <Fact icon="box" color="purple" label={label} value={account.vat_number} />
      ),
    parent_id: (label) =>
      account.parent_id && (
        <Fact
          icon="building"
          color="orange"
          label={label}
          value={<ParentLink id={account.parent_id} />}
        />
      ),
  };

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
            <RecordImage fields={propertiesOf(ACCOUNTS, schemas)} values={account.extended} schemas={schemas} size="large">
              <LetterTile
                name={account.name}
                color={colorOf(account.industry ?? account.name)}
                size="large"
              />
            </RecordImage>
            <h1>{account.name}</h1>
            <MergedChip merged={state.merged} />
          </div>
          <div className="row">
            {at === null && <CustomizeButton screen={ACCOUNTS.one} record={account.id} />}
            <RecordActions kind={ACCOUNTS} id={account.id} state={state} />
            {at === null && <RecordMenu kind={ACCOUNTS} id={account.id} name={account.name} state={state} />}
          </div>
        </div>
        <dl className="facts">
          {head.map(({ key, labels }) => (
            <Fragment key={key}>
              {facts[key]?.(named(labels))}
            </Fragment>
          ))}
        </dl>
        <div className="row">
          {account.status === "inactive" ? (
            <span className="grow">
              <span className="chip inactive">{t.accounts.statuses.inactive}</span>
            </span>
          ) : (
            <Path status={account.status} />
          )}
          {!frozen && makeCustomer && (
            <Button
              writes
              primary
              locked={makeCustomer.off !== null}
              busy={save.isPending}
              onClick={() => changeStatus("customer", makeCustomer)}
            >
              <Icon name="check" />
              {named(makeCustomer.names)}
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
              <Button writes busy={save.isPending} onClick={() => changeStatus(statusBefore)}>
                {t.common.cancel}
              </Button>
            </output>
          </>
        )}
        {choosing && (
          <ChooseAnother
            kind={ACCOUNTS}
            record={account}
            schemas={schemas}
            label={labels.industry}
            onClose={() => setChoosing(false)}
          >
            {({ draft, set, error }) => (
              <IndustryInput
                value={draft.industry}
                current={account.industry}
                onChange={(industry) => set("industry", industry)}
                error={problemOf(error, "industry")}
              />
            )}
          </ChooseAnother>
        )}
      </section>

      <Screen
        screen={ACCOUNTS.one}
        record={account.id}
        past={at !== null}
        supplied={{
          ...supplied,
          ...ownWidgets({ record: account, at, schemas, frozen }),
        }}
      />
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

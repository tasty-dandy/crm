import { type ReactNode, useState } from "react";
import { Link, useParams, useSearchParams } from "react-router";
import { ApiError } from "../../api/client.ts";
import type { AccountDetail } from "../../api/types/AccountDetail.ts";
import type { SchemaDetail } from "../../api/types/SchemaDetail.ts";
import type { Status } from "../../api/types/Status.ts";
import { useTenant } from "../../core/tenant.ts";
import { Confetti } from "../../ui/art.tsx";
import {
  BackLink,
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
  usePageTitle,
} from "../../ui/controls.tsx";
import { moment } from "../../ui/format.ts";
import { Icon, type IconName } from "../../ui/Icon.tsx";
import { Avatar, type Color, colorOf, IconTile, LetterTile } from "../../ui/tiles.tsx";
import { ExtendedValues } from "../schemas/ExtendedValue.tsx";
import { useSchemas } from "../schemas/queries.ts";
import { Addresses } from "./Addresses.tsx";
import { GroupLink } from "./GroupLink.tsx";
import { History } from "./History.tsx";
import { OWN_FIELDS, STATUSES } from "./labels.ts";
import {
  ARCHIVE,
  inputOf,
  useAccount,
  useAccountChange,
  useAddressTypeNames,
  useMemberNames,
  useSaveAccount,
  WRITE,
} from "./queries.ts";
import { Refusal } from "./Refusal.tsx";
import { accountSchema } from "./schema.ts";

export function AccountPage() {
  const id = useParams()["id"]!;
  const [params] = useSearchParams();
  const at = params.get("at");
  const { path } = useTenant();
  const account = useAccount(id, at);
  const schemas = useSchemas();
  const error = account.error ?? schemas.error;
  // A wrong address, an unknown company and that of another tenant look alike.
  const unknown = error instanceof ApiError && (error.status === 404 || error.status === 400);
  return (
    <div className="stack">
      <BackLink to={path("comptes")}>Comptes</BackLink>
      {account.data && schemas.data ? (
        <Record key={id} account={account.data} at={at} schemas={schemas.data} />
      ) : unknown ? (
        <div className="card centered">
          <h2>Compte introuvable</h2>
          <p className="muted">Vérifiez l'adresse, ou cherchez le compte dans la liste.</p>
        </div>
      ) : error ? (
        <LoadFailure
          error={error}
          retry={() => {
            void account.refetch();
            void schemas.refetch();
          }}
        />
      ) : (
        <Loading />
      )}
    </div>
  );
}

interface RecordProps {
  account: AccountDetail;
  at: string | null;
  schemas: SchemaDetail[];
}

function Record({ account, at, schemas }: RecordProps) {
  usePageTitle(account.name);
  const { tenant, api, can, path } = useTenant();
  const member = useMemberNames();
  const addressType = useAddressTypeNames();
  // What was just done here, and can be undone at once.
  const [statusBefore, setStatusBefore] = useState<Status | null>(null);
  const [justArchived, setJustArchived] = useState(false);

  const save = useSaveAccount(account.id);
  const setArchived = useAccountChange(
    (archived: boolean) =>
      api("POST", `/accounts/${account.id}/${archived ? "archive" : "restore"}`),
  );
  const fields = accountSchema(schemas)?.fields ?? [];
  const archived = Boolean(account.archived_at);
  const frozen = at !== null || archived;
  const locked = !can(WRITE);

  function changeStatus(status: Status, undo = false) {
    setArchived.reset();
    save.mutate(
      { version: account.version, account: inputOf(account, { status }) },
      { onSuccess: () => setStatusBefore(undo ? null : account.status) },
    );
  }
  function archive(value: boolean) {
    save.reset();
    setStatusBefore(null);
    setArchived.mutate(value, { onSuccess: () => setJustArchived(value) });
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
      {at !== null ? (
        <div className="banner dark">
          <span>
            <strong>Fiche telle qu'elle était</strong> : {moment(at)}
          </span>
          <LinkButton to={path(`comptes/${account.id}`)}>Revenir à aujourd'hui</LinkButton>
        </div>
      ) : archived ? (
        <output className="banner warm">
          <Icon name="box" size={20} />
          <span>
            <strong>Compte archivé.</strong> Il n'apparaît plus dans la liste.
          </span>
          <Button
            locked={!can(ARCHIVE)}
            busy={setArchived.isPending}
            onClick={() => archive(false)}
          >
            {justArchived ? "Annuler" : "Restaurer"}
          </Button>
        </output>
      ) : (
        locked && (
          <LockNote title="Lecture seule.">
            Pour modifier les comptes, demandez l'accès à un administrateur de {tenant.name}.
          </LockNote>
        )
      )}
      {at === null && !can(ARCHIVE) && (archived || !locked) && (
        <LockNote title="Archivage réservé.">
          Pour archiver ou restaurer, demandez l'accès à un administrateur de {tenant.name}.
        </LockNote>
      )}
      <Refusal error={save.error ?? setArchived.error} fields={fields} />

      <section className="card stack">
        <div className="row apart">
          <div className="page-title">
            <LetterTile
              name={account.name}
              color={colorOf(account.industry ?? account.name)}
              size="large"
            />
            <h1>{account.name}</h1>
          </div>
          {!frozen && (
            <div className="row">
              <Button
                locked={!can(ARCHIVE)}
                busy={setArchived.isPending}
                onClick={() => archive(true)}
              >
                Archiver
              </Button>
              <LinkButton to={path(`comptes/${account.id}/modifier`)} locked={locked}>
                Modifier
              </LinkButton>
            </div>
          )}
        </div>
        <dl className="facts">
          <Fact icon="building" color="blue" label="Secteur" value={account.industry} />
          <Fact icon="phone" color="green" label="Téléphone" value={account.phone} />
          <Fact icon="pin" color="pink" label="Ville" value={city} />
          {account.website && (
            <Fact icon="globe" color="teal" label="Site web" value={website || account.website} />
          )}
          {account.registration_number && (
            <Fact
              icon="box"
              color="purple"
              label={OWN_FIELDS.registration_number}
              value={account.registration_number}
            />
          )}
          {account.vat_number && (
            <Fact
              icon="box"
              color="purple"
              label={OWN_FIELDS.vat_number}
              value={account.vat_number}
            />
          )}
          {account.parent_id && (
            <Fact
              icon="building"
              color="orange"
              label={OWN_FIELDS.parent_id}
              value={<GroupLink id={account.parent_id} />}
            />
          )}
        </dl>
        <div className="row">
          {account.status === "inactive" ? (
            <span className="grow">
              <span className="chip inactive">{STATUSES.inactive}</span>
            </span>
          ) : (
            <Path status={account.status} />
          )}
          {!frozen && account.status !== "customer" && (
            <Button
              primary
              locked={locked}
              busy={save.isPending}
              onClick={() => changeStatus("customer")}
            >
              <Icon name="check" />
              {account.status === "inactive" ? "Repasser en client" : "Passer en client"}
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
                    <strong>Bravo !</strong> {account.name} est maintenant votre client.
                  </>
                ) : (
                  <>{account.name} est de nouveau votre client.</>
                )}
              </span>
              <Button busy={save.isPending} onClick={() => changeStatus(statusBefore, true)}>
                Annuler
              </Button>
            </output>
          </>
        )}
      </section>

      <div className="columns">
        <div className="wide stack">
          <section className="card stack">
            <h2>Propriétés de {tenant.name}</h2>
            {fields.some((field) => !field.archived_at) ? (
              <ExtendedValues fields={fields} values={account.extended} schemas={schemas} />
            ) : (
              <p className="muted">
                Aucune pour l'instant. <Link to={path("proprietes")}>Voir les propriétés</Link>
              </p>
            )}
          </section>
          <Addresses account={account} frozen={frozen} locked={locked} />
          <section className="card stack">
            <h2>Responsable</h2>
            {owner ? (
              <span className="owner">
                <Avatar name={owner} size="medium" />
                <strong>{owner}</strong>
              </span>
            ) : (
              <p className="muted">Sans responsable.</p>
            )}
          </section>
        </div>
        <div className="narrow">
          <History id={account.id} at={at} names={{ schemas, fields, member, addressType }} />
        </div>
      </div>
    </>
  );
}

function Fact({
  icon,
  color,
  label,
  value,
}: {
  icon: IconName;
  color: Color;
  label: string;
  value: ReactNode;
}) {
  return (
    <div className="fact">
      <IconTile icon={icon} color={color} />
      <div className="lines">
        <dt>{label}</dt>
        <dd>{value || <span className="plain muted">Non renseigné</span>}</dd>
      </div>
    </div>
  );
}

/** From prospect to customer. */
function Path({ status }: { status: Exclude<Status, "inactive"> }) {
  const customer = status === "customer";
  return (
    <ol className="path" aria-label="Avancement">
      <li className={customer ? "done" : undefined} aria-current={customer ? undefined : "step"}>
        {customer && <Icon name="check" />}
        {STATUSES.prospect}
      </li>
      <li aria-current={customer ? "step" : undefined}>{STATUSES.customer}</li>
    </ol>
  );
}

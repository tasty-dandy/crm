import { useEffect, useState } from "react";
import { Link, useSearchParams } from "react-router";
import type { Account } from "../../api/types/Account.ts";
import { useMembers } from "../../core/queries.ts";
import { useTenant } from "../../core/tenant.ts";
import { Skyline } from "../../ui/art.tsx";
import {
  Button,
  LinkButton,
  LoadFailure,
  Loading,
  LockNote,
  usePageTitle,
} from "../../ui/controls.tsx";
import { moment, plural } from "../../ui/format.ts";
import { Icon } from "../../ui/Icon.tsx";
import { Avatar, colorOf, IconTile, LetterTile } from "../../ui/tiles.tsx";
import { STATUS_OPTIONS, STATUSES } from "./labels.ts";
import { useAccounts, useMemberNames, WRITE } from "./queries.ts";

const PAGE = 25;

/** The search is kept in the address: it can be shared, or found again. */
export function AccountList() {
  const { tenant, can, path } = useTenant();
  const members = useMembers();
  const [params, setParams] = useSearchParams();
  const search = params.get("recherche") ?? "";
  const status = params.get("statut") ?? "";
  const owner = params.get("responsable") ?? "";
  const archived = params.has("archives");
  const page = Math.max(1, Math.trunc(Number(params.get("page"))) || 1);
  usePageTitle(archived ? "Sociétés archivées" : "Sociétés");

  const query = new URLSearchParams({ limit: `${PAGE}`, offset: `${(page - 1) * PAGE}` });
  if (search) query.set("search", search);
  if (status) query.set("status", status);
  if (owner) query.set("assigned_user_id", owner);
  if (archived) query.set("archived", "true");
  const accounts = useAccounts(query.toString());

  const filtered = Boolean(search || status || owner);
  const locked = !can(WRITE);

  function filter(name: string, value: string, replace = false) {
    setParams(
      (current) => {
        if (value) current.set(name, value);
        else current.delete(name);
        current.delete("page");
        return current;
      },
      { replace },
    );
  }
  function address(target: number) {
    const next = new URLSearchParams(params);
    if (target > 1) next.set("page", String(target));
    else next.delete("page");
    return `?${next}`;
  }

  const title = (
    <div className="row apart">
      <div className="page-title">
        <IconTile icon="building" color="blue" size="large" />
        <h1>{archived ? "Sociétés archivées" : "Sociétés"}</h1>
      </div>
      {!archived && (
        <LinkButton primary to={path("societes/nouvelle")} locked={locked}>
          <Icon name="plus" />
          Nouvelle société
        </LinkButton>
      )}
    </div>
  );
  const note = locked && (
    <LockNote title="Lecture seule.">
      Pour modifier les sociétés, demandez l'accès à un administrateur de {tenant.name}.
    </LockNote>
  );
  const otherList = archived ? (
    <Link to={path("societes")}>Revenir aux sociétés</Link>
  ) : (
    <Link to="?archives">Voir les sociétés archivées</Link>
  );

  if (accounts.data?.total === 0 && !filtered && !accounts.isPlaceholderData) {
    return (
      <div className="stack">
        {note}
        {title}
        <div className="card centered">
          <Skyline />
          <h2>{archived ? "Aucune société archivée" : "Votre premier client vous attend"}</h2>
          {!archived && (
            <>
              <p className="muted">Ajoutez une société pour commencer. Quelques informations suffisent.</p>
              <LinkButton primary to={path("societes/nouvelle")} locked={locked}>
                Nouvelle société
              </LinkButton>
            </>
          )}
        </div>
        <p>{otherList}</p>
      </div>
    );
  }

  const pages = Math.ceil((accounts.data?.total ?? 0) / PAGE);
  return (
    <div className="stack">
      {note}
      {title}
      <search className="row filters">
        <SearchBox value={search} onChange={(value) => filter("recherche", value, true)} />
        <select
          aria-label="Statut"
          value={status}
          onChange={(event) => filter("statut", event.target.value)}
        >
          <option value="">Tous les statuts</option>
          {STATUS_OPTIONS.map(({ value, label }) => (
            <option key={value} value={value}>
              {label}
            </option>
          ))}
        </select>
        <select
          aria-label="Responsable"
          value={owner}
          onChange={(event) => filter("responsable", event.target.value)}
        >
          <option value="">Tous les responsables</option>
          {members.data?.map((member) => (
            <option key={member.id} value={member.id}>
              {member.name}
            </option>
          ))}
        </select>
      </search>
      {!accounts.data ? (
        accounts.error ? (
          <LoadFailure error={accounts.error} retry={() => void accounts.refetch()} />
        ) : (
          <Loading />
        )
      ) : accounts.data.total === 0 ? (
        <div className="card centered">
          <h2>Aucune société ne correspond</h2>
          <p className="muted">Essayez un autre nom, ou moins de filtres.</p>
          <Button onClick={() => setParams(archived ? { archives: "" } : {})}>Effacer les filtres</Button>
        </div>
      ) : (
        <Table accounts={accounts.data.items} stale={accounts.isPlaceholderData} />
      )}
      <div className="row apart">
        <output className="muted">
          {accounts.data && plural(accounts.data.total, "société", "sociétés")}
        </output>
        {(pages > 1 || page > 1) && (
          <nav aria-label="Pages" className="row">
            {page > 1 && <Link to={address(Math.min(page - 1, pages))}>Précédent</Link>}
            <span>
              Page {page} sur {pages}
            </span>
            {page < pages && <Link to={address(page + 1)}>Suivant</Link>}
          </nav>
        )}
        {otherList}
      </div>
    </div>
  );
}

/** Asks for the search once the typing pauses. */
function SearchBox({ value, onChange }: { value: string; onChange: (value: string) => void }) {
  const [text, setText] = useState(value);
  // Last search asked by this box: any other one comes from the address.
  const [asked, setAsked] = useState(value);
  const [seen, setSeen] = useState(value);
  if (value !== seen) {
    setSeen(value);
    if (value !== asked) {
      setAsked(value);
      setText(value);
    }
  }
  useEffect(() => {
    const search = text.trim();
    if (search === asked) return;
    const timer = setTimeout(() => {
      setAsked(search);
      onChange(search);
    }, 300);
    return () => clearTimeout(timer);
    // Only what is typed starts the wait again.
    // oxlint-disable-next-line react/exhaustive-deps
  }, [text]);
  return (
    <div className="search">
      <Icon name="search" />
      <input
        type="search"
        aria-label="Rechercher un nom"
        placeholder="Rechercher un nom"
        value={text}
        onChange={(event) => setText(event.target.value)}
      />
    </div>
  );
}

function Table({ accounts, stale }: { accounts: Account[]; stale: boolean }) {
  const { path } = useTenant();
  const memberName = useMemberNames();
  return (
    <div className={`card table-card ${stale ? "stale" : ""}`}>
      <table>
        <thead>
          <tr>
            <th scope="col">Société</th>
            <th scope="col">Statut</th>
            <th scope="col">Responsable</th>
            <th scope="col">Dernière modification</th>
          </tr>
        </thead>
        <tbody>
          {accounts.map((account) => {
            const owner = account.assigned_user_id && memberName(account.assigned_user_id);
            return (
              <tr key={account.id}>
                <th scope="row">
                  <span className="identity">
                    <LetterTile name={account.name} color={colorOf(account.industry ?? account.name)} />
                    <span className="lines">
                      <Link to={path(`societes/${account.id}`)}>{account.name}</Link>
                      {account.industry && <span className="muted">{account.industry}</span>}
                    </span>
                  </span>
                </th>
                <td>
                  <span className={`chip ${account.status}`}>{STATUSES[account.status]}</span>
                </td>
                <td>
                  {owner ? (
                    <span className="owner">
                      <Avatar name={owner} />
                      {owner}
                    </span>
                  ) : (
                    "Sans responsable"
                  )}
                </td>
                <td className="muted">{moment(account.updated_at)}</td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}

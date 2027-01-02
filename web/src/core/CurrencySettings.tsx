import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import type { AcceptedCurrency } from "../api/types/AcceptedCurrency.ts";
import type { TenantCurrencies } from "../api/types/TenantCurrencies.ts";
import { useAction } from "../api/useAction.ts";
import { t } from "../i18n/index.ts";
import { named, ownName } from "../i18n/names.ts";
import { capital } from "../i18n/words.ts";
import { Button, Dialog, ErrorNote, LoadFailure, Loading } from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { useCountries, useCountryName, useCurrencies, useCurrencyName } from "./countries.ts";
import { searchCurrencies } from "./countryList.ts";
import { useTenant } from "./tenant.ts";

const PATH = "/tenant/currencies";

type Told = TenantCurrencies["accept"];
interface Asked {
  action: Told;
  code: string;
}

/** The currencies that the company works in, and its own one. Each change is saved at once. */
export function CurrencySettings() {
  const { tenant, api, perform } = useTenant();
  const queryClient = useQueryClient();
  const key = [tenant.id, "currencies"];
  const found = useQuery({
    queryKey: key,
    queryFn: () => api<TenantCurrencies>("GET", PATH),
    refetchOnMount: "always",
  });
  const nameOf = useCurrencyName();
  const countryOf = useCountryName();
  const [choosing, setChoosing] = useState(false);
  const change = useAction({
    mutationFn: ({ action, code }: Asked) => {
      switch (action.key) {
        case "accept":
          return perform<TenantCurrencies>(action, "POST", PATH, { code });
        case "set_reference":
          return perform<TenantCurrencies>(action, "PUT", `${PATH}/${code}/reference`);
        case "remove":
          return perform<TenantCurrencies>(action, "DELETE", `${PATH}/${code}`);
      }
    },
    onSuccess: (now) => {
      queryClient.setQueryData(key, now);
      setChoosing(false);
    },
    // Someone else may have changed them just before.
    onError: () => void queryClient.invalidateQueries({ queryKey: key }),
  });
  const now = found.data;
  const texts = t.core;
  const done = {
    accept: texts.currencyAccepted,
    set_reference: texts.currencyReferred,
    remove: texts.currencyRemoved,
  };
  const ask = (asked: Asked) => change.mutate(asked);
  const isAsked = ({ action, code }: Asked) =>
    change.isPending && change.variables.code === code && change.variables.action.key === action.key;
  return (
    <section className="card stack form" aria-labelledby="currencies">
      <h2 id="currencies">{texts.acceptedCurrencies}</h2>
      <p className="muted">{texts.acceptedCurrenciesHelp}</p>
      {now ? (
        <>
          <div className="inner-table currencies">
            <table aria-labelledby="currencies">
              <thead>
                <tr>
                  <th scope="col">{texts.currency}</th>
                  <th scope="col">
                    <span className="visually-hidden">{t.common.actions}</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {now.currencies.map((currency) => (
                  <Line
                    key={currency.code}
                    currency={currency}
                    name={capital(nameOf(currency.code))}
                    isAsked={isAsked}
                    ask={ask}
                  />
                ))}
              </tbody>
            </table>
          </div>
          {now.proposed && (
            <div className="banner info">
              <span>
                {texts.proposedCurrency(
                  nameOf(now.proposed.code),
                  countryOf(now.proposed.country),
                )}
              </span>
              <Button
                writes
                locked={now.accept.off !== null}
                busy={isAsked({ action: now.accept, code: now.proposed.code })}
                onClick={() => ask({ action: now.accept, code: now.proposed!.code })}
              >
                {texts.acceptThis(nameOf(now.proposed.code))}
              </Button>
            </div>
          )}
          {!choosing && <ErrorNote error={change.error} />}
          {change.isSuccess && (
            <output className="banner good">
              {done[change.variables.action.key](nameOf(change.variables.code))}
            </output>
          )}
          <div className="row">
            <Button
              writes
              locked={now.accept.off !== null}
              onClick={() => {
                change.reset();
                setChoosing(true);
              }}
            >
              {ownName(now.accept.names)}
            </Button>
          </div>
          {choosing && (
            <Choice
              now={now}
              error={change.error}
              isAsked={isAsked}
              ask={ask}
              onClose={() => setChoosing(false)}
            />
          )}
        </>
      ) : found.error ? (
        <LoadFailure error={found.error} retry={() => void found.refetch()} />
      ) : (
        <Loading />
      )}
    </section>
  );
}

interface Asking {
  isAsked: (asked: Asked) => boolean;
  ask: (asked: Asked) => void;
}

function Line({
  currency: { code, is_reference, actions },
  name,
  isAsked,
  ask,
}: Asking & { currency: AcceptedCurrency; name: string }) {
  return (
    <tr>
      <th scope="row">
        {name} <span className="muted">{code}</span>
      </th>
      <td>
        {is_reference && <span className="chip customer">{t.core.reference}</span>}
        {actions.length > 0 && (
          <div className="row">
            {actions.map((action) => (
              <Button
                key={action.key}
                writes
                locked={action.off !== null}
                busy={isAsked({ action, code })}
                aria-label={`${ownName(action.names)}${t.common.colon}${name}`}
                onClick={() => ask({ action, code })}
              >
                {ownName(action.names)}
              </Button>
            ))}
          </div>
        )}
      </td>
    </tr>
  );
}

/** Among all those of the CRM. */
function Choice({
  now,
  error,
  isAsked,
  ask,
  onClose,
}: Asking & { now: TenantCurrencies; error: unknown; onClose: () => void }) {
  const currencies = useCurrencies();
  const countries = useCountries();
  const [search, setSearch] = useState("");
  const failed = [currencies, countries].find(({ error, data }) => error && !data);
  const texts = t.core;
  const accepted = new Set(now.currencies.map(({ code }) => code));
  const found =
    currencies.data && countries.data && searchCurrencies(currencies.data, countries.data, search);
  return (
    <Dialog title={ownName(now.accept.names)} onClose={onClose}>
      <div className="search">
        <Icon name="search" />
        <input
          type="search"
          autoComplete="off"
          aria-label={texts.searchCurrencies}
          placeholder={texts.searchCurrencies}
          value={search}
          onChange={(event) => setSearch(event.target.value)}
        />
      </div>
      <ErrorNote error={error} />
      {found ? (
        found.length > 0 ? (
          <ul className="currency-choice" aria-label={texts.currencies}>
            {found.map(({ code, names }) => (
              <li key={code} className="row apart">
                <span>
                  {capital(named(names))} <span className="muted">{code}</span>
                </span>
                {accepted.has(code) ? (
                  <span className="muted">{texts.alreadyAccepted}</span>
                ) : (
                  <Button
                    writes
                    aria-label={texts.acceptThis(named(names))}
                    busy={isAsked({ action: now.accept, code })}
                    onClick={() => ask({ action: now.accept, code })}
                  >
                    {texts.acceptOne}
                  </Button>
                )}
              </li>
            ))}
          </ul>
        ) : (
          <output className="muted">{texts.noSuchCurrency}</output>
        )
      ) : failed ? (
        <LoadFailure error={failed.error!} retry={() => void failed.refetch()} />
      ) : (
        <Loading />
      )}
      <div className="row">
        <Button onClick={onClose}>{t.common.cancel}</Button>
      </div>
    </Dialog>
  );
}

import { useMemo, useState } from "react";
import type { Country } from "../api/types/Country.ts";
import type { SpokenLanguage } from "../api/types/SpokenLanguage.ts";
import { t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import { Button, LoadFailure, Loading, usePageTitle } from "../ui/controls.tsx";
import { Icon } from "../ui/Icon.tsx";
import { IconTile } from "../ui/tiles.tsx";
import { useCountries, useLanguages } from "./countries.ts";
import { languageNames, searchCountries, sortedByName } from "./countryList.ts";
import { Holidays } from "./Holidays.tsx";

/** The countries of the reference, with their cultures. Nobody edits them. */
export function Countries() {
  usePageTitle(t.core.countries);
  const countries = useCountries();
  const languages = useLanguages();
  const failed = [countries, languages].find(({ error, data }) => error && !data);
  return (
    <div className="stack">
      <div className="page-title">
        <IconTile icon="pin" color="pink" size="large" />
        <h1>{t.core.countries}</h1>
      </div>
      <p className="muted">{t.core.countriesHelp}</p>
      {countries.data && languages.data ? (
        <List countries={countries.data} languages={languages.data} />
      ) : failed ? (
        <LoadFailure error={failed.error!} retry={() => void failed.refetch()} />
      ) : (
        <Loading />
      )}
    </div>
  );
}

function List({ countries, languages }: { countries: Country[]; languages: SpokenLanguage[] }) {
  const [search, setSearch] = useState("");
  const [opened, setOpened] = useState<Country>();
  const names = useMemo(() => languageNames(languages), [languages]);
  const sorted = useMemo(() => sortedByName(countries), [countries]);
  const found = searchCountries(sorted, names, search);
  return (
    <>
      <div className="search">
        <Icon name="search" />
        <input
          type="search"
          aria-label={t.core.searchCountries}
          placeholder={t.core.searchCountries}
          value={search}
          onChange={(event) => setSearch(event.target.value)}
        />
      </div>
      {found.length > 0 && (
        <div className="card table-card">
          <table>
            <thead>
              <tr>
                <th scope="col">{t.core.countries}</th>
                <th scope="col">ISO2</th>
                <th scope="col">ISO3</th>
                <th scope="col">{t.core.cultures}</th>
                <th scope="col">{t.core.holidays}</th>
              </tr>
            </thead>
            <tbody>
              {found.map((country) => (
                <tr key={country.iso2}>
                  <th scope="row">{named(country.names)}</th>
                  <td>{country.iso2}</td>
                  <td>{country.iso3}</td>
                  <td>
                    <Cultures country={country} languages={names} />
                  </td>
                  <td>
                    {country.has_holidays ? (
                      <Button
                        aria-label={t.core.holidaysOf(named(country.names))}
                        onClick={() => setOpened(country)}
                      >
                        {t.core.showHolidays}
                      </Button>
                    ) : (
                      <span className="muted">{t.core.unknownHolidays}</span>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
      <output className="muted">
        {found.length > 0 ? t.core.countryCount(found.length) : t.core.noCountry}
      </output>
      {opened && <Holidays country={opened} onClose={() => setOpened(undefined)} />}
    </>
  );
}

function Cultures({
  country: { cultures },
  languages,
}: {
  country: Country;
  languages: Map<string, string>;
}) {
  if (cultures.length === 0) return <span className="muted">{t.core.noCulture}</span>;
  return (
    <details>
      <summary>{t.core.cultureCount(cultures.length)}</summary>
      <div className="inner-table">
        <table>
          <thead>
            <tr>
              <th scope="col">{t.core.cultureTag}</th>
              <th scope="col">{t.core.cultureLanguage}</th>
              <th scope="col">LCID</th>
            </tr>
          </thead>
          <tbody>
            {cultures.map(({ tag, language, lcid }) => (
              <tr key={tag}>
                <td>{tag}</td>
                <td>{languages.get(language)}</td>
                <td>{lcid ?? "—"}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </details>
  );
}

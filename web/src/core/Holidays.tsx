import { useState } from "react";
import type { Country } from "../api/types/Country.ts";
import type { Holiday } from "../api/types/Holiday.ts";
import { culture, languageOf, t } from "../i18n/index.ts";
import { named } from "../i18n/names.ts";
import { Button, Dialog, LoadFailure, Loading } from "../ui/controls.tsx";
import { list, weekDate } from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { useHolidays } from "./countries.ts";

// Those that the server accepts.
const FIRST_YEAR = 2020;
const LAST_YEAR = 2050;

/** The public holidays of a country, year by year. */
export function Holidays({ country, onClose }: { country: Country; onClose: () => void }) {
  const [year, setYear] = useState(() => new Date().getFullYear());
  const { data, error, refetch } = useHolidays(country.iso2, year);
  return (
    <Dialog title={t.core.holidaysOf(named(country.names))} onClose={onClose}>
      <div className="row">
        <Button
          aria-label={t.core.previousYear}
          disabled={year <= FIRST_YEAR}
          onClick={() => setYear(year - 1)}
        >
          <Icon name="left" />
        </Button>
        <strong aria-live="polite">{year}</strong>
        <Button
          aria-label={t.core.nextYear}
          disabled={year >= LAST_YEAR}
          onClick={() => setYear(year + 1)}
        >
          <Icon name="right" />
        </Button>
      </div>
      {data ? (
        <>
          {data.unpublished.length > 0 && (
            <p className="banner warm">{t.core.unpublishedHolidays(list(data.unpublished))}</p>
          )}
          <div className="inner-table">
            <table>
              <thead>
                <tr>
                  <th scope="col">{t.core.holidayDate}</th>
                  <th scope="col">{t.core.holiday}</th>
                  <th scope="col">{t.core.dayOff}</th>
                </tr>
              </thead>
              <tbody>
                {data.holidays.map((holiday) => (
                  <tr key={`${holiday.date} ${holiday.name}`}>
                    <td>{weekDate(holiday.date)}</td>
                    <td>
                      {holiday.names[languageOf(culture)] ?? holiday.name}
                      {holiday.regions.length > 0 && (
                        <div className="muted">{t.core.onlyRegions(list(holiday.regions))}</div>
                      )}
                    </td>
                    <td>{dayOff(holiday)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      ) : error ? (
        <LoadFailure error={error} retry={() => void refetch()} />
      ) : (
        <Loading />
      )}
      <div className="row">
        <Button onClick={onClose}>{t.common.close}</Button>
      </div>
    </Dialog>
  );
}

function dayOff({ free, date, observed }: Holiday): string {
  if (!free) return t.common.no;
  return observed === date ? t.common.yes : weekDate(observed);
}

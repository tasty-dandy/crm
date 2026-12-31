import { Fragment, type KeyboardEvent, useEffect, useRef, useState } from "react";
import type { Country } from "../api/types/Country.ts";
import type { Holidays as Year } from "../api/types/Holidays.ts";
import { culture, languageOf, t } from "../i18n/index.ts";
import { capital } from "../i18n/words.ts";
import { named } from "../i18n/names.ts";
import { Button, Dialog, LoadFailure, Loading } from "../ui/controls.tsx";
import {
  firstWeekday,
  list,
  monthName,
  monthOf,
  weekdayAndDate,
  weekdayLetters,
  wholeDate,
} from "../ui/format.ts";
import { Icon } from "../ui/Icon.tsx";
import { useHolidays } from "./countries.ts";
import {
  countDaysOff,
  dayFrom,
  firstDayOff,
  type HolidayMark,
  isMoved,
  isoDate,
  kindOf,
  kindOfDay,
  lastOfMonth,
  type MarkedDays,
  markedDays,
  placesBefore,
} from "./holidayYear.ts";
import "./holidays.css";

// Those that the server accepts.
const FIRST_YEAR = 2020;
const LAST_YEAR = 2050;
const MONTHS = Array.from({ length: 12 }, (_, index) => index + 1);

/** Where the calendar opens: on the first day off of a period, or else on its first day. */
interface Opening {
  from: string;
  to: string;
}

function today(): string {
  const now = new Date();
  return isoDate(now.getFullYear(), now.getMonth() + 1, now.getDate());
}

const startOf = (year: number): Opening => {
  const now = today();
  const current = Number(now.slice(0, 4)) === year;
  return { from: current ? now : isoDate(year, 1, 1), to: isoDate(year, 12, 31) };
};

/** The public holidays of a country, in the calendar of a year. */
export function Holidays({ country, onClose }: { country: Country; onClose: () => void }) {
  const [opening, setOpening] = useState(() => startOf(new Date().getFullYear()));
  const [chosen, setChosen] = useState<string>();
  // The keys go through the days without choosing them.
  const [reached, setReached] = useState<string>();
  const year = Number(opening.from.slice(0, 4));
  const { data, error, refetch } = useHolidays(country.iso2, year);
  const days = data && markedDays(data.holidays);
  const day = chosen ?? ((days && firstDayOff(days, opening.from, opening.to)) || opening.from);
  const current = reached ?? day;
  const month = Number(current.slice(5, 7));

  const open = (next: Opening) => {
    setOpening(next);
    setChosen(undefined);
    setReached(undefined);
  };
  // On a phone, which shows one month at a time.
  const openMonth = (step: number) => {
    const from = isoDate(year, month + step, 1);
    open({ from, to: lastOfMonth(Number(from.slice(0, 4)), Number(from.slice(5, 7))) });
  };
  const choose = (date: string) => {
    setChosen(date);
    setReached(date);
  };

  return (
    <Dialog
      title={t.core.holidaysOf(named(country.names))}
      onClose={onClose}
      actions={
        <>
          <Steps
            className="by-year"
            label={String(year)}
            previous={t.core.previousYear}
            next={t.core.nextYear}
            first={year <= FIRST_YEAR}
            last={year >= LAST_YEAR}
            onStep={(step) => open(startOf(year + step))}
          />
          <Steps
            className="by-month"
            label={capital(monthOf(current))}
            previous={t.core.previousMonth}
            next={t.core.nextMonth}
            first={year <= FIRST_YEAR && month === 1}
            last={year >= LAST_YEAR && month === 12}
            onStep={openMonth}
          />
        </>
      }
    >
      <div className="holidays stack tight">
        {data && days ? (
          <>
            {data.unpublished.length > 0 && (
              <p className="banner warm">{t.core.unpublishedHolidays(list(data.unpublished))}</p>
            )}
            <Legend {...data} days={days} />
            <div className="holidays-year">
              <Calendar
                year={year}
                month={month}
                days={days}
                chosen={day}
                reached={current}
                onReach={setReached}
                onChoose={choose}
              />
              <div className="holiday-day" aria-live="polite">
                <Day date={day} marks={days.get(day)} />
              </div>
            </div>
          </>
        ) : error ? (
          <LoadFailure error={error} retry={() => void refetch()} />
        ) : (
          <Loading />
        )}
      </div>
      <div className="row">
        <Button onClick={onClose}>{t.common.close}</Button>
      </div>
    </Dialog>
  );
}

function Steps({
  className,
  label,
  previous,
  next,
  first,
  last,
  onStep,
}: {
  className: string;
  label: string;
  previous: string;
  next: string;
  first: boolean;
  last: boolean;
  onStep: (step: 1 | -1) => void;
}) {
  return (
    <div className={`row ${className}`}>
      <Button className="square" aria-label={previous} disabled={first} onClick={() => onStep(-1)}>
        <Icon name="left" />
      </Button>
      <strong aria-live="polite">{label}</strong>
      <Button className="square" aria-label={next} disabled={last} onClick={() => onStep(1)}>
        <Icon name="right" />
      </Button>
    </div>
  );
}

/** Counts the days off of the whole country: the others are told apart. */
function Legend({ holidays, days }: Pick<Year, "holidays"> & { days: MarkedDays }) {
  const { mandatory, optional } = countDaysOff(holidays);
  const regional = holidays.filter(({ free, regions }) => free && regions.length > 0).length;
  const shown = new Set([...days.values()].map(kindOfDay));
  return (
    <div className="row holidays-legend">
      <strong>{t.core.daysOff(mandatory + optional)}</strong>
      {shown.has("mandatory") && (
        <span>
          <i className="year-day mandatory" aria-hidden>
            1
          </i>
          {t.core.kindCount(t.core.holidayKinds.mandatory, mandatory)}
        </span>
      )}
      {shown.has("optional") && (
        <span>
          <i className="year-day optional" aria-hidden>
            1
          </i>
          {t.core.kindCount(t.core.holidayKinds.optional, optional)}
        </span>
      )}
      {regional > 0 && <span className="muted">{t.core.regionalHolidays(regional)}</span>}
    </div>
  );
}

function Calendar({
  year,
  month,
  days,
  chosen,
  reached,
  onReach,
  onChoose,
}: {
  year: number;
  /** The one that a phone shows. */
  month: number;
  days: MarkedDays;
  chosen: string;
  /** The only day that the Tab key stops at. */
  reached: string;
  onReach: (date: string) => void;
  onChoose: (date: string) => void;
}) {
  const calendar = useRef<HTMLDivElement>(null);
  const moved = useRef(false);
  useEffect(() => {
    if (!moved.current) return;
    moved.current = false;
    calendar.current?.querySelector<HTMLElement>(`[data-date="${reached}"]`)?.focus();
  }, [reached]);
  const onKeyDown = (event: KeyboardEvent) => {
    const next = dayFrom(reached, event.key);
    if (!next || event.ctrlKey || event.metaKey || event.altKey) return;
    event.preventDefault();
    if (next === reached) return;
    moved.current = true;
    onReach(next);
  };
  const letters = weekdayLetters();
  return (
    <div
      ref={calendar}
      className="holidays-months"
    >
      {MONTHS.map((of) => (
        <fieldset
          key={of}
          aria-label={monthName(of)}
          className={of === month ? "month current" : "month"}
        >
          <h3 aria-hidden>{monthName(of)}</h3>
          <div className="month-days">
            {letters.map((letter, index) => (
              <i key={index} aria-hidden>
                {letter}
              </i>
            ))}
            {Array.from({ length: placesBefore(year, of, firstWeekday()) }, (_, index) => (
              <span key={index} />
            ))}
            {Array.from({ length: Number(lastOfMonth(year, of).slice(8)) }, (_, index) => {
              const date = isoDate(year, of, index + 1);
              const marks = days.get(date);
              return (
                <button
                  key={date}
                  type="button"
                  className={["year-day", marks && kindOfDay(marks)].filter(Boolean).join(" ")}
                  data-date={date}
                  tabIndex={date === reached ? 0 : -1}
                  aria-label={[wholeDate(date), ...(marks ?? []).flatMap(brief)].join(", ")}
                  aria-pressed={date === chosen}
                  onClick={() => onChoose(date)}
                  onKeyDown={onKeyDown}
                >
                  {index + 1}
                </button>
              );
            })}
          </div>
        </fieldset>
      ))}
    </div>
  );
}

const nameOf = ({ holiday }: HolidayMark) => holiday.names[languageOf(culture)] ?? holiday.name;

const brief = (mark: HolidayMark) => [
  nameOf(mark),
  t.core.holidayKinds[mark.kind].toLocaleLowerCase(culture),
];

/** Everything about the chosen day. */
function Day({ date, marks }: { date: string; marks: HolidayMark[] | undefined }) {
  return (
    <>
      <span className="muted">{wholeDate(date)}</span>
      {marks ? (
        marks.map((mark, index) => (
          <Fragment key={index}>
            <h3>{nameOf(mark)}</h3>
            <span className={`day-kind ${mark.kind}`}>{t.core.holidayKinds[mark.kind]}</span>
            <p>{t.core.holidayKindHelp[mark.kind]}</p>
            {mark.regions.length > 0 && (
              <p>{t.core.onlyRegions(list(mark.regions), mark.regions.length)}</p>
            )}
            {mark.instead ? (
              <p>{t.core.insteadOf(weekdayAndDate(mark.holiday.date))}</p>
            ) : (
              <Moves {...mark} />
            )}
          </Fragment>
        ))
      ) : (
        <>
          <h3>{t.core.ordinaryDay}</h3>
          <p>{t.core.noHoliday}</p>
        </>
      )}
    </>
  );
}

/** The day off given instead, and what some regions do otherwise. */
function Moves({ holiday }: HolidayMark) {
  return (
    <>
      {isMoved(holiday, holiday) && <p>{t.core.offInstead(weekdayAndDate(holiday.observed))}</p>}
      {holiday.exceptions.map((rule, index) => {
        const regions = list(rule.regions);
        const count = rule.regions.length;
        const kind = kindOf(rule);
        return (
          <Fragment key={index}>
            {kind !== kindOf(holiday) && (
              <p>{t.core.kindInRegions(t.core.holidayKinds[kind], regions, count)}</p>
            )}
            {rule.free && rule.observed !== holiday.observed && (
              <p>{t.core.offInRegions(weekdayAndDate(rule.observed), regions, count)}</p>
            )}
          </Fragment>
        );
      })}
    </>
  );
}

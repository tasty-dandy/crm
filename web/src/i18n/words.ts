/** What the texts of every language are made with. */
import type { ExportReason } from "../api/types/ExportReason.ts";
import type { AccountsReason } from "../api/types/AccountsReason.ts";
import type { PERMISSIONS } from "../api/types/catalogue.ts";
import type { ContactsReason } from "../api/types/ContactsReason.ts";
import type { ContractReason } from "../api/types/ContractReason.ts";
import type { ErrorCode } from "../api/types/ErrorCode.ts";
import type { FailedAction } from "../api/types/FailedAction.ts";
import type { FormatCountry } from "../api/types/FormatCountry.ts";
import type { FormatKind } from "../api/types/FormatKind.ts";
import type { AgendaReason } from "../api/types/AgendaReason.ts";
import type { FeedReason } from "../api/types/FeedReason.ts";
import type { GuardsReason } from "../api/types/GuardsReason.ts";
import type { FillingReason } from "../api/types/FillingReason.ts";
import type { ImportsReason } from "../api/types/ImportsReason.ts";
import type { KernelReason } from "../api/types/KernelReason.ts";
import type { MergeReason } from "../api/types/MergeReason.ts";
import type { PresetsReason } from "../api/types/PresetsReason.ts";
import type { PublicFormReason } from "../api/types/PublicFormReason.ts";
import type { RefusalsReason } from "../api/types/RefusalsReason.ts";
import type { RelationsReason } from "../api/types/RelationsReason.ts";
import type { SchemasReason } from "../api/types/SchemasReason.ts";
import type { TerritoriesReason } from "../api/types/TerritoriesReason.ts";
import type { SnowflakeFailure } from "../api/types/SnowflakeFailure.ts";
import type { ServiceFailure } from "../api/types/ServiceFailure.ts";
import type { ServicesReason } from "../api/types/ServicesReason.ts";
import type { StorageFailure } from "../api/types/StorageFailure.ts";
import type { TransactionReason } from "../api/types/TransactionReason.ts";
import type { WebhookReason } from "../api/types/WebhookReason.ts";
import type { WidgetsReason } from "../api/types/WidgetsReason.ts";
import type { WorkflowsReason } from "../api/types/WorkflowsReason.ts";
import { culture, languageOf, perCulture } from "./index.ts";
import { named } from "./names.ts";

const numbers = perCulture((of) => new Intl.NumberFormat(of, { maximumFractionDigits: 20 }));
const plurals = perCulture((of) => new Intl.PluralRules(of));

export function number(value: number): string {
  return numbers().format(value);
}

/** The languages here only tell one from several. */
export function plural(count: number, one: string, several: string): string {
  return `${number(count)} ${plurals().select(count) === "one" ? one : several}`;
}

/** Why the server refuses something. */
export type Reason = KernelReason | SchemasReason | GuardsReason | PresetsReason | AccountsReason | ContactsReason | WidgetsReason | ServicesReason | ContractReason | WebhookReason | TransactionReason | WorkflowsReason | RefusalsReason | RelationsReason | AgendaReason | PublicFormReason | FillingReason | ExportReason | FeedReason | ImportsReason | TerritoriesReason | MergeReason | ServiceFailure | StorageFailure | SnowflakeFailure;

type Details<Name> = Omit<Extract<Reason, { reason: Name }>, "reason">;

/** A text for each reason, made with its details when it has some. */
export type ReasonTexts = {
  [Name in Reason["reason"]]: Name extends "action_failed"
    ? (details: FailedAction & { why: string }) => string
    : Name extends "box_failed"
      ? (details: Details<"box_failed"> & { why: string }) => string
      : Name extends "formula_broken"
        ? (details: Omit<Details<"formula_broken">, "why"> & { why: string }) => string
      : keyof Details<Name> extends never
        ? string
        : (details: Details<Name>) => string;
};

export interface FailureParts {
  passage: (step: string) => string;
  notMade: (object: string, name: string | null) => string;
  failed: (rank: number, service: string) => string;
  field: (field: string, why: string) => string;
  nothingKept: string;
}

/** « La fiche « Livrer la tireuse » (Ticket) n'a pas été créée. Champ « Contact » : À remplir. » */
export function actionFailed(
  { to, moment, creates, object, name, rank, service, on, why }: FailedAction & { why: string },
  texts: FailureParts,
): string {
  return [
    // Nothing but the action was to be done during a step: the record goes nowhere.
    ...(moment === "during" ? [] : [texts.passage(named(to))]),
    creates && object
      ? texts.notMade(capital(named(object)), name)
      : texts.failed(rank, named(service)),
    on ? texts.field(named(on), why) : why,
    texts.nothingKept,
  ].join(" ");
}

export interface FormatTexts {
  /** Name of the field, by country. */
  registrationNumber: Record<FormatCountry, string>;
  /** « un SIREN », then « a 9 chiffres ». */
  written: Record<FormatKind, Record<FormatCountry, [name: string, rule: string]>>;
  checkDigit: string;
  example: (example: string) => string;
  /** A value that was there before its country. */
  correct: string;
  /** `name`: « un SIREN ». */
  notOne: (name: string) => string;
}

/** Why a value is not as its country writes it. */
export function offFormat(
  { country, kind, fault, kept, example }: Details<"off_format">,
  texts: FormatTexts,
): string {
  const [name, rule] = texts.written[kind][country];
  const why = fault === "check_digit" ? texts.checkDigit : `${capital(name)} ${rule}.`;
  return [why, texts.example(example), ...(kept ? [texts.correct] : [])].join(" ");
}

/** What went wrong, when the server gives no reason or did not answer. */
export type Failure = ErrorCode | "unreachable" | "unreadable" | "unfinished";
export type FailureTexts = Record<Failure, string>;

/** Those of the blocks, then those of the kernel. */
export type PermissionTexts = Record<
  (typeof PERMISSIONS)[number] | "admin" | "member" | "manage_site",
  string
>;

/** With its full stop: people often leave it out. */
export const sentence = (text: string) => (/[.!?…]$/.test(text) ? text : `${text}.`);

/** « un, deux et trois ». */
export const enumeration = (parts: string[]) =>
  new Intl.ListFormat(culture, { type: "conjunction" }).format(parts);

export const capital = (text: string) => text.charAt(0).toLocaleUpperCase(culture) + text.slice(1);

/** « Français (France) », each in its own language. */
export function cultureName(of: string): string {
  const names = new Intl.DisplayNames(of, { type: "language", languageDisplay: "standard" });
  return capital(names.of(of) ?? of);
}

const countries = perCulture((of) => new Intl.DisplayNames(of, { type: "region" }));

/** Name of a country, from its ISO2 code. */
export const countryName = (iso2: string) => countries().of(iso2) ?? iso2;

const currencies = perCulture((of) => new Intl.DisplayNames(of, { type: "currency" }));

/** Name of a currency, from its ISO 4217 code. */
export const currencyName = (code: string) => currencies().of(code) ?? code;

const languages = perCulture((of) => new Intl.DisplayNames(of, { type: "language" }));

/** Name of a language, in the current one. */
export function languageName(language: string): string {
  return languages().of(language) ?? language;
}

/** The name of a type of record inside a sentence: « Comptes » is « comptes » there, « SAV » stays. */
export const inSentence = (name: string) =>
  languageOf(culture) === "de" || name.charAt(1) !== name.charAt(1).toLocaleLowerCase(culture)
    ? name
    : name.charAt(0).toLocaleLowerCase(culture) + name.slice(1);

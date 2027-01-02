import type { Labels } from "../../api/types/Labels.ts";
import type { ModuleUse } from "../../api/types/ModuleUse.ts";
import type { PatternProblem } from "../../api/types/PatternProblem.ts";
import type { Usage } from "../../api/types/Usage.ts";
import { TABLES } from "../../api/types/catalogue.ts";
import { calendarDate, fileSize, list, sinceDay } from "../../ui/format.ts";
import { named, tableName, titleText, ownName } from "../names.ts";
import formats from "./formats.ts";
import forms from "./forms.ts";
import formulas from "./formulas.ts";
import legal from "./legal.ts";
import links from "./links.ts";
import objects from "./objects.ts";
import workflows from "./workflows.ts";
import { actionFailed, capital, enumeration, type FailureTexts, number, offFormat, type PermissionTexts, plural, type ReasonTexts, sentence } from "../words.ts";

export const failures: FailureTexts = {
  unreachable: "Der Server antwortet nicht. Prüfen Sie Ihre Verbindung und versuchen Sie es erneut.",
  unreadable: "Der Server antwortet nicht richtig. Versuchen Sie es gleich noch einmal.",
  internal: "Auf dem Server ist ein Problem aufgetreten. Versuchen Sie es gleich noch einmal.",
  unavailable: "Dieses Unternehmen ist derzeit nicht verfügbar. Versuchen Sie es gleich noch einmal.",
  unfinished: "Die Anmeldung wurde nicht abgeschlossen. Beginnen Sie von vorn.",
  unauthorized: "Ihre Sitzung ist beendet. Melden Sie sich erneut an.",
  forbidden: "Dazu sind Sie nicht berechtigt.",
  too_many_attempts: "Zu viele Versuche. Warten Sie einige Minuten und versuchen Sie es erneut.",
  too_many_calls: "Zu viele Aufrufe in einer Minute. Warten Sie einen Moment und versuchen Sie es erneut.",
  too_slow: "Die Antwort dauert zu lange. Fragen Sie weniger auf einmal ab, oder versuchen Sie es gleich noch einmal.",
  identity_provider: "Der Anmeldedienst hat nicht wie erwartet geantwortet. Versuchen Sie es erneut.",
  not_found: "Nicht gefunden. Der Eintrag wurde vielleicht gelöscht.",
  invalid: "Dieser Wert wird nicht akzeptiert.",
  conflict: "Inzwischen wurde etwas geändert. Laden Sie die Seite neu.",
  bad_request: "Die Anfrage wurde nicht verstanden. Laden Sie die Seite neu und beginnen Sie von vorn.",
};

export const permissions: PermissionTexts = {
  "schemas.write": "Eigenschaften der Datensätze anpassen",
  "schemas.create_modules": "Module anlegen",
  "guards.write": "Guards anlegen und ändern",
  "feed.read": "die Daten für Berichte lesen",
  "views.export": "in eine Tabellenkalkulation exportieren",
  "imports.run": "eine Excel- oder CSV-Datei importieren",
  "relations.write": "Beziehungstypen hinzufügen und ändern",
  "workflows.force": "einen Schritt eines Workflows erzwingen",
  "presets.write": "Presets anlegen und ändern",
  "accounts.read": "Firmen ansehen",
  "accounts.write": "Firmen bearbeiten",
  "accounts.archive": "Firmen archivieren",
  "accounts.merge": "Firmen zusammenführen",
  "contacts.read": "Kontakte ansehen",
  "contacts.write": "Kontakte bearbeiten",
  "contacts.archive": "Kontakte archivieren",
  "contacts.merge": "Kontakte zusammenführen",
  "api.connect_agent": "einen Agenten verbinden",
  "api.create_key": "einen API-Schlüssel erstellen",
  "api.manage_connections": "API-Verbindungen verwalten",
  "reports.create": "Berichte erstellen",
  admin: "das Unternehmen verwalten",
  member: "Mitglied des Unternehmens sein",
  manage_site: "das CRM verwalten",
};

/** What else comes with some of them. */
export const permissionHelp: Partial<PermissionTexts> = {
  "schemas.create_modules":
    "Diese Rolle kann in einer Testumgebung auch eine Version speichern. In die Produktion übernimmt es weiterhin der Administrator.",
  "feed.read":
    "Die Person kann einem Programm wie Excel einen Schlüssel geben, der liest, was ein Administrator freigegeben hat, unter den Datensätzen, die sie selbst sieht.",
  "views.export":
    "Damit lässt sich in einer Excel-Datei mitnehmen, was Listen und Tabellen zeigen. Für eine Datei gilt keine Berechtigung mehr.",
  "imports.run":
    "Die Person richtet Importe ein und startet sie erneut, im Rahmen ihrer übrigen Rechte: Sie füllt nur Objekte, die sie ändern darf.",
  "relations.write":
    "Auch in der Produktion, sofort und ohne Version. Um zwei Einträge zu verbinden, genügt das Recht, den Eintrag zu ändern.",
  "workflows.force":
    "Die Person bringt einen Eintrag zum nächsten Schritt, ohne dass die Bedingung erfüllt ist, und gibt einen Grund an. Ist der Button bestimmten Rollen vorbehalten, braucht sie eine davon.",
  "api.connect_agent":
    "Die Person kann einen Agenten wie Claude für sich arbeiten lassen, nie über ihre eigenen Rechte hinaus.",
  "api.create_key":
    "Die Person kann einer anderen Software einen Schlüssel geben, der für sie arbeitet, nie über ihre eigenen Rechte hinaus. Ein Schlüssel lässt sich kopieren und weitergeben.",
  "api.manage_connections":
    "Die Person kann die API-Verbindungen des ganzen Unternehmens sehen und trennen.",
  "reports.create":
    "Die Person erstellt ihre Berichte in Superset. Dort sieht sie nur die Datensätze und Felder, die sie im CRM sieht.",
};

const patternProblems: Record<PatternProblem, string> = {
  class_unclosed: "Eine Klammer „[“ ist nicht geschlossen.",
  group_unclosed: "Eine Klammer „(“ ist nicht geschlossen.",
  group_unopened: "Eine Klammer „)“ ist nicht geöffnet.",
  repetition: "Eine Wiederholung in geschweiften Klammern „{ }“ stimmt nicht.",
  nothing_to_repeat: "Vor „*“, „+“, „?“ oder „{“ steht nichts, was wiederholt werden kann.",
  range: "In eckigen Klammern ist ein Bereich verkehrt herum, wie „9-0“.",
  escape: "Auf „\\“ folgt ein unbekanntes Zeichen.",
  unsupported: "Sie verwendet eine Schreibweise, die das CRM nicht annimmt, wie „(?=“ oder „\\1“.",
  other: "Das CRM versteht sie nicht.",
};

const day = (date: string) => (date === "today" ? "heute" : `dem ${calendarDate(date)}`);

/** What leads from a module to another one. */
function thing(use: ModuleUse): string {
  if ("field" in use) return `das Feld „${named(use.field)}“`;
  if ("table" in use) return `die Tabelle „${named(use.table)}“`;
  if ("page" in use) return `die Seite „${named(use.page)}“`;
  if ("guard" in use) return `den Guard „${named(use.guard)}“`;
  if ("screen" in use) return `den Bildschirm „${named(use.screen)}“`;
  if ("form" in use) return `die Form „${named(use.form)}“`;
  if ("fill" in use) return `das Ausfüllen von „${named(use.fill)}“`;
  if ("workflow" in use) return `den Workflow „${named(use.workflow)}“`;
  if ("automation" in use) return `die Automatisierung „${named(use.automation)}“`;
  if ("transaction" in use) return `die Transaktion „${named(use.transaction)}“`;
  if ("public_form" in use) return `das öffentliche Formular „${named(use.public_form)}“`;
  if ("date_rule" in use) return `das Datum „${named(use.date_rule)}“ eines Ereignisses`;
  if ("duplicate_rule" in use) return `die Dublettenregel „${named(use.duplicate_rule)}“`;
  if ("service" in use) return `den Dienst „${named(use.service)}“`;
  return `das Widget „${named(use.widget)}“`;
}

const uses = (all: Usage[]) => enumeration(all.map(({ labels }) => `„${named(labels)}“`));
const things = (uses: ModuleUse[]) => enumeration(uses.map(thing));
const quotedAll = (all: Labels[]) => enumeration(all.map((one) => `„${named(one)}“`));

/** Without a name, that of the program. */
const owner = (by: Labels | null) => (by ? `das Modul „${named(by)}“` : "das Basismodul");

export const reasons: ReasonTexts = {
  required: "Bitte ausfüllen.",
  too_long: ({ max }) => `Höchstens ${number(max)} Zeichen.`,
  forbidden_character: "Enthält ein unzulässiges Zeichen.",
  invalid_email: "Diese E-Mail-Adresse ist nicht gültig.",
  out_of_range: ({ min, max }) => `Zwischen ${number(min)} und ${number(max)}.`,
  record_changed: "Jemand anderes hat diesen Eintrag inzwischen geändert.",
  list_changed: "Die Liste hat sich inzwischen geändert. Beginnen Sie von vorn.",
  message_not_in_error: "Diese Nachricht ist nicht mehr fehlerhaft: Sie wurde gerade erneut verarbeitet oder verworfen.",
  message_replaying: "Diese Nachricht wird gerade erneut verarbeitet.",
  message_anonymised: "Diese Nachricht wurde anonymisiert: Sie kann nicht mehr erneut verarbeitet werden.",
  message_erased: "Diese Nachricht wurde gelöscht: Sie kann nicht mehr erneut verarbeitet werden.",
  chain_too_long: ({ max }) =>
    `Zu viele Reaktionen hintereinander: höchstens ${number(max)}. Prüfen Sie, ob Workflows sich gegenseitig immer wieder starten.`,
  missing_permission: ({ permission }) =>
    // Those about the objects of a company have no name here.
    permission in permissions
      ? `Ihnen fehlt diese Berechtigung: ${permissions[permission as keyof PermissionTexts]}.`
      : failures.forbidden,
  invalid_tenant: "Dieses Unternehmen gibt es nicht.",
  missing_tenant: "Es muss angegeben werden, um welches Unternehmen es geht.",
  other_tenant_token: "Dieser Zugang gilt für ein anderes Unternehmen.",
  no_access: "Ihre Anmeldung öffnet dieses Unternehmen nicht.",
  single_tenant_session: "Ihre Anmeldung öffnet nur ein Unternehmen.",
  last_administrator: "Mindestens ein Administrator muss bleiben.",
  unknown_role: "Diese Rolle gibt es nicht.",
  unknown_profile: "Dieses Profil gibt es nicht.",
  unknown_team: "Dieses Team gibt es nicht.",
  team_named: "Datensätze haben dieses Team: Geben Sie an, welches es ersetzt, oder keines.",
  not_in_team: "Diese Person ist nicht im Team dieses Feldes.",
  several_ticked: ({ count }) =>
    `${plural(count, "Eintrag hat", "Einträge haben")} mehrere angekreuzte Zeilen: Bestätigen Sie, dass nur die neueste angekreuzt bleibt.`,
  always_one: "Eine Zeile muss es immer haben: Kreuzen Sie eine andere an.",
  replacement_needed: "Geben Sie an, welche Zeile sie ersetzt.",
  unknown_replacement: "Diese Zeile kann sie nicht ersetzen.",
  opens_records: ({ count }) =>
    `${count} ${Number(count) === 1 ? "Datensatz wird" : "Datensätze werden"} für die genannten Personen sichtbar: Bitte bestätigen Sie.`,
  unknown_member: "Diese Person ist kein Mitglied des Unternehmens.",
  absence_over: "Dieser Tag ist schon vorbei.",
  owner_out_of_sight:
    "Sie würden diesen Eintrag nicht mehr sehen. Wählen Sie sich selbst oder jemanden, dessen Einträge Sie sehen.",
  unknown_permission: ({ name }) => `Die Berechtigung „${name}“ gibt es nicht.`,
  role_name_taken: "Eine Rolle hat bereits diesen Namen.",
  profile_name_taken: "Ein Profil hat bereits diesen Namen.",
  team_name_taken: "Ein Team hat bereits diesen Namen.",
  access_profile_name_taken: "Eines Ihrer Zugriffsprofile hat bereits diesen Namen.",
  nothing_allowed: "Kreuzen Sie mindestens ein Recht an: Sonst würde dieses Zugriffsprofil nichts erlauben.",
  accesses_for_people: "Eine Anwendung hat keinen Zugriff auf die Verbindungen und die Zugriffsprofile: Nur die Person verwaltet sie.",
  last_access_profile: "Das ist Ihr letztes Zugriffsprofil, und Verbindungen verwenden es. Erstellen Sie ein anderes, oder trennen Sie diese zuerst.",
  unknown_access_profile: "Dieses Zugriffsprofil gibt es nicht mehr. Wählen Sie ein anderes.",
  last_day_over: "Wählen Sie heute oder einen späteren Tag.",
  reports_for_a_year: ({ latest }) => `Ein Schlüssel, der die Daten für Berichte liest, gilt höchstens ein Jahr: Wählen Sie ein Ende spätestens am ${calendarDate(latest)}.`,
  reports_need_key: "Diese Daten werden nur mit einem API-Schlüssel gelesen.",
  unknown_exposed_object: "Dieses Objekt gibt es nicht, oder es kann nicht freigegeben werden.",
  unknown_exposed_column: ({ name }) => `Die Spalte „${name}“ gibt es nicht mehr. Laden Sie die Seite neu.`,
  view_key_format: "Verwenden Sie Kleinbuchstaben ohne Akzente, Ziffern und „_“, beginnend mit einem Buchstaben.",
  view_key_taken: ({ key }) => `Der technische Name „${key}“ wird schon von einem Objekt oder einer anderen Ansicht verwendet.`,
  report_view_exists: ({ name }) => `Eine andere Ansicht heißt schon „${name}“.`,
  view_guard_about_me:
    "Dieser Guard enthält „bin ich“: Was ausgegeben wird, hinge vom Eigentümer des Schlüssels ab. Wählen Sie einen anderen.",
  report_tool_stopped:
    "Superset antwortet nicht. Der Rest des CRM funktioniert: Versuchen Sie es in einigen Minuten erneut.",
  no_report_readers:
    "Der Server dieser Datenbank lässt das CRM die Lesekonten für Berichte nicht anlegen. Fragen Sie den Administrator des CRM.",
  snowflake_account_format: "Geben Sie den Namen des Kontos an, zum Beispiel „meineorg-meinkonto“, oder seine Adresse unter snowflakecomputing.com.",
  snowflake_name_format: "Verwenden Sie Buchstaben ohne Akzente, Ziffern und „_“, beginnend mit einem Buchstaben.",
  snowflake_not_linked: "Kein Snowflake-Konto ist verbunden.",
  snowflake_not_tried: "Testen Sie zuerst die Verbindung.",
  snowflake_silent: "Snowflake antwortet nicht. Prüfen Sie den Namen des Kontos.",
  snowflake_closed: ({ message }) => "Snowflake verweigert dem CRM den Zugang. Prüfen Sie, ob das Skript ausgeführt wurde." + (message && ` (${message})`),
  snowflake_refuses: ({ code, message }) => `Snowflake hat die Anfrage abgelehnt: ${message} (${code})`,
  snowflake_unread: "Das CRM konnte die Daten nicht vorbereiten.",
  view_guard_missing: ({ name }) => `Die Ansicht „${named(name)}“ verwendet einen Guard, der nicht da ist.`,
  invalid_agent_request: "Diese Anfrage ist ungültig. Es wurde nichts zugelassen. Beginnen Sie in der Anwendung von vorn.",
  key_in_address: "Ein Schlüssel gehört nie in eine Adresse: Senden Sie ihn im Header Authorization. Trennen Sie diesen, und erstellen Sie einen neuen.",
  for_screens: () => "Diese Adresse ist nur für die Bildschirme des CRM. Eine Anwendung ruft die auf, die mit /api/v1 beginnen.",
  already_member: "Diese Person hat bereits Zugriff auf das Unternehmen.",
  already_administrator: "Diese Person verwaltet dieses Kundenkonto bereits.",
  already_invited: "Für diese Person ist bereits eine Einladung offen. Widerrufen Sie sie, um eine neue zu erstellen.",
  slug_taken: ({ free }) =>
    `Diese Adresse ist bereits vergeben.${free ? ` Versuchen Sie zum Beispiel ${free}.` : ""}`,
  slug_reserved: "Diese Adresse ist reserviert.",
  slug_format: "2 bis 40 Zeichen: Kleinbuchstaben ohne Umlaute, Ziffern und Bindestriche.",
  culture_required: "Behalten Sie mindestens eine Sprache.",
  closed_culture: "Diese Sprache ist im Unternehmen nicht verfügbar.",
  level_out_of_range: ({ least, most }) => `Wählen Sie eine Stufe von ${least} bis ${most}.`,
  levels_reversed: "Die kleinste Zelle kann nicht größer sein als die größte.",
  not_geojson: ({ line }) => line > 0 ? `Diese Datei ist kein lesbares GeoJSON: Sie bricht in Zeile ${number(line)} ab.` : "Diese Datei ist kein GeoJSON.",
  no_contour: "Diese Datei enthält keine Grenze: nur Punkte oder Linien, oder nichts.",
  other_coordinates: ({ system }) => `Diese Datei ist nicht in Breite und Länge angegeben${system ? ` (sie nennt ${system})` : ""}. Exportieren Sie sie in WGS 84 (EPSG:4326).`,
  no_space_for_zones: "Für diese Datei ist nicht genug Platz übrig.",
  property_missing: ({ name }) => `Die Datei hat keine Eigenschaft „${name}“.`,
  identifier_missing: "Geben Sie an, welche Eigenschaft die Kennung der Zonen ist.",
  role_taken: "Nur eine Eigenschaft kann die Kennung sein, und nur eine der Name.",
  property_name_taken: "Eine andere Eigenschaft hat diesen Namen schon.",
  zone_set_name_taken: "Eine andere Sammlung hat diesen Namen schon.",
  zones_not_ready: "Die Zellen dieser Datei werden noch berechnet.",
  no_zone_ready: "Keine Zone ist bereit zum Speichern.",
  zone_file_changed: "Diese Datei wurde bereits gespeichert oder ersetzt.",
  unknown_country: "Unbekanntes Land.",
  unknown_currency: "Unbekannte Währung.",
  currency_not_accepted: "Das Unternehmen akzeptiert diese Währung nicht.",
  reference_currency: "Das ist die Referenzwährung. Legen Sie zuerst eine andere als Referenz fest.",
  already_installed: "Das CRM ist bereits eingerichtet. Melden Sie sich an.",
  password_length: ({ min, max }) => `${number(min)} bis ${number(max)} Zeichen.`,
  wrong_credentials: "E-Mail oder Passwort falsch.",
  code_expected: "Geben Sie auch Ihren Code ein.",
  wrong_code: "Dieser Code ist falsch. Er ändert sich alle 30 Sekunden: Nehmen Sie den neuesten.",
  code_key_expired: "Dieses Bild ist abgelaufen. Beginnen Sie von vorn, um ein neues zu erhalten.",
  code_required: "Dieses Unternehmen verlangt zusätzlich zum Passwort einen Code.",
  provider_required: ({ provider }) => `Dieses Unternehmen öffnet sich nur mit ${provider}.`,
  own_entrance_first: "Treten Sie zuerst einmal mit diesem Dienst ein und aktivieren Sie Ihren Code: Sonst könnten Sie sich aussperren.",
  provider_imposed: "Dieses Unternehmen öffnet sich nur mit diesem Dienst. Erlauben Sie zuerst einen anderen Zugang.",
  unknown_person: "Niemand hat diese E-Mail-Adresse.",
  no_code: "Diese Person hat keinen Code.",
  invalid_challenge: "Die Anmeldung wurde nicht abgeschlossen. Beginnen Sie von vorn.",
  invalid_invitation: "Diese Einladung ist nicht mehr gültig.",
  invalid_password_link: "Dieser Link funktioniert nicht mehr. Er galt 1 Stunde und nur einmal.",
  invalid_address: "Erwartet wird eine vollständige Adresse, die mit https:// beginnt, ohne Passwort und Parameter.",
  no_general_address: "Das CRM kennt seine eigene Adresse nicht: Es kann keinen Link senden.",
  no_mailer: "Das CRM sendet zurzeit keine E-Mails.",
  storage_taken: "Ein anderes CRM bewahrt hier schon seine Sicherungen auf. Wählen Sie einen Bucket nur für dieses.",
  invalid_color: "Erwartet wird eine Farbe, zum Beispiel #1b7a43.",
  not_a_picture: "Erwartet wird ein PNG- oder JPEG-Bild.",
  file_too_large: ({ max }) => `Datei zu groß: höchstens ${fileSize(max)}.`,
  file_kind_refused: "Dieser Dateityp wird nicht angenommen. Ein Programm, ein Skript oder eine Webseite wird immer abgelehnt.",
  not_that_kind: ({ extension }) => `Diese Datei ist keine ${extension.toUpperCase()}-Datei.`,
  file_with_macros: "Dieses Dokument enthält Makros, das sind kleine Programme. Speichern Sie es ohne sie.",
  empty_file: "Diese Datei ist leer.",
  images_only: "Dieses Feld nimmt nur Bilder an.",
  documents_only: "Dieses Feld nimmt nur Dokumente an, keine Bilder.",
  file_gone: "Diese Datei gibt es nicht mehr.",
  files_unavailable: "Die Dateien sind im Moment nicht erreichbar. Informieren Sie Ihren Administrator.",
  disk_full: "Es ist kein Platz mehr frei. Informieren Sie Ihren Administrator.",
  already_joined: "Sie haben bereits Zugriff auf dieses Unternehmen. Melden Sie sich an.",
  account_exists: "Mit dieser E-Mail gibt es bereits einen Zugang. Geben Sie dessen Passwort ein.",
  no_password: "Mit dieser E-Mail meldet man sich ohne Passwort an. Bitten Sie den Support des CRM um eines und öffnen Sie dann diesen Link erneut.",
  not_installed: "Das CRM ist noch nicht eingerichtet. Zuerst muss der Administrator seinen Zugang anlegen.",
  terms_not_accepted: "Akzeptieren Sie die allgemeinen Nutzungsbedingungen, um Ihr Konto anzulegen.",
  terms_outdated: "Die Bedingungen haben sich gerade geändert. Lesen Sie die neue Version und akzeptieren Sie sie.",
  terms_to_accept: "Akzeptieren Sie die Nutzungsbedingungen, um fortzufahren.",
  legal_information_missing: ({ fields }) =>
    `In diesem Text fehlt: ${list(fields.map((field) => legal.fields[field]))}.`,
  legal_text_changed: "Jemand hat diesen Text gerade geändert. Laden Sie die Seite neu, um dessen Version zu sehen.",
  email_taken: "Mit dieser E-Mail gibt es bereits einen Zugang. Melden Sie sich an.",
  customer_exists: "Sie haben bereits ein Kundenkonto.",
  no_resources: "Ihr Kundenkonto hat noch keine Ressourcen. Der Administrator des CRM muss ihm welche zuweisen.",
  tenant_limit_reached: ({ max }) => `Ihr Kundenkonto hat seine Grenze erreicht: ${max} Unternehmen.`,
  space_full: "Ihr Kundenkonto hat keinen Speicherplatz mehr für ein weiteres Unternehmen. Wenden Sie sich an den Administrator des CRM.",
  entry_blocked: "Die Eingabe ist gesperrt: Der Speicherplatz des Unternehmens ist voll. Ansehen und Löschen sind weiterhin möglich.",
  providers_disabled: "Die Anmeldung über einen anderen Dienst ist in diesem CRM nicht aktiviert.",
  unknown_provider: "Diesen Anmeldedienst gibt es nicht oder er ist nicht mehr aktiv.",
  provider_name_taken: "Ein Anmeldedienst hat bereits diesen Namen.",
  no_provider_there: "Unter dieser Adresse antwortet kein Anmeldedienst.",
  identity_taken: "Diese Identität ist bereits mit einer anderen Person verknüpft.",
  email_domain_format: ({ name }) => `„${name}“ ist keine E-Mail-Domain. Beispiel: norelia.fr`,
  email_domain_taken: ({ name, provider }) => `E-Mails von ${name} gehen bereits an ${provider}.`,
  secret_refused:
    "Der Anmeldedienst lehnt dieses Geheimnis ab. Vielleicht ist es abgelaufen oder falsch übertragen. Bei Microsoft wird der „Wert“ benötigt, nicht die „ID“.",
  provider_not_tested: "Testen Sie diese Anmeldung zuerst.",
  only_entrance:
    "Kein Administrator könnte mehr eintreten. Zuerst muss ein Administrator ein Passwort oder einen anderen Dienst haben.",
  other_tenant_invitation: "Diese Einladung gilt für ein anderes Unternehmen.",
  invited_email_expected: "Melden Sie sich mit der eingeladenen E-Mail-Adresse an.",
  sign_in_expired: "Diese Anmeldung ist abgelaufen. Beginnen Sie von vorn.",
  host_format: "Erwartet wird ein Domainname, zum Beispiel yoops.org.",
  site_name_format: ({ name }) =>
    `„${name}“ ist nicht möglich: Kleinbuchstaben ohne Umlaute, Ziffern und Bindestriche.`,
  too_many_names: ({ max }) => `Höchstens ${number(max)} Namen.`,
  site_name_used: ({ name, tenant }) => `„${name}“ ist bereits die Adresse von ${tenant}.`,
  no_secret_key:
    "Das CRM kann kein Passwort speichern: Es wurde ohne Schlüssel (CRM_SECRET_KEY) gestartet.",
  registry_name_taken: "Eine Registry hat diesen Namen schon.",
  registry_exists: ({ name }) => `Diese Adresse ist schon unter dem Namen „${name}“ zugelassen.`,
  registry_address_format:
    "Die Adresse einer Registry wird erwartet, zum Beispiel ghcr.io/beispiel.",
  registry_not_https:
    "Die Adresse muss mit https beginnen: Was von dort kommt, muss geschützt sein.",
  registry_not_there: "Keine Registry unter dieser Adresse.",
  registry_silent: "Die Registry antwortet nicht.",
  registry_not_public:
    "Diese Adresse führt in ein internes Netz. Nur eine Einstellung des Servers kann das zulassen (CRM_REGISTRY_ALLOW_PRIVATE_NETWORK).",
  registry_key_refused: "Die Registry lehnt den Schlüssel ab.",
  registry_refuses: ({ status }) => `Die Registry lehnt die Anfrage ab (Code ${status}).`,
  registry_unreadable:
    "Die Registry sendet eine Antwort, die unvollständig ist oder die das CRM nicht lesen kann.",
  registry_in_use: ({ count }) =>
    `${plural(count, "Dienst kommt", "Dienste kommen")} aus dieser Registry: Es kann nichts geändert werden.`,
  registry_uses_unknown: ({ count }) =>
    `${plural(count, "Unternehmen antwortet nicht", "Unternehmen antworten nicht")}: Ob sie diese Registry nutzen, ist unbekannt. Versuchen Sie es später noch einmal.`,
  registry_gone: "Diese Registry ist nicht mehr zugelassen.",
  package_format:
    "Der Name eines Pakets wird erwartet: Kleinbuchstaben, Ziffern, Bindestriche und /.",
  package_outside: ({ address }) =>
    `Dieses Paket gehört nicht zu dem, was zugelassen ist (${address}).`,
  package_missing: "Dieses Paket oder diese Version gibt es in der Registry nicht.",
  package_private:
    "Die Registry lässt dieses Paket nicht lesen: Es existiert nicht oder verlangt einen Schlüssel.",
  package_not_service: "Dieses Paket enthält keinen Dienst des CRM.",
  package_too_big: ({ max }) => `Diese Datei ist zu groß: höchstens ${number(max)} MB.`,
  version_format: "Eine Versionsnummer wird erwartet, zum Beispiel 1.4.0.",
  server_name_taken: "Eine Verbindung trägt bereits diesen Namen.",
  server_exists: ({ name }) =>
    `Dieser Server ist bereits unter dem Namen „${name}“ verbunden.`,
  server_host_format:
    "Nur eine Adresse wird erwartet, wie db.beispiel.de, ohne https:// und ohne Port.",
  server_unreachable: "Unter dieser Adresse und diesem Port antwortet kein PostgreSQL-Server.",
  server_unencrypted:
    "Dieser Server nimmt keine verschlüsselten Verbindungen an. Aktivieren Sie SSL in PostgreSQL.",
  server_refuses:
    "Der Server verweigert den Zugang. Prüfen Sie Benutzer, Passwort und ob der Server Verbindungen des CRM annimmt.",
  server_fails: ({ code }) =>
    `Der Server hat mit einem Fehler geantwortet (PostgreSQL-Code ${code}).`,
  server_cannot_create: "Dieser Benutzer darf keine Datenbanken anlegen (CREATEDB).",
  server_too_old: ({ found, min }) =>
    `Dieser Server hat PostgreSQL ${found}. Version ${min} oder neuer ist nötig.`,
  server_in_use: ({ count }) =>
    `Dieser Server enthält noch ${plural(count, "Datenbank", "Datenbanken")}. Er kann nicht entfernt werden.`,
  server_allocated: ({ count }) =>
    `Dieser Server ist zugeteilt an ${plural(count, "Kundenkonto", "Kundenkonten")}. Er kann nicht entfernt werden.`,
  server_gone: "Dieser Server wurde gerade entfernt. Wählen Sie einen anderen.",
  server_lacks_databases: ({ count }) =>
    `Unter dieser Adresse fehlen: ${plural(count, "Unternehmensdatenbank", "Unternehmensdatenbanken")}.`,
  main_server: "Das ist der Server des CRM selbst: Seine Verbindung wird hier nicht geändert.",

  repository_address: "Erwartet wird eine Adresse, die mit https:// beginnt, ohne Passwort darin.",
  repository_unreachable: "Unter der Adresse des Git-Repositorys antwortet nichts.",
  repository_not_found: "Kein Git-Repository unter dieser Adresse, oder der Schlüssel erlaubt nicht, es zu sehen.",
  repository_key_refused: "Der Zugriffsschlüssel wird abgelehnt. Vielleicht ist er abgelaufen oder falsch kopiert.",
  repository_read_only: "Der Schlüssel erlaubt Lesen, aber nicht Schreiben. Geben Sie ihm bei Ihrem Git-Dienst Schreibrecht für dieses Repository.",
  repository_used: "Dieses Repository enthält bereits Versionen von Einstellungen. Nehmen Sie ein anderes, leeres.",
  repository_branch: "Dieser Branch-Name ist nicht möglich. Verwenden Sie Buchstaben ohne Akzente, Ziffern, Bindestriche oder Punkte.",
  repository_branch_used: "Dieser Branch enthält bereits etwas anderes oder gehört zu einer Kopie. Wählen Sie einen anderen Namen.",
  repository_changed: "Das Git-Repository wurde verändert: Jemand hat einen Branch des CRM oder ein Versions-Tag geändert. Stellen Sie den vorherigen Zustand wieder her oder verbinden Sie ein leeres Repository.",
  repository_rejects: "Das Git-Repository lehnt ab, was das CRM sendet. Prüfen Sie, ob die Branches des CRM dort geschützt sind.",
  repository_key_needed: "Die Adresse hat sich geändert: Geben Sie den Zugriffsschlüssel dieses Repositorys ein.",
  settings_locked: "Die Einstellungen sind hier gesperrt. Sie werden in einer Kopie geändert.",
  only_in_copy: "Dies wird in einer Testumgebung geändert und dann in die Produktion übernommen.",
  only_people: "Das kann nur eine Person tun, am Bildschirm.",
  anonymised: "Diese Person ist anonymisiert: Ihr Eintrag lässt sich nicht mehr ändern.",
  records_paused: "Die Einstellungen werden gerade aktualisiert. Die Eingabe ist gleich wieder möglich: Was Sie eingegeben haben, bleibt hier.",
  no_open_batch: "Die Einstellungen dieser Kopie werden nicht mehr geändert.",
  copy_behind: ({ version }) => `Diese Kopie hat nicht die neuesten Einstellungen (Version ${version}). Übernehmen Sie sie zuerst auf der Seite der Kopie.`,
  other_batch_open: ({ environment, since }) => `Die Einstellungen werden in der Kopie „${environment}“ geändert, seit ${sinceDay(since, (day) => `dem ${day}`)}. Nur eine Kopie auf einmal kann sie ändern.`,
  batch_open: "Die Einstellungen dieser Umgebung werden gerade geändert. Schließen Sie es ab und kopieren Sie sie dann.",
  copy_in_progress: "Eine Kopie dieser Umgebung ist nicht fertig. Warten Sie, bis sie bereit ist, oder brechen Sie sie ab.",
  nothing_to_apply: "Diese Umgebung hat diese Version bereits.",
  version_changed: "Diese Kopie hat sich inzwischen geändert. Prüfen Sie noch einmal, was sich ändert.",
  update_in_progress: "Die Einstellungen werden gerade aktualisiert. Warten Sie, bis es fertig ist.",
  used_settings: "Einträge verwenden eine Einstellung, die wegfällt. Geben Sie an, was damit geschehen soll.",
  several_values: ({ count }) =>
    `${plural(count, "Eintrag hat", "Einträge haben")} mehrere Werte: Korrigieren Sie sie zuerst.`,
  several_values_of: ({ name, count }) =>
    `„${titleText(name)}“: ${plural(count, "Eintrag hat", "Einträge haben")} mehrere Werte. Korrigieren Sie sie zuerst.`,
  duplicates_of: ({ name, duplicates }) =>
    `„${titleText(name)}“: ${plural(duplicates.count, "Eintrag ist", "Einträge sind")} doppelt. Korrigieren Sie sie zuerst.`,
  value_taken: "Ein anderer Eintrag hat diesen Wert gerade übernommen.",
  copy_refuses: "Das geschieht nicht in einer Kopie, sondern in der Produktion.",
  no_repository: "Für eine Kopie ist ein Git-Repository nötig: Es bewahrt jede Version Ihrer Einstellungen auf.",
  no_copy_resources: "Ihrem Kundenkonto stehen noch keine Kopien zu. Der Administrator des CRM kann ihm welche zuteilen.",
  copy_limit_reached: ({ max }) => `Ihr Kundenkonto hat sein Limit erreicht: ${plural(max, "Kopie", "Kopien")}. Der Administrator des CRM kann es erhöhen.`,
  copy_space_full: "Ihre Kopien haben keinen Speicherplatz mehr. Wenden Sie sich an den Administrator des CRM.",
  copy_name_taken: "Eine Umgebung trägt diesen Namen bereits.",
  person_expected: "Nur eine angemeldete Person kann eine Kopie anlegen.",

  key_format: "Schlüssel: ein Buchstabe, dann Buchstaben ohne Umlaute, Ziffern oder Unterstriche.",
  key_taken: ({ key }) => `Der Schlüssel „${key}“ ist bereits vergeben.`,
  column_exists: ({ name, table }) =>
    // Not the table of an object that the company made.
    table in TABLES
      ? `Das Feld „${name}“ gibt es bereits in der Tabelle ${tableName(table)}.`
      : `Das Feld „${name}“ gibt es bereits.`,
  property_exists: ({ name, archived }) =>
    `Die Eigenschaft „${name}“ gibt es bereits.${archived ? " Sie ist archiviert: Stellen Sie sie wieder her." : ""}`,
  property_used: "Einträge verwenden diese Eigenschaft: Archivieren Sie sie.",
  table_busy: "An diesen Einträgen wird gerade gearbeitet. Versuchen Sie es gleich noch einmal.",
  too_many_properties: "Diese Tabelle hat die maximale Anzahl an Eigenschaften erreicht.",
  nested_only_in_groups: "Nur eine Feldgruppe kann andere Felder enthalten.",
  link_mismatch: "Wählen Sie das Objekt, zu dem dieses Feld führt.",
  link_not_here: "Eine Feldgruppe kann keine Verknüpfung mit einem Objekt enthalten.",
  group_not_here: "Ein Ereignis enthält keine Feldgruppe.",
  event_key_taken: ({ key, name, module, archived }) =>
    `Den Schlüssel „${key}“ hat bereits das Ereignis „${named(name)}“ im Modul „${named(module)}“${archived ? ", das archiviert ist" : ""}. Wählen Sie einen anderen englischen Namen.`,
  unknown_workflow: ({ key }) => `Den Workflow „${key}“ gibt es in diesem Modul nicht mehr.`,
  unknown_business_event: "Dieses Ereignis gibt es nicht mehr.",
  event_out_of_reach: ({ module }) =>
    `Dieses Modul gibt nicht an, dass es das Modul „${module}“ benötigt, das dieses Ereignis mitbringt.`,
  event_not_filled: () => "Einige Stellen lösen dieses Ereignis aus, ohne dieses Feld auszufüllen.",
  type_in_use: "Einträge haben bereits einen Wert in diesem Feld: Mit einem anderen Typ ginge er verloren. Archivieren Sie dieses Feld und erstellen Sie ein neues.",
  group_stays: "Eine Feldgruppe behält ihren Typ, und kein anderes Feld wird zu einer Gruppe.",
  unknown_schema: "Diese Feldgruppe gibt es nicht.",
  schema_in_itself: "Eine Gruppe kann sich nicht selbst enthalten.",
  table_schema: "Die Felder einer Tabelle können nicht als Gruppe dienen.",
  no_custom_properties: "Diese Tabelle erlaubt keine Eigenschaften.",
  unknown_property: "Diese Eigenschaft gibt es nicht.",
  list_expected: "Eine Liste wird erwartet.",
  too_many_items: ({ max }) => `Höchstens ${number(max)} Werte.`,
  text_expected: "Ein Text wird erwartet.",
  number_expected: "Eine Zahl wird erwartet.",
  boolean_expected: "Ja oder Nein wird erwartet.",
  date_expected: "Ein Datum wird erwartet.",
  file_expected: "Eine Datei wird erwartet.",
  file_not_here: "Eine Datei gehört weder in eine Feldgruppe noch in ein Ereignis.",
  group_expected: "Eine Feldgruppe wird erwartet.",
  unknown_record: "Diesen Eintrag gibt es nicht, oder Sie dürfen ihn nicht sehen.",
  linked_record_archived: "Dieser Eintrag ist archiviert: Wählen Sie einen anderen.",
  linked_record_off_guard: ({ guard }) => `Dieser Eintrag erfüllt „${named(guard)}“ nicht.`,
  not_reference: "Wählen Sie mit dem Modul gelieferte Daten.",
  reference_linked: ({ name }) => `„${name}“ ist mit diesen Daten verknüpft. Entfernen Sie das zuerst.`,

  unknown_account: "Diese Firma gibt es nicht.",
  group_in_itself: "Eine Firma kann weder sich selbst noch einer ihr bereits untergeordneten Firma untergeordnet sein.",

  list_mismatch: "Wählen Sie eine Werteliste.",
  list_exists: ({ name }) => `Die Liste „${name}“ gibt es bereits: Wählen Sie sie aus oder ändern Sie den Namen.`,
  list_used: "Ein Feld verwendet diese Liste: Sie kann nicht gelöscht werden.",
  list_has_fields: ({ count }) => objects.listStays(count),
  supplied_by_crm: "Vom CRM vorgegeben: Es lässt sich nicht löschen.",
  personal_by_module: "Vom Modul gesetzt: Diese Kennzeichnung lässt sich nicht entfernen.",
  of_another_module: links.elsewhere,
  field_has_values: "Einige Einträge haben schon einen Wert: Dieses Feld wird archiviert, nicht gelöscht.",
  only_on_screen: "Das kann vorerst nur eine Person am Bildschirm tun.",
  duplicate_value: "Dieser Wert ist bereits ausgewählt.",
  unknown_value: "Diesen Wert gibt es nicht.",
  value_archived: "Dieser Wert wurde aus der Liste zurückgezogen, allein oder mit dem Wert, zu dem er gehört.",
  value_key_format: "Schlüssel: Kleinbuchstaben ohne Umlaute, Ziffern oder Unterstriche.",
  value_exists: ({ name, withdrawn }) =>
    withdrawn
      ? `„${name}“ wurde aus dieser Liste zurückgezogen: Nehmen Sie den Wert wieder auf.`
      : `„${name}“ gibt es in dieser Liste bereits.`,
  value_in_itself: "Ein Wert kann nicht zu sich selbst gehören.",
  too_many_levels: ({ max }) => `Die Hierarchie hat höchstens ${max} Ebenen.`,
  last_value: "Mindestens ein Wert muss bleiben.",

  module_key_taken: ({ key, name, archived }) =>
    archived
      ? "Ein archiviertes Modul hat bereits diesen Schlüssel. Stellen Sie es wieder her, oder wählen Sie einen anderen englischen Namen."
      : `Der Schlüssel „${key}“ gehört bereits zum Modul „${named(name)}“. Ändern Sie den englischen Namen.`,
  module_key_reserved: ({ key }) =>
    `Der Schlüssel „${key}“ ist dem CRM vorbehalten. Ändern Sie den englischen Namen.`,
  module_exists: ({ name }) => `Ein Modul heißt bereits „${name}“: Wählen Sie einen anderen Namen.`,
  unknown_module: ({ key }) => `Das Modul „${key}“ gibt es nicht mehr.`,
  module_circle: ({ path }) => {
    const names = path.map(named);
    const [from, to] = [names[0], names.at(-1)];
    const between = names.slice(1, -1).map((name) => `„${name}“`);
    if (names.length < 2) return "Ein Modul kann sich nicht selbst benötigen.";
    if (between.length === 0) {
      return `„${from}“ benötigt bereits „${to}“. Zwei Module können sich nicht gegenseitig benötigen.`;
    }
    const through = enumeration(between);
    return `„${from}“ benötigt bereits „${to}“, über ${through}. Zwei Module können sich nicht gegenseitig benötigen.`;
  },
  module_in_use: ({ by, uses }) =>
    `„${named(by)}“ verwendet dieses Modul noch: ${things(uses)}. Entfernen Sie das zuerst.`,
  module_archived: "Dieses Modul ist archiviert: Stellen Sie es zuerst wieder her.",
  module_needed: ({ by, archived, uses }) => {
    if (archived) {
      return `Das ebenfalls archivierte Modul „${named(by)}“ benötigt dieses. Löschen Sie es zuerst endgültig.`;
    }
    return uses.length > 0
      ? `Das Modul „${named(by)}“ benötigt dieses für ${things(uses)}. Löschen Sie zuerst „${named(by)}“, oder entfernen Sie das und nehmen Sie dann bei „Benötigt“ das Häkchen dieses Moduls weg.`
      : `Das Modul „${named(by)}“ benötigt dieses. Löschen Sie zuerst „${named(by)}“, oder nehmen Sie bei „Benötigt“ das Häkchen dieses Moduls weg.`;
  },
  guard_needed: ({ guard, by, used }) =>
    `Der Guard „${named(guard)}“ würde auch gelöscht, aber ${owner(by)} verwendet ihn für ${thing(used)}. Entfernen Sie ihn zuerst dort.`,
  object_needed: ({ by, used }) =>
    `${capital(owner(by))} verwendet es noch für ${thing(used)}. Entfernen Sie das zuerst.`,
  object_key_taken: ({ key, name, archived }) =>
    archived
      ? "Ein archiviertes Objekt hat bereits diesen Schlüssel. Stellen Sie es wieder her, oder wählen Sie einen anderen englischen Namen."
      : `Der Schlüssel „${key}“ gehört bereits zum Objekt „${named(name)}“. Ändern Sie den englischen Namen.`,
  object_key_reserved: ({ key }) =>
    `Der Schlüssel „${key}“ ist dem CRM vorbehalten. Ändern Sie den englischen Namen.`,
  object_exists: ({ name }) => `Ein Objekt heißt bereits „${name}“: Wählen Sie einen anderen Namen.`,
  unknown_object: "Dieses Objekt gibt es nicht mehr.",
  object_out_of_reach: ({ module }) =>
    module === "base"
      ? "Dieses Objekt gehört zum Basismodul: Kreuzen Sie es unter „Benötigt“ an."
      : `Dieses Objekt gehört zu einem anderen Modul mit dem Schlüssel „${module}“.`,
  table_key_taken: ({ key, name }) =>
    name
      ? `Der Schlüssel „${key}“ gehört in diesem Objekt bereits zu „${ownName(name)}“. Ändern Sie den englischen Namen.`
      : `Der Schlüssel „${key}“ ist dem CRM vorbehalten. Ändern Sie den englischen Namen.`,
  table_exists: ({ name }) => `Eine Tabelle dieses Objekts heißt bereits „${name}“: Wählen Sie einen anderen Namen.`,
  archived_record: "Dieser Eintrag ist archiviert: Stellen Sie ihn wieder her, um ihn zu ändern.",
  record_merged: "Dieser Eintrag wurde in einem anderen aufgenommen: Er ändert sich nicht mehr.",
  merge_choice: "Wählen Sie, was bleiben soll.",
  merged_with_its_group: "Eine Firma lässt sich nicht mit ihrer übergeordneten Firma zusammenführen. Trennen Sie sie zuerst.",
  merge_same_record: "Wählen Sie einen anderen Eintrag: Das ist derselbe.",
  merge_archived: "Ein archivierter Eintrag lässt sich nicht zusammenführen.",
  merge_unseen: "Sie müssen beide Einträge sehen können, um sie zusammenzuführen.",
  specialization_inactive: ({ specialization, guard }) =>
    `„${named(specialization)}“ gilt für diesen Eintrag nicht${guard ? `: Er erfüllt „${named(guard)}“ nicht` : ""}. Die Angaben dort lassen sich nicht mehr ändern.`,
  only_for_specialization: "Nur eine Spezialisierung kann einen Guard haben.",
  duplicate: ({ fields, record }) =>
    `Ein anderer Eintrag hat schon ${fields.length === 1 ? "denselben Wert" : "dieselben Werte"} in ${quotedAll(fields)}${record ? `: ${record.name}` : ""}.`,
  archived_twins: () => "Ein archivierter Eintrag hat diese Werte schon.",
  duplicates_exist: ({ duplicates }) =>
    `Diese Einstellungen passen noch nicht: ${plural(duplicates.count, "Eintrag ist", "Einträge sind")} doppelt.`,
  not_comparable: "Dieses Feld kann nicht verglichen werden.",
  duplicate_rule_exists: ({ name }) => `Eine Regel heißt schon „${name}“. Wählen Sie einen anderen Namen.`,
  rule_field_missing: ({ rule }) => `Die Regel „${named(rule)}“ vergleicht ein Feld, das es nicht gibt.`,
  retention_date_missing: ({ object }) => `Die Aufbewahrung von „${named(object)}“ wird ab einem Datum gerechnet, das es nicht gibt.`,
  rule_list_missing: ({ rule }) => `Die Regel „${named(rule)}“ ignoriert die Wörter einer Liste, die es nicht gibt.`,
  similar_records: () => "Einige Einträge ähneln diesem: Es wurde nichts gespeichert.",
  list_out_of_reach: ({ name, module }) =>
    module === "base"
      ? `Das Feld „${named(name)}“ verwendet eine Liste des Basismoduls: Kreuzen Sie es unter „Benötigt“ an.`
      : `Das Feld „${named(name)}“ verwendet eine Liste eines anderen Moduls mit dem Schlüssel „${module}“: Kreuzen Sie es unter „Benötigt“ an.`,
  needed_module_missing: ({ name, needed }) =>
    `„${named(name)}“ benötigt ein fehlendes Modul mit dem Schlüssel „${needed}“. Fügen Sie es auch hinzu oder wählen Sie es in der Testumgebung ab.`,

  not_approvable: "Dieses Feld kann nicht von einer anderen Person freigegeben werden.",
  changes_wait: ({ count }) =>
    `${count} ${Number(count) === 1 ? "Änderung dieses Feldes wartet" : "Änderungen dieses Feldes warten"} auf die Freigabe: Geben Sie an, ob angenommen oder aufgehoben wird.`,
  not_author: "Nur die Person, die diese Änderung angefragt hat, kann sie zurückziehen.",
  own_change: "Niemand gibt die eigene Änderung frei.",
  not_approver: "Ihre Rolle erlaubt es nicht, diese Änderung freizugeben.",
  change_decided: "Diese Änderung wartet nicht mehr: Jemand hat bereits geantwortet.",
  own_change_alone: "Sie sind die einzige Person im Unternehmen: Bestätigen Sie, dass Sie Ihre eigene Änderung freigeben.",
  calculated: "Dieses Feld wird berechnet: Es kann nicht von Hand eingegeben werden.",
  not_with_formula: "Diese Einstellung passt nicht zu einem berechneten Feld.",
  formula_not_here: "Nur ein Feld direkt in einem Eintrag oder einer verknüpften Tabelle kann berechnet werden.",
  formula_pieces: "Diese Berechnung ist nicht lesbar. Stellen Sie sie mit den Schaltflächen zusammen.",
  formula_sign_missing: "Zwischen zwei Werten fehlt ein Zeichen.",
  formula_value_missing: "Es fehlt ein Wert.",
  formula_parenthesis: "Eine Klammer ist nicht geöffnet oder nicht geschlossen.",
  formula_too_deep: "Zu viele ineinander verschachtelte Berechnungen.",
  formula_not_numbers: ({ left, right }) => `Nur Zahlen lassen sich addieren, subtrahieren, multiplizieren und dividieren. Hier: ${formulas.kinds[left]} und ${formulas.kinds[right]}.`,
  formula_kind: ({ expected, found }) => `Hier passt nicht: ${formulas.kinds[found]}. Erwartet wird: ${formulas.kinds[expected]}.`,
  formula_result: ({ expected, found }) => `Ergebnis der Berechnung: ${formulas.kinds[found]}. Das Feld erwartet: ${formulas.kinds[expected]}.`,
  formula_guard_personal: "Dieser Guard hängt von der angemeldeten Person ab, das Ergebnis ist aber für alle gleich.",
  formula_chain: ({ max }) => `Diese Berechnung baut auf zu vielen anderen auf. Höchstens ${max} hintereinander sind möglich.`,
  formula_loop: ({ path }) => `Diese Berechnung hängt von sich selbst ab: ${path.map(named).join(" → ")}.`,
  formula_personal: ({ field }) => `Das Feld „${named(field)}“ verrät, wer jemand ist: Es ist nur in Berechnungen des eigenen Eintrags nutzbar.`,
  formula_broken: ({ field, why }) => `Die Berechnung von „${named(field)}“ würde nicht mehr funktionieren: ${why}`,
  number_not_here: "Nur ein Feld direkt in einem Eintrag oder einer verknüpften Tabelle kann eine automatische Nummer erhalten.",
  not_with_number: "Diese Einstellung passt nicht zu einer automatischen Nummer.",
  counter_fixed: "Der Name eines Zählers ändert sich nicht mehr: Regeln verwenden ihn.",
  counter_unknown: ({ counter }) => `Kein Zähler heißt „${counter}“.`,
  counter_used: ({ of }) => `Die Regel von „${named(of)}“ zählt mit diesem Zähler: Korrigieren Sie sie zuerst.`,
  number_rule_wrong: ({ line, detail }) => `Die Regel ist falsch geschrieben${line ? `, Zeile ${line}` : ""}${detail ? `: ${detail}` : "."}`,
  number_rule_failed: ({ of, detail }) => `Die Regel von „${named(of)}“ ergibt für diesen Eintrag keine Nummer${detail ? `: ${detail}` : "."} Ein Administrator muss die Regel korrigieren.`,
  number_given: "Diese Nummer hat das CRM vergeben: Sie ändert sich nicht mehr.",
  number_taken: ({ number, record }) => `„${number}“ gibt es schon${record ? `: ${record.name}` : ""}.`,
  numbers_taken: ({ count, last }) => `${count} Nummern in Folge sind vergeben, bis ${last}. Der Eintrag ist nicht gespeichert. Ein Administrator stellt „Nächste Nummer“ weiter oder korrigiert die Regel, falls sie immer denselben Wert ergibt.`,
  records_numbered: ({ count }) => plural(count, "Eintrag ist schon da und erhält eine Nummer: bitte bestätigen.", "Einträge sind schon da und erhalten eine Nummer: bitte bestätigen."),
  values_replaced: ({ count }) => plural(count, "von Hand eingegebener Wert würde ersetzt: bitte bestätigen.", "von Hand eingegebene Werte würden ersetzt: bitte bestätigen."),
  not_maskable: "Nur ein hinzugefügtes Textfeld mit einem einzigen Wert kann maskiert werden.",
  masked_in_reference: "Ein maskiertes Feld kann nicht in Referenzdaten stehen.",
  unmasking: "Die Werte dieses Feldes werden nicht mehr maskiert: bitte bestätigen.",
  follows_again: ({ consequences }) =>
    `Diese Spezialisierung folgt wieder den Rechten des Eintrags, bitte bestätigen: ${named(consequences)}`,
  mask_typed: "Geben Sie den ganzen Wert ohne die Punkte ein.",
  rule_mismatch: "Diese Regel passt nicht zu diesem Feldtyp.",
  limits_reversed: "Das Maximum ist kleiner als das Minimum: Kein Wert würde angenommen.",
  unknown_norm: "Diese Norm gibt es nicht.",
  norm_exists: ({ name }) => `Die Norm „${name}“ gibt es bereits: Wählen Sie sie aus oder ändern Sie den Namen.`,
  norm_used: "Ein Feld verwendet diese Norm: Sie kann nicht gelöscht werden.",
  pattern_syntax: ({ problem }) => `Die Regel ist falsch geschrieben: ${patternProblems[problem]}`,
  pattern_too_big: "Diese Regel ist zu aufwendig zu prüfen. Schreiben Sie sie einfacher.",
  example_refused: "Das Beispiel entspricht nicht der Regel.",
  off_norm: ({ messages, example }) => `${sentence(named(messages))} Beispiel: ${example}`,
  off_format: (refusal) => offFormat(refusal, formats),
  norm_too_slow: "Dieser Eintrag hat zu viele Werte, um sie auf einmal zu prüfen. Speichern Sie sie in mehreren Schritten.",
  number_out_of_range: ({ min, max }) =>
    min === null
      ? `Höchstens ${number(max!)}.`
      : max === null
        ? `Mindestens ${number(min)}.`
        : `Zwischen ${number(min)} und ${number(max)}.`,
  date_out_of_range: ({ min, max }) =>
    min === null
      ? `Nicht nach ${day(max!)}.`
      : max === null
        ? `Nicht vor ${day(min)}.`
        : `Zwischen ${day(min)} und ${day(max)}.`,

  already_linked: "Dieser Kontakt ist bereits mit dieser Firma verknüpft.",
  already_there: "Dieser Kontakt hat sie bereits.",

  file_too_big: ({ megabytes }) => `Diese Datei ist zu groß: höchstens ${number(megabytes)} MB.`,
  file_too_heavy: "Diese Datei enthält geöffnet zu viele Daten. Teilen Sie sie auf.",
  file_empty: "Diese Datei ist leer: Sie braucht eine Titelzeile und mindestens eine weitere Zeile.",
  file_protected: "Diese Datei ist durch ein Passwort geschützt. Speichern Sie eine Kopie ohne Passwort.",
  file_unreadable: "Diese Datei kann nicht gelesen werden. Speichern Sie sie als .xlsx oder .csv.",
  too_many_rows: ({ max }) => `Diese Datei hat zu viele Zeilen: höchstens ${number(max)}.`,
  too_many_columns: ({ max }) => `Diese Datei hat zu viele Spalten: höchstens ${number(max)}.`,
  cell_too_long: ({ row, max }) => `Eine Zelle der Zeile ${number(row)} ist zu lang: höchstens ${number(max)} Zeichen.`,
  sheet_missing: ({ name, sheets }) => `Diese Datei hat kein Blatt „${name}“. Sie hat: ${list(sheets)}.`,
  no_space_for_file: "Für diese Datei ist nicht mehr genug Speicherplatz vorhanden. Es wurde nichts importiert.",
  import_exists: ({ name }) => `Der Import „${name}“ existiert bereits.`,
  object_not_filled: "Dieses Objekt kann nicht durch einen Import gefüllt werden.",
  object_gone: "Das Objekt, das dieser Import füllt, existiert nicht mehr.",
  required_without_column: ({ fields }) => `Keine Spalte füllt diese Pflichtfelder: ${quotedAll(fields)}.`,
  field_twice: ({ name }) => `Eine andere Spalte geht bereits in „${named(name)}“.`,
  column_twice: ({ name }) => `Die Spalte „${name}“ ist zweimal vorhanden.`,
  fixed_gone: ({ name }) => `Den für „${named(name)}“ gewählten Wert gibt es nicht mehr: Wählen Sie einen anderen.`,
  preset_gone: "Das Preset dieses Imports wurde gelöscht: Wählen Sie ein anderes oder „Kein Preset“.",
  preset_not_offered: "Ihr Profil bietet dieses Preset nicht an: Wählen Sie ein anderes oder „Kein Preset“.",
  preset_value_gone: ({ preset, name }) => `Das Preset „${named(preset)}“ gibt „${named(name)}“ einen Wert, den es nicht mehr gibt: Korrigieren Sie das Preset, wählen Sie ein anderes oder „Kein Preset“.`,
  no_column_used: "Geben Sie für mindestens eine Spalte an, wohin sie gehört.",
  nothing_to_fill: "Es gibt kein Objekt, das Sie füllen können. Ein Import füllt die unter „Module“ erstellten Objekte.",
  found_by_nothing: "Geben Sie an, über welches Feld der Datensatz gefunden wird.",
  never_emptied: "Dieses Feld ist ein Pflichtfeld: Eine leere Zelle kann es nicht leeren.",
  word_without_value: ({ word }) => `„${word}“ geht in einen Wert, der nicht mehr in der Liste steht.`,
  fields_gone: ({ columns }) => `Diese Spalten gehen in ein Feld, das nicht mehr existiert: ${list(columns)}. Prüfen Sie die Einrichtung.`,
  columns_missing: ({ columns }) => `Es wurde nichts importiert: In der Datei fehlt ${list(columns)}.`,
  sender_gone: "Die Person oder die Verbindung, die diese Datei gesendet hat, hat keinen Zugang mehr zum Unternehmen.",
  import_archived: "Dieser Import wurde entfernt.",
  import_running: "Dieser Import verarbeitet noch eine Datei. Warten Sie, bis er fertig ist.",
  trial_running: "Der Probelauf ist noch nicht fertig.",
  import_changed: "Die Einrichtung dieses Imports wurde seitdem geändert. Starten Sie ihn mit der Datei erneut.",
  nothing_to_import: "Diese Datei würde keinen Datensatz erstellen oder ändern.",
  already_imported: "Diese Datei wurde bereits importiert.",
  rows_gone: "Der Inhalt dieser Zeilen wird nicht mehr aufbewahrt.",
  nothing_refused: "Es wurde keine Zeile abgelehnt.",
  not_imported_yet: "Importieren Sie zuerst diese Datei.",
  row_settled: "Diese Zeile wurde gerade von jemandem erledigt. Kehren Sie zur Liste der Ablehnungen zurück.",
  row_emptied: "Der Inhalt dieser Zeile wird nicht mehr aufbewahrt. Senden Sie die Datei erneut, oder geben Sie die Zeile auf.",
  choice_refused: ({ why }) => `Diese Wahl ist nicht möglich. ${why ?? ""}`,
  nothing_to_choose: "Keine Zeile ist mehr zu entscheiden.",
  none_looks_like_only_one: "Keine Zeile ähnelt genau einem aktiven Datensatz: Wählen Sie Zeile für Zeile.",
  choose_first: "Alle anzulegenden oder zu ändernden Datensätze sind noch zu entscheiden: Wählen Sie zuerst für mindestens eine Zeile.",
  confirm_changed: ({ record }) => `Der Datensatz${record ? ` „${record}“` : ""} hat sich seit dieser Datei geändert.`,
  column_not_used: ({ name }) => `Dieser Import liest die Spalte „${name}“ nicht.`,
  masked_column_moved: ({ columns }) => `Der Inhalt dieser Spalte ist maskiert: ${list(columns)}. Sie geht jetzt in ein Feld, das nicht maskiert ist: Nur die Person, die die Datei gesendet hat, kann diese Zeilen erledigen.`,
  not_last_run: "Nur der letzte Durchlauf eines Imports kann rückgängig gemacht werden.",
  already_undone: "Dieser Import wurde bereits rückgängig gemacht.",
  nothing_to_undo: "Dieser Import hat keinen Datensatz erstellt oder geändert.",

  nothing_to_export: "Es gibt nichts zu exportieren.",
  too_many_lines: ({ count, most }) => `${number(count)} Zeilen: Ein Export endet bei ${number(most)}.`,
  export_running: "Ein anderer Export läuft bereits. Warten Sie auf seine Datei.",
  views_read: () => "Verbindungen lesen, was Sie ändern: Es wurde nichts gespeichert.",
  setting_used: ({ used_by }) =>
    `Einstellungen verwenden dies: ${used_by.map(({ labels }) => `„${named(labels)}“`).join(", ")}. Archivieren Sie es, oder ändern Sie diese zuerst.`,
  guard_key_format: "Schlüssel: Kleinbuchstaben ohne Akzente, Ziffern oder Unterstriche.",
  guard_key_taken: ({ key }) => `Der Schlüssel „${key}“ ist bereits vergeben.`,
  guard_exists: ({ name }) => `Der Guard „${name}“ existiert bereits für diese Art von Datensatz.`,
  unknown_guard: "Dieser Guard existiert nicht für diese Art von Datensatz.",
  unknown_record_type: "Diese Art von Datensatz existiert nicht.",
  no_condition: "Fügen Sie mindestens eine Bedingung hinzu.",
  too_many_conditions: ({ max }) => `Höchstens ${number(max)} Bedingungen.`,
  too_many_group_levels: ({ max }) => `Höchstens ${number(max)} Gruppenebenen.`,
  group_in_relation: "Die Bedingungen zu einem verknüpften Objekt bilden eine einzige Gruppe.",
  chained_relations: "Eine Bedingung folgt nur einer Beziehung.",
  unknown_condition_group: ({ key }) => `Keine Gruppe von Bedingungen hat den Schlüssel „${key}“.`,
  unknown_information: ({ key }) => `Die Information „${key}“ existiert nicht.`,
  unknown_relation: ({ key }) => `Die Beziehung „${key}“ existiert nicht.`,
  unsuited_comparison: "Dieser Vergleich passt nicht zu dieser Information.",
  value_needed: "Wählen Sie einen Wert.",
  unsuited_value: "Wert ausfüllen oder korrigieren.",
  unknown_list_value: ({ key }) => `Der Wert „${key}“ existiert nicht in dieser Liste.`,
  no_other_record: "Dieser Guard vergleicht nicht mit einem anderen Datensatz.",
  other_record_needed: "Dieser Guard braucht einen anderen Datensatz, den es hier nicht gibt.",

  element_key_format: "Schlüssel: Kleinbuchstaben ohne Akzente, Ziffern oder Unterstriche.",
  widget_key_taken: ({ key }) => `Der Schlüssel „${key}“ ist bereits vergeben.`,
  unknown_component: ({ key }) => `Die Komponente „${key}“ existiert nicht.`,
  unknown_widget: ({ key }) => `Das Widget „${key}“ existiert nicht.`,
  unknown_place: ({ key }) => `Diese Komponente hat keinen Platz „${key}“.`,
  place_empty: "Dieser Platz muss gefüllt werden.",
  too_many_in_place: ({ max }) => `Höchstens ${number(max)} an diesem Platz.`,
  unsuited_information: "Diese Art von Information passt nicht an diesen Platz.",
  unsuited_calculation: "Diese Berechnung passt nicht zu dieser Information: Eine Summe oder ein Durchschnitt braucht eine Zahl.",
  unsuited_order: "Nach dieser Information kann nicht sortiert werden.",
  unsuited_setting: "Diese Einstellung gibt es für diese Komponente nicht.",
  button_needed: "Wählen Sie, was die Schaltfläche auslöst.",
  button_value_unsuited: "Dieser Wert passt nicht zu diesem Feld des Ereignisses.",
  not_awaited: "Auf diesem Eintrag wartet nichts mehr auf dieses Ereignis: Er ist inzwischen weitergegangen. Laden Sie die Seite neu.",
  button_value_refused: ({ name }) =>
    `„${named(name)}“ hat keinen Wert, den das Ereignis annimmt. Korrigieren Sie den Eintrag, oder fragen Sie, wer diese Schaltfläche eingerichtet hat.`,
  role_not_allowed: "Nur bestimmte Rollen dürfen auf diese Schaltfläche klicken.",
  steps_needed: "Wählen Sie die Schritte.",
  step_count: ({ min, max }) => `${number(min)} bis ${number(max)} Schritte.`,
  object_kept: "Es steht auf einer Seite und behält deshalb sein Objekt.",
  widget_placed: ({ otherwise }) => named(otherwise) || "Es steht auf Seiten. Entfernen Sie es zuerst dort.",
  confirmation_needed: "Das muss zuerst bestätigt werden.",
  path_not_from_central: "Auf dieser Seite geht alles vom angezeigten Eintrag aus.",
  path_start_needed: "Wählen Sie das Objekt, von dem der Weg ausgeht.",
  path_too_long: ({ max }) => `Höchstens ${number(max)} Beziehungen.`,
  path_leads_elsewhere: "Dieser Weg führt nicht zum Objekt des Widgets.",
  single_record_needed: "Dieses Widget zeigt einen einzigen Eintrag, und dieser Weg kann mehrere ergeben.",
  report_is_table: "Diese Seite nimmt nur Berichte auf: Widgets der Form „Tabelle“.",
  too_many_section_levels: ({ max }) => `Höchstens ${number(max)} Abschnittsebenen.`,
  section_inside_itself: ({ key }) => `Der Abschnitt „${key}“ kann nicht in sich selbst liegen.`,
  element_twice: ({ key }) => `Der Schlüssel „${key}“ wird auf dieser Seite zweimal verwendet.`,
  too_many_elements: ({ max }) => `Höchstens ${number(max)} Elemente auf einer Seite.`,
  tabs_or_content: "Ein Abschnitt hat entweder Reiter oder Inhalt, nicht beides.",
  unknown_container: ({ key }) =>
    `Kein Abschnitt und kein Reiter dieser Seite hat den Schlüssel „${key}“.`,
  unsuited_container:
    "Ein Reiter gehört in einen Abschnitt mit Reitern, ein Abschnitt auf die Seite, in einen Reiter oder in einen anderen Abschnitt, und der Rest in einen Abschnitt ohne Reiter.",
  widget_kept_away: ({ otherwise }) => named(otherwise),
  unknown_supplied: ({ key }) => `Kein Modul liefert „${key}“ für diese Seite.`,
  unknown_tab: ({ key }) => `Den Reiter „${key}“ gibt es auf dieser Seite nicht.`,
  unknown_step: ({ key }) => `Den Schritt „${key}“ gibt es nicht.`,
  no_central_record: "Diese Seite zeigt keinen Eintrag: Ein Guard hat hier nichts zu prüfen.",
  page_key_taken: ({ key, name }) =>
    `Der Schlüssel „${key}“ gehört bereits zur Seite „${named(name)}“. Ändern Sie den englischen Namen.`,
  page_exists: ({ name }) => `Eine Seite dieses Moduls heißt bereits „${name}“: Wählen Sie einen anderen Namen.`,
  unknown_menu_entry: "Diesen Eintrag gibt es im Menü nicht mehr. Wählen Sie einen anderen.",
  menu_one_level: "Das Menü hat nur eine Ebene unter der ersten: Wählen Sie einen Eintrag der ersten Ebene.",
  unknown_page: () => "Diese Seite gibt es nicht mehr. Wählen Sie eine andere.",
  page_lacks_object: ({ name }) => `Die Seite „${named(name)}“ zeigt eine Liste von Einträgen, die es hier nicht gibt.`,
  widget_out_of_reach: ({ module }) =>
    module === "base"
      ? "Ein Widget verwendet das Basismodul: Kreuzen Sie es unter „Benötigt“ an."
      : `Ein Widget verwendet ein anderes Modul mit dem Schlüssel „${module}“: Kreuzen Sie es unter „Benötigt“ an.`,
  form_out_of_reach: ({ by, module }) =>
    module === "base"
      ? `Das Modul mit dem Schlüssel „${by}“ benötigt laut Angabe das Basismodul nicht: Kreuzen Sie es dort unter „Benötigt“ an oder wählen Sie eine andere Form.`
      : `Diese Form gehört zum Modul mit dem Schlüssel „${module}“: Kreuzen Sie es unter „Benötigt“ beim Modul mit dem Schlüssel „${by}“ an oder wählen Sie eine andere Form.`,
  layout_format: ({ detail }) => `Dieser Teil der Seite ist falsch geschrieben: ${detail}`,
  layout_changed: ({ by }) => `${by ?? "Jemand"} hat diese Seite inzwischen geändert. Laden Sie sie neu.`,
  widget_changed: ({ by }) => `${by ?? "Jemand"} hat inzwischen ein Widget dieser Seite geändert. Laden Sie sie neu.`,

  code_syntax: ({ line, message }) => `Zeile ${number(line)}: Dieser Code ist nicht lesbar (${message}).`,
  code_unknown_place: ({ line, place, places }) =>
    `Zeile ${number(line)}: ${forms.unknownPlace(place, places)}`,
  code_import_unknown: ({ line, name }) => `Zeile ${number(line)}: „${name}“ ist keine Datei dieser Form. Fügen Sie sie daneben hinzu: Nichts kommt aus dem Internet.`,
  code_import_computed: ({ line }) => `Zeile ${number(line)}: Ein import nennt den Dateinamen in Anführungszeichen.`,
  code_circle: ({ line, name }) => `Zeile ${number(line)}: „${name}“ und diese Datei importieren sich gegenseitig.`,
  code_draws_nothing: "Der Code gibt „widget“ keine Zeichnung.",
  file_name: ({ name }) => `Dieser Dateiname geht nicht: „${name}“. Buchstaben ohne Akzente, Ziffern, und .ts, .js oder .mjs am Ende.`,
  too_many_files: ({ max }) => `Höchstens ${number(max)} Dateien für eine Form.`,
  code_too_long: ({ max }) => `Der Code überschreitet die Grenze: ${number(max / 1_048_576)} MB für alle Dateien.`,
  form_key_taken: ({ key }) => `Der Schlüssel „${key}“ gehört schon zu einer anderen Form dieses Moduls.`,
  form_changed: ({ by }) => `${by ?? "Jemand"} hat diese Form inzwischen geändert. Laden Sie sie neu.`,
  places_used: ({ widgets }) =>
    `Widgets sind betroffen: ${enumeration(widgets.map(({ labels }) => `„${named(labels)}“`))}.`,
  action_refused: ({ action }) => `Diese Form darf das nicht tun: ${named(action)}.`,
  code_not_accepted: ({ name }) => `Der Code von „${named(name)}“ ist nicht angenommen oder hat sich gerade geändert. Lesen Sie ihn noch einmal.`,
  code_stopped: "Dieses Widget ist angehalten: Sein Code hat sich geändert, seit er angenommen wurde. Benachrichtigen Sie einen Administrator.",

  address_unreadable: "Das ist keine Webadresse.",
  address_not_public: "Diese Adresse führt in ein privates Netz oder existiert nicht. Das CRM ruft nur öffentliche Websites auf.",
  body_not_written: ({ media }) => `Diese Methode erwartet einen Inhalt vom Typ „${media}“, den das CRM nicht schreiben kann.`,
  access_not_known: ({ name }) => `Diese Methode verlangt einen Zugang, den das CRM nicht geben kann: ${name}.`,
  external_contract_unknown: "Diesen externen Vertrag gibt es nicht oder nicht mehr.",
  external_method_unknown: "Der Vertrag hat diese Methode nicht oder nicht mehr.",
  part_out_of_reach: ({ module }) =>
    `Dieses Element gehört zu ${module === "base" ? "dem Basismodul" : `dem Modul mit dem Schlüssel „${module}“`}, das unter „Benötigt“ nicht angehakt ist.`,
  input_taken: ({ key }) => `Der Datensatz hat schon ein Feld „${key}“. Ändern Sie den englischen Namen.`,
  service_script_wrong: ({ line, column }) => `Fehlerhaftes Skript${line === null ? "" : `: Fehler in Zeile ${number(line)}${column === null ? "" : `, Spalte ${number(column)}`}`}.`,
  service_key_taken: ({ key }) => `Der Schlüssel „${key}“ gehört schon einem anderen Dienst dieses Moduls.`,
  part_key_twice: ({ key }) => `Der Schlüssel „${key}“ wird zweimal verwendet. Ändern Sie den englischen Namen.`,
  too_many_parts: ({ max }) => `Höchstens ${number(max)}.`,
  unknown_input: ({ key }) => `Der Dienst bekommt kein „${key}“.`,
  unknown_output: ({ key }) => `Der Dienst behält kein „${key}“.`,
  unknown_service: "Diesen Dienst gibt es nicht mehr.",
  context_missing: "Wählen Sie zuerst, womit der Dienst arbeitet.",
  context_unknown: "Das, womit der Dienst arbeitet, gibt es nicht oder nicht mehr.",
  service_changed: "Jemand hat diesen Dienst gerade geändert",
  service_in_use: ({ used_by }) => `Dieser Dienst wird verwendet: ${uses(used_by)}.`,
  service_needed: ({ used_by }) => `Dieser Dienst könnte Folgendes nicht mehr ausfüllen: ${uses(used_by)}.`,
  service_unsuited: "Um eine Tabelle auszufüllen, liest ein Dienst nur und bekommt einen einzigen Text.",
  service_out_of_reach: ({ by, module }) =>
    module === "base"
      ? `Das Modul mit dem Schlüssel „${by}“ hat das Basismodul unter „Benötigt“ nicht angehakt.`
      : `Das Modul mit dem Schlüssel „${by}“ hat das mit dem Schlüssel „${module}“ unter „Benötigt“ nicht angehakt.`,
  unknown_fill_target: "Ein Dienst kann diese Tabelle nicht ausfüllen.",
  field_filled_twice: "Dieses Feld erhält schon etwas.",
  storage_secret_unreadable: "Das CRM kann das Geheimnis dieses Speichers nicht mehr lesen: Sein Schlüssel CRM_SECRET_KEY hat sich geändert. Setzen Sie den früheren Schlüssel wieder ein, oder geben Sie das Geheimnis unten neu ein.",
  storage_unexpected: "Auf der Maschine des CRM ist ein Fehler aufgetreten. Die Einzelheiten stehen im Serverprotokoll.",
  service_silent: "Der Dienst antwortet nicht oder zu langsam.",
  service_not_public: "Die Adresse des Dienstes führt nicht mehr zu einer öffentlichen Website.",
  service_key_missing: "Der Zugangsschlüssel fehlt in dieser Umgebung.",
  service_site_to_approve: ({ site }) => `Die Website ${site} ist noch nicht freigegeben: Es wurde nichts gesendet.`,
  service_key_refused: "Der Dienst lehnt den Zugangsschlüssel ab.",
  service_refuses: ({ status }) => `Der Dienst lehnt die Anfrage ab (Code ${status}).`,
  service_too_large: "Der Dienst sendet eine zu große Antwort.",
  service_unreadable: "Der Dienst sendet eine Antwort, die diese Einstellungen nicht lesen können.",
  service_script: ({ script, why, line, column }) => {
    const which = { parameters: "der Parameter", body: "des Inhalts", keep: "für das, was bleibt," }[script];
    const at = line === null ? "" : ` (Zeile ${number(line)}${column === null ? "" : `, Spalte ${number(column)}`})`;
    if (why === "data") return `Das Skript ${which} funktioniert mit diesen Informationen nicht${at}.`;
    if (why === "too_heavy") return `Das Skript ${which} braucht zu viel Zeit oder Platz${at}.`;
    return `Das Skript ${which} ist fehlerhaft${at}.`;
  },
  service_unfit: ({ faults }) => {
    if (faults.length === 0) return "Das CRM konnte das, was gesendet wird, nicht mit dem Vertrag vergleichen. Nichts wurde gesendet.";
    const told = {
      missing: (field: string) => `„${field}“ ist Pflicht, und das Skript gibt es nicht an.`,
      type: (field: string) => `„${field}“ hat nicht den erwarteten Typ.`,
      unknown: (field: string) => `„${field}“ gibt es im Vertrag nicht.`,
      value: (field: string) => `„${field}“ hat einen Wert, den der Vertrag nicht zulässt.`,
    };
    return faults.map(({ field, wrong }) => told[wrong](field || "Inhalt")).join(" ");
  },
  service_method_gone: ({ method }) => `Der Vertrag hat die Methode „${method}“ nicht mehr. Nichts wurde gesendet.`,
  service_too_many_calls: "Zu viele Aufrufe von Diensten in kurzer Zeit. Warten Sie eine Minute.",
  rust_refused: ({ message }) => `„${named(message)}“`,
  rust_crashed: "Der Dienst ist mitten in der Berechnung stehen geblieben. Es wurde nichts gespeichert.",
  rust_too_long: ({ seconds }) => `Der Dienst hat länger als ${number(seconds)} Sekunden gebraucht: Er wurde angehalten.`,
  rust_too_much_memory: ({ mebibytes }) => `Der Dienst hat mehr als ${number(mebibytes)} MB Speicher gebraucht: Er wurde angehalten.`,
  rust_answer_wrong: ({ field }) =>
    field ? `Der Dienst hat „${named(field)}“ nicht wie angekündigt geliefert. Sagen Sie seinem Entwickler Bescheid.` : "Der Dienst hat nicht wie angekündigt geantwortet. Sagen Sie seinem Entwickler Bescheid.",
  rust_values_too_big: "Die Werte für den Dienst sind zu lang.",
  rust_file_missing: "Die Datei dieses Dienstes fehlt in diesem CRM. Wählen Sie seine Version noch einmal, um sie zurückzuholen.",
  rust_file_asks: ({ what }) => `Diese Datei will ihre Box verlassen (${what.join(", ")}). Ein Dienst des CRM rechnet nur.`,
  rust_service_to_choose: ({ services }) => `Dieses Paket enthält mehrere Dienste: ${services.join(", ")}. Wählen Sie einen.`,
  rust_service_gone: ({ service }) => `Diese Version hat den Dienst „${service}“ nicht mehr.`,
  rust_change_used: ({ used_by }) => `Diese Version entfernt, was ${uses(used_by)} verwendet. Entfernen Sie es zuerst dort.`,

  automation_key_taken: ({ key, name }) =>
    `Der Schlüssel „${key}“ gehört bereits zur Automatisierung „${named(name)}“ dieses Moduls.`,
  automation_exists: ({ name }) => `Dieses Modul hat schon eine Automatisierung „${name}“.`,
  automation_changed: ({ by }) => `${by ?? "Jemand"} hat diese Automatisierung gerade geändert`,
  box_missing: "Fügen Sie mindestens ein Kästchen hinzu.",
  box_key_taken: ({ key }) => `Der Schlüssel „${key}“ gehört bereits zu einem anderen Kästchen.`,
  arrow_twice: "Zu diesem Zeitpunkt geht schon ein Pfeil von diesem Kästchen ab.",
  no_such_box: "Wählen Sie das Kästchen, zu dem es weitergeht.",
  box_out_of_reach: () => "Kein Pfeil führt zu diesem Kästchen. Verbinden Sie es mit einem anderen, oder löschen Sie es.",
  return_without_limit: "Dieser Pfeil führt zurück. Wählen Sie, wie oft höchstens und wie es danach weitergeht.",
  exit_returns: "Das führt endlos wieder zurück. Wählen Sie ein Kästchen, das nicht zurückführt.",
  box_done_after: ({ rank }) => `Dieser Wert kommt aus Kästchen ${rank}, das immer nach diesem ausgeführt wird.`,

  // Each rule tells it in the words of the company.
  refused_by_rules: ({ rules }) => rules.map(({ message }) => named(message)).join(" "),
  refusal_rule_exists: ({ name }) => `Eine Regel heißt schon „${name}“. Wählen Sie einen anderen Namen.`,
  unknown_refused_action: "Diese Art von Eintrag hat diese Aktion nicht oder nicht mehr.",
  unknown_refused_field: "Diese Art von Eintrag hat dieses Feld nicht oder nicht mehr.",
  refusal_guard_missing: ({ name }) => `Die Regel „${named(name)}“ nutzt einen Guard, den es nicht gibt.`,
  relation_type_exists: ({ name }) => `Dieses Modul hat zwischen diesen Objekten schon einen Beziehungstyp „${name}“.`,
  relation_type_used: "Einträge sind oder waren mit diesem Typ verbunden. Archivieren Sie ihn stattdessen.",
  relation_objects_fixed: "Einträge sind oder waren mit diesem Typ verbunden: Seine Objekte ändern sich nicht mehr.",
  relation_type_archived: "Dieser Beziehungstyp ist archiviert: Es kommen keine mehr hinzu.",
  several_relations: ({ count }) =>
    `Nicht möglich: ${plural(count, "Eintrag hat", "Einträge haben")} mehrere.`,
  relation_out_of_reach: ({ module }) =>
    `Dieser Beziehungstyp nutzt ein Objekt des Moduls „${module}“, das sein Modul unter „Benötigt“ nicht angekreuzt hat.`,
  relation_guard_missing: ({ name }) =>
    `Der Beziehungstyp „${named(name)}“ nutzt einen Guard, den es nicht gibt.`,
  middle_not_own: "Nur ein Objekt eines Moduls kann in der Mitte sein.",
  nothing_in_the_middle: "Dieser Beziehungstyp hat kein Objekt in der Mitte.",
  relation_off_guard: ({ guard }) => `Dieser Eintrag erfüllt „${named(guard)}“ nicht.`,
  already_related: "Dieser Eintrag hat schon die einzige Beziehung dieses Typs, die er haben kann.",
  other_already_related: "Der andere Eintrag hat schon die einzige Beziehung dieses Typs, die er haben kann.",
  same_relation: "Diese beiden Einträge sind schon so verbunden.",
  related_to_itself: "Ein Eintrag wird nicht mit sich selbst verbunden.",
  related_record_archived: "Einer der beiden Einträge ist archiviert: Die Beziehung ändert sich nicht mehr.",
  workflow_key_taken: ({ key, name }) =>
    `Der Schlüssel „${key}“ gehört bereits zum Workflow „${named(name)}“ dieses Moduls.`,
  workflow_exists: ({ name }) => `Dieses Modul hat schon einen Workflow „${name}“.`,
  date_rule_changed: ({ by }) => `${by ?? "Jemand"} hat dieses Datum gerade geändert. Laden Sie die Seite neu.`,
  unknown_date: "Dieses Datumsfeld gibt es für diese Art von Datensatz nicht oder nicht mehr.",
  invalid_time: "Geben Sie eine Uhrzeit ein, zum Beispiel 08:00.",
  no_address_there: "Keine Firma ist auf diese Weise mit dieser Art von Datensatz verknüpft.",
  date_out_of_reach: ({ module }) =>
    `Dieses Modul gibt nicht an, dass es das Modul „${module}“ benötigt, das diese Datensätze mitbringt.`,
  unknown_event_field: "Das Ereignis hat dieses Feld nicht.",
  date_value_unsuited: "Diese Information passt nicht zu diesem Feld des Ereignisses.",
  unknown_timezone: "Diese Zeitzone gibt es nicht.",
  workflow_changed: ({ by }) => `${by ?? "Jemand"} hat diesen Workflow gerade geändert`,
  start_missing: "Fügen Sie mindestens einen Start hinzu.",
  step_missing: "Fügen Sie mindestens einen Schritt hinzu.",
  step_key_taken: ({ key }) => `Der Schlüssel „${key}“ gehört bereits zu einem anderen Schritt.`,
  first_step: "Der Workflow beginnt hier: Dieser Schritt lässt sich nicht löschen.",
  unknown_line: ({ key }) =>
    `Nichts hat hier den Schlüssel „${key}“. Verwenden Sie einen gelesenen Schlüssel, oder lassen Sie ihn leer, um etwas hinzuzufügen.`,
  trigger_missing: "Wählen Sie, was zu diesem Schritt führt.",
  condition_missing: "Wählen Sie einen Guard: Ohne ihn würden die folgenden Fälle nie geprüft.",
  button_of_page: "Eine Schaltfläche wird nicht mehr in einem Workflow eingestellt: Setzen Sie ein Widget „Schaltfläche“, das das erwartete Ereignis auslöst, auf die Seite.",
  no_such_step: "Wählen Sie den Schritt, zu dem es weitergeht.",
  step_out_of_reach: ({ name }) => `Nichts führt je zum Schritt „${named(name)}“.`,
  change_of_nothing: "Nur eine Änderung des Datensatzes selbst kann ein Feld angeben.",
  same_value: "Wählen Sie einen anderen Wert: Es würde sich nichts ändern.",
  unknown_event: "Dieses Ereignis gibt es für dieses Objekt nicht. Wählen Sie ein anderes.",
  asked_twice: "Die Schaltfläche fragt dieses Feld bereits ab.",
  unknown_field: "Dieses Objekt hat dieses Feld nicht. Vielleicht wurde es gelöscht.",
  workflow_out_of_reach: ({ module }) =>
    module === "base"
      ? "Dieses Modul hat das Basismodul unter „Benötigt“ nicht angekreuzt."
      : `Dieses Modul hat das Modul mit dem Schlüssel „${module}“ unter „Benötigt“ nicht angekreuzt.`,
  step_changed: ({ step }) =>
    step
      ? `Der Eintrag hat inzwischen den Schritt gewechselt. Er steht jetzt beim Schritt „${named(step)}“.`
      : "Der Eintrag hat inzwischen den Schritt gewechselt. Hier sehen Sie, wo er steht.",
  condition_unmet: ({ otherwise }) =>
    otherwise ? sentence(named(otherwise)) : "Kein Fall ist erfüllt: Der Eintrag bleibt bei seinem Schritt.",
  record_not_counted: "Dieser Workflow wartet auf keinen Eintrag dieses Objekts.",
  records_to_settle: () => "Sehen Sie zuerst, was aus den Einträgen wird, und wählen Sie.",
  nothing_to_force: "Die Bedingung ist erfüllt: Es gibt nichts zu erzwingen.",
  newer_version: ({ version }) => `Dieser Workflow ist inzwischen bei Version ${version}. Prüfen Sie den neuen Schritt und versuchen Sie es erneut.`,
  latest_version: "Dieser Eintrag folgt bereits der neuesten Version.",
  followed_archived: "Dieser Eintrag ist archiviert: Er geht nicht mehr weiter. Stellen Sie ihn zuerst wieder her.",
  action_key_taken: ({ key }) => `Der Schlüssel „${key}“ gehört bereits zu einer anderen Aktion.`,
  service_changed_since: ({ name }) => `„${named(name)}“ passt nicht mehr zu einem Dienst in Rust, den es aufruft: Ein Wert fehlt, oder es liest ein Ergebnis, das der Dienst nicht mehr liefert.`,
  made_after: ({ step, moment, rank }) => {
    const where = workflows.momentOf[moment](named(step));
    return `Dieser Wert kommt aus Aktion ${rank} ${where}, die nach dieser ausgeführt wird. Setzen Sie sie davor.`;
  },
  after_expiration: "Der Schritt läuft vorher ab: Geben Sie eine kürzere Frist an oder entfernen Sie diese Aktion.",
  normal_after_expiration: "Der Schritt läuft vorher ab: Geben Sie eine kürzere normale Dauer an.",
  never_late: "Der Workflow endet in diesem Schritt: Dort ist kein Eintrag je verspätet.",
  nothing_later: "Dieser Schritt beendet den Workflow: Später kann dort nichts mehr geschehen. Entfernen Sie diese Aktion oder fügen Sie etwas hinzu, das beim Schritt geschehen kann.",
  unknown_source: "Dieser Wert kommt von etwas, das es hier nicht gibt. Wählen Sie einen anderen.",
  unsuited_source: "Diese Quelle passt nicht zu diesem Feld.",
  unsuited_look: "Diese Darstellung passt nicht zu dieser Information.",
  follows_several: ({ link, instead }) =>
    `„${named(link)}“ kann zu mehreren Einträgen führen: Es wäre unklar, welchem gefolgt werden soll. ` +
    (instead.length > 0
      ? `Wählen Sie stattdessen ${enumeration(instead.map((one) => `„${named(one)}“`))}, das zu einem einzigen führt.`
      : "Fügen Sie dieser Art von Eintrag ein Feld „Verknüpfung“ zu einem einzigen Eintrag hinzu und wählen Sie es dann."),
  follows_another: "Diese Verknüpfung führt zu einer anderen Art von Eintrag als der, dem gefolgt werden soll.",
  not_single: ({ name }) => `Zwei Einträge können denselben Wert in „${named(name)}“ haben: Es wäre unklar, welcher weitergehen soll.`,
  unlike_fields: "Diese beiden Felder sind nicht vom selben Typ.",
  no_fixed_record: "Eine Einstellung nennt nie einen bestimmten Eintrag oder eine bestimmte Person. Wählen Sie, woher der Wert kommt.",
  nobody_there:
    "Dieses Feld erhält die Person, die den Schritt ausführt. Niemand hat es getan, und dieses Feld ist ein Pflichtfeld.",
  nobody_free: "Im Team ist niemand frei, und dieses Feld ist ein Pflichtfeld.",
  too_many_days: ({ max }) => `Höchstens ${number(max)} Tage.`,
  action_failed: (details) =>
    actionFailed(details, {
      passage: (step) => `Der Übergang zu „${step}“ war nicht möglich.`,
      notMade: (object, name) =>
        name ? `Der Eintrag „${name}“ (${object}) wurde nicht erstellt.` : `Der Eintrag (${object}) wurde nicht erstellt.`,
      failed: (rank, service) => `Aktion ${rank}, „${service}“, ist fehlgeschlagen.`,
      field: (field, why) => `Feld „${field}“: ${why}`,
      nothingKept: "Es wurde nichts gespeichert.",
    }),
  webhook_name_taken: "Ein Webhook-Dienst hat bereits diesen Namen.",
  contract_address: "Geben Sie eine vollständige Webadresse ein, die mit https:// beginnt, ohne Passwort.",
  contract_not_public: "Diese Adresse führt zu keiner öffentlichen Website.",
  contract_silent: "Die Website antwortet unter dieser Adresse nicht oder zu langsam.",
  contract_refused: ({ status }) =>
    status === 404 ? "Unter dieser Adresse ist nichts." : `Die Website gibt den Vertrag nicht heraus (Code ${status}).`,
  contract_too_large: ({ max }) => `Dieser Vertrag ist zu groß: höchstens ${number(max / 1_048_576)} MB.`,
  contract_unreadable: ({ line, column }) =>
    line === null
      ? "Dieser Vertrag ist nicht lesbar: Er ist weder JSON noch YAML."
      : `Dieser Vertrag ist nicht lesbar: Fehler in Zeile ${number(line)}${column === null ? "" : `, Spalte ${number(column)}`}.`,
  contract_too_complex: "Dieser Vertrag ist zu komplex, um gelesen zu werden.",
  contract_version: ({ found }) =>
    found === null
      ? "Das ist kein OpenAPI-Vertrag. Nötig ist ein OpenAPI-3.1-Vertrag."
      : `Dieser Vertrag hat die Version ${found}. Nötig ist ein OpenAPI-3.1-Vertrag.`,
  contract_without_webhook: "Dieser Vertrag beschreibt keinen Webhook.",
  calls_version: ({ found }) =>
    found === null
      ? "Das ist kein OpenAPI-Vertrag. Nötig ist ein OpenAPI-3.0- oder 3.1-Vertrag."
      : `Dieser Vertrag hat die Version ${found}. Nötig ist ein OpenAPI-3.0- oder 3.1-Vertrag.`,
  contract_without_method: "Das ist kein brauchbarer OpenAPI-Vertrag: Er beschreibt keine Methode zum Aufrufen.",
  contract_without_site: "Dieser Vertrag nennt keine Website, die das CRM aufrufen kann. Nötig ist eine vollständige Adresse mit https.",
  script_object_unknown: ({ object }) => `Das Skript liest einen Datensatz des Objekts „${object}“, das es nicht gibt.`,
  script_object_out_of_reach: ({ object, module }) =>
    `Das Skript liest einen Datensatz des Objekts „${object}“, aber dieses Modul hat ${module === "base" ? "das Basismodul" : `das mit dem Schlüssel „${module}“`} unter „Benötigt“ nicht angehakt.`,
  category_exists: ({ name }) => `Es gibt bereits eine Kategorie namens „${name}“.`,
  unknown_category: "Diese Kategorie gibt es nicht mehr. Wählen Sie eine andere.",
  external_contract_name_taken: "Ein Vertrag mit diesem Namen ist bereits in diesem Modul.",
  external_contract_changed: "Jemand hat diesen Vertrag inzwischen gespeichert.",
  site_unknown: "Wählen Sie eine der Websites des Vertrags.",
  site_to_choose: ({ sites }) => `Geben Sie an, welche dieser Websites aufgerufen wird: ${sites.join(", ")}.`,
  contract_part_missing: ({ part }) => `Dieser Vertrag verweist auf einen Teil, der nicht zu finden ist: ${part}.`,
  contract_too_scattered: ({ max }) => `Dieser Vertrag verweist auf zu viele Dateien: höchstens ${number(max)}.`,
  unknown_contract: "Dieser Vertrag ist nicht mehr in „Eingehende Verträge“.",
  unknown_method: ({ name }) => `Der Vertrag hat keine Methode „${name}“.`,
  identifier_script: ({ method, line, column }) =>
    `Die Kennung von ${method} hat einen fehlerhaften Ausdruck${line === null ? "" : `: Fehler in Zeile ${number(line)}${column === null ? "" : `, Spalte ${number(column)}`}`}.`,
  identifier_changes: ({ method }) =>
    `Die Kennung von ${method} würde sich mit jeder Nachricht ändern: Sie liest die Uhrzeit, einen Zufallswert oder ein Feld, das jede Nachricht für sich hat.`,
  unknown_model: "Eine DSGVO-Markierung betrifft eine Eigenschaft, die der Vertrag nicht hat.",
  contract_not_read: "Lesen Sie zuerst den Vertrag dieser Adresse.",
  contract_name_taken: "Ein Vertrag mit diesem Namen ist bereits in „Eingehende Verträge“.",
  contract_used: ({ used_by }) => `Dieser Vertrag wird verwendet von ${uses(used_by)}.`,
  webhook_method_used: ({ method, used_by }) => `Die Methode ${method} wird von ${uses(used_by)} verwendet. Entfernen Sie sie zuerst dort.`,
  transaction_exists: ({ module }) => `Diese Methode hat bereits eine Transaktion${module ? ` im Modul „${named(module)}“` : ""}.`,
  transaction_changed: ({ by }) => `${by ?? "Jemand"} hat diese Transaktion gerade geändert. Laden Sie die Seite neu.`,
  transaction_method: "Kein Dienst gibt diese Methode frei.",
  transaction_without_step: "Fügen Sie mindestens einen Schritt hinzu.",
  transaction_too_long: ({ max }) => `Zu viele Schritte: höchstens ${number(max)}.`,
  transaction_table: "Wählen Sie eine Tabelle dieses Moduls.",
  transaction_parent: ({ object }) => `Davor muss ein Schritt den Datensatz „${named(object)}“ speichern.`,
  transaction_message: "Dieser Text ist keine Nachricht: Nötig ist ein JSON-Objekt in geschweiften Klammern.",
  transaction_message_too_large: ({ max }) => `Diese Nachricht ist zu groß: höchstens ${number(max / 1_048_576)} MB.`,
  transaction_message_other: ({ method }) => `Diese Nachricht gehört zu einer anderen Methode: „${method}“.`,
  transaction_missing: "Fehlen können nur die Zeilen einer verknüpften Tabelle: Wählen Sie eine solche, oder behalten Sie sie.",
  transaction_key: "Dieses Feld kann kein Schlüssel sein. Wählen Sie ein noch vorhandenes Feld mit einem einzigen Wert.",
  transaction_script: ({ line, column }) => `Das Skript ist fehlerhaft${line === null ? "" : `: Fehler in Zeile ${number(line)}${column === null ? "" : `, Spalte ${number(column)}`}`}.`,
  transaction_reads: ({ name }) => `Das Skript liest „${name}“, das es hier nicht gibt. Es kann event und die vorherigen Schritte lesen.`,
  webhook_service_used: ({ used_by }) => `Dieser Dienst wird verwendet von ${uses(used_by)}. Entfernen Sie ihn zuerst dort.`,
  webhook_versions_full: ({ max }) => `Ein Dienst hat höchstens ${number(max)} Versionen. Löschen Sie zuerst die älteste.`,
  webhook_last_version: "Das ist die einzige Version dieses Dienstes. Löschen Sie stattdessen den Dienst.",
  webhook_sender_missing: ({ methods }) => `Der Schlüssel der Transaktion dieser Methoden sagt nicht, wer sendet: ${list(methods)}. Geben Sie an, ob der Absender hinzugefügt werden soll.`,
  webhook_same_contract: "Dieser Vertrag ist derselbe wie der der aktuellen Version.",
  transactions_to_review: ({ transactions }) => `Transaktionen, die vor dem Abschluss zu überarbeiten sind: ${uses(transactions)}.`,
  webhook_service_changed: "Jemand hat diesen Dienst gerade geändert. Laden Sie die Seite neu.",
  sender_format: ({ max }) =>
    `Dieser Schlüssel kann Kleinbuchstaben ohne Akzente, Ziffern und Bindestriche haben: höchstens ${number(max)} Zeichen.`,
  sender_taken: "Ein anderer Dienst hat diesen Absender oder hatte ihn. Wählen Sie einen anderen.",
  retention_days: ({ min, max }) => `Zwischen ${number(min)} und ${number(max)} Tagen. Eine Nachricht wird nie für immer aufbewahrt.`,
  retention_too_long: ({ max }) => `Höchstens ${plural(max, "Tag", "Tage")}: Das ist die Grenze des Unternehmens.`,
  retention_too_long_for: ({ service, max }) => `Der Dienst ${service} bewahrt seine Nachrichten länger auf als die Grenze des Unternehmens, ${plural(max, "Tag", "Tage")}.`,
  retention_confirm: ({ messages: { count } }) => `Diese Änderung betrifft ${plural(count, "bereits empfangene Nachricht", "bereits empfangene Nachrichten")}.`,
  retention_above: ({ services }) => `Diese Dienste bewahren ihre Nachrichten länger auf: ${services.map(({ name }) => name).join(", ")}.`,
  header_format: "Das ist kein Headername: Buchstaben, Ziffern und Bindestriche, ohne Leerzeichen.",
  secret_too_short: ({ min }) => `Zu kurz: mindestens ${number(min)} Zeichen.`,
  only_in_automations: "Nur eine Automatisierung kann warten. Verwenden Sie in einem Workflow die Frist eines Pfeils.",
  unknown_automation: "Diese Automatisierung gibt es nicht mehr. Wählen Sie eine andere.",
  automation_loop: ({ automation, with: others }) =>
    others.length > 0
      ? `Die Automatisierung „${named(automation)}“ und ${enumeration(others.map((one) => `„${named(one)}“`))} starten sich endlos gegenseitig: Sie wurde angehalten, bevor sie erneut startet. Fügen Sie dem Start einer von ihnen eine Bedingung hinzu.`
      : `Die Automatisierung „${named(automation)}“ startet sich endlos selbst: Sie wurde angehalten, bevor sie erneut startet. Fügen Sie ihrem Start eine Bedingung hinzu.`,
  box_failed: ({ service, on, why }) =>
    [
      `„${named(service)}“ ist fehlgeschlagen.`,
      on ? `Feld „${named(on)}“: ${why}` : why,
      "Für diesen Fall ist nichts vorgesehen: Die Automatisierung hat dort angehalten.",
    ].join(" "),
  service_result_unknown: "Das CRM wurde angehalten oder erhielt während des Aufrufs keine Antwort: Ob der Dienst gehandelt hat, ist unbekannt. Prüfen Sie es beim Dienst.",
  run_ended: "Diese Automatisierung läuft nicht mehr.",
  several_records: "Mehrere Einträge passen. Es wurde nichts geschrieben.",
  run_archived: "Der Eintrag ist archiviert: Die Automatisierung wurde gestoppt.",
  workflow_loop: ({ to, with: others = [] }) =>
    others.length > 0
      ? `Dieser Workflow und ${enumeration(others.map((one) => `„${named(one)}“`))} starten sich endlos gegenseitig: Er wurde angehalten, bevor er zum Schritt „${named(to)}“ zurückkehrt. Fügen Sie dem Start oder den Aktionen eines von ihnen eine Bedingung hinzu.`
      : `Der Workflow startet sich endlos selbst: Er wurde angehalten, bevor er zum Schritt „${named(to)}“ zurückkehrt. Fügen Sie seinem Start oder seinen Aktionen eine Bedingung hinzu.`,

  preset_exists: ({ name }) => `Das Preset „${name}“ gibt es für dieses Objekt schon.`,
  unknown_preset_object: "Für dieses Objekt kann es keine Presets geben.",
  unknown_preset: "Dieses Preset gibt es nicht mehr. Laden Sie die Seite neu.",
  unsuited_preset_source: "Diese Quelle passt nicht zu diesem Feld.",
  several_default_presets: "Nur ein Standard-Preset pro Objekt.",

  // The public forms.
  public_form_changed: ({ by }) => `${by ?? "Jemand"} hat dieses Formular inzwischen geändert. Laden Sie die Seite neu.`,
  public_form_key_taken: ({ key }) => `Ein anderes Formular hat bereits den Schlüssel „${key}“. Ändern Sie seinen englischen Namen.`,
  records_out_of_reach: () => "Dieses Modul gibt nicht an, dass es das Modul dieser Datensätze benötigt.",
  field_not_asked: "Dieses Feld gibt es nicht, oder es kann nicht bei Besuchern abgefragt werden.",
  field_repeated: "Dieses Feld wird bereits abgefragt oder automatisch ausgefüllt.",
  nothing_asked: "Ein Formular stellt mindestens eine Frage.",
  unknown_duplicate_rule: "Diese Datensätze haben diese exakte Dublettenregel nicht.",
  site_format: "Adresse einer Website ohne Seite erwartet: https://www.example.com",
  page_format: "Adresse einer Seite erwartet: https://www.example.com/danke",
};

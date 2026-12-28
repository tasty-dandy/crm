import { tableName } from "../names.ts";
import { type FailureTexts, number, type PermissionTexts, plural, type ReasonTexts } from "../words.ts";

export const failures: FailureTexts = {
  unreachable: "Der Server antwortet nicht. Prüfen Sie Ihre Verbindung und versuchen Sie es erneut.",
  unreadable: "Der Server antwortet nicht richtig. Versuchen Sie es gleich noch einmal.",
  internal: "Auf dem Server ist ein Problem aufgetreten. Versuchen Sie es gleich noch einmal.",
  unavailable: "Dieses Unternehmen ist derzeit nicht verfügbar. Versuchen Sie es gleich noch einmal.",
  unfinished: "Die Anmeldung wurde nicht abgeschlossen. Beginnen Sie von vorn.",
  unauthorized: "Ihre Sitzung ist beendet. Melden Sie sich erneut an.",
  forbidden: "Dazu sind Sie nicht berechtigt.",
  too_many_attempts: "Zu viele Versuche. Warten Sie einige Minuten und versuchen Sie es erneut.",
  identity_provider: "Der Anmeldedienst hat nicht wie erwartet geantwortet. Versuchen Sie es erneut.",
  not_found: "Nicht gefunden. Der Eintrag wurde vielleicht gelöscht.",
  invalid: "Dieser Wert wird nicht akzeptiert.",
  conflict: "Inzwischen wurde etwas geändert. Laden Sie die Seite neu.",
  bad_request: "Die Anfrage wurde nicht verstanden. Laden Sie die Seite neu und beginnen Sie von vorn.",
};

export const permissions: PermissionTexts = {
  "schemas.write": "Eigenschaften bearbeiten",
  "accounts.read": "Firmen ansehen",
  "accounts.write": "Firmen bearbeiten",
  "accounts.archive": "Firmen archivieren",
  "contacts.read": "Kontakte ansehen",
  "contacts.write": "Kontakte bearbeiten",
  "contacts.archive": "Kontakte archivieren",
  admin: "das Unternehmen verwalten",
  member: "Mitglied des Unternehmens sein",
  manage_site: "das CRM verwalten",
};

export const reasons: ReasonTexts = {
  required: "Bitte ausfüllen.",
  too_long: ({ max }) => `Höchstens ${number(max)} Zeichen.`,
  forbidden_character: "Enthält ein unzulässiges Zeichen.",
  invalid_email: "Diese E-Mail-Adresse ist nicht gültig.",
  out_of_range: ({ min, max }) => `Zwischen ${number(min)} und ${number(max)}.`,
  record_changed: "Jemand anderes hat diesen Eintrag inzwischen geändert.",
  list_changed: "Die Liste hat sich inzwischen geändert. Beginnen Sie von vorn.",
  chain_too_long: ({ max }) => `Zu viele Reaktionen hintereinander: höchstens ${number(max)}.`,
  missing_permission: ({ permission }) =>
    `Ihnen fehlt diese Berechtigung: ${permissions[permission as keyof PermissionTexts] ?? permission}.`,
  invalid_tenant: "Dieses Unternehmen gibt es nicht.",
  missing_tenant: "Es muss angegeben werden, um welches Unternehmen es geht.",
  other_tenant_token: "Dieser Zugang gilt für ein anderes Unternehmen.",
  no_access: "Ihre Anmeldung öffnet dieses Unternehmen nicht.",
  single_tenant_session: "Ihre Anmeldung öffnet nur ein Unternehmen.",
  last_administrator: "Mindestens ein Administrator muss bleiben.",
  unknown_role: "Diese Rolle gibt es nicht.",
  unknown_permission: ({ name }) => `Die Berechtigung „${name}“ gibt es nicht.`,
  role_name_taken: "Eine Rolle hat bereits diesen Namen.",
  already_member: "Diese Person hat bereits Zugriff auf das Unternehmen.",
  slug_taken: ({ free }) =>
    `Diese Adresse ist bereits vergeben.${free ? ` Versuchen Sie zum Beispiel ${free}.` : ""}`,
  slug_reserved: "Diese Adresse ist reserviert.",
  slug_format: "2 bis 40 Zeichen: Kleinbuchstaben ohne Umlaute, Ziffern und Bindestriche.",
  culture_required: "Behalten Sie mindestens eine Sprache.",
  closed_culture: "Diese Sprache ist im Unternehmen nicht verfügbar.",
  unknown_country: "Unbekanntes Land.",
  already_installed: "Das CRM ist bereits eingerichtet. Melden Sie sich an.",
  password_length: ({ min, max }) => `${number(min)} bis ${number(max)} Zeichen.`,
  wrong_credentials: "E-Mail oder Passwort falsch.",
  invalid_challenge: "Die Anmeldung wurde nicht abgeschlossen. Beginnen Sie von vorn.",
  invalid_invitation: "Diese Einladung ist nicht mehr gültig.",
  already_joined: "Sie haben bereits Zugriff auf dieses Unternehmen. Melden Sie sich an.",
  account_exists: "Mit dieser E-Mail gibt es bereits einen Zugang. Geben Sie dessen Passwort ein.",
  not_installed: "Das CRM ist noch nicht eingerichtet. Zuerst muss der Administrator seinen Zugang anlegen.",
  email_taken: "Mit dieser E-Mail gibt es bereits einen Zugang. Melden Sie sich an.",
  customer_exists: "Sie haben bereits ein Kundenkonto.",
  no_resources: "Ihr Kundenkonto hat noch keine Ressourcen. Der Administrator des CRM muss ihm welche zuweisen.",
  tenant_limit_reached: ({ max }) => `Ihr Kundenkonto hat seine Grenze erreicht: ${max} Unternehmen.`,
  providers_disabled: "Die Anmeldung über einen anderen Dienst ist in diesem CRM nicht aktiviert.",
  unknown_provider: "Diesen Anmeldedienst gibt es nicht oder er ist nicht mehr aktiv.",
  provider_name_taken: "Ein Anmeldedienst hat bereits diesen Namen.",
  no_provider_there: "Unter dieser Adresse antwortet kein Anmeldedienst.",
  identity_taken: "Diese Identität ist bereits mit einer anderen Person verknüpft.",
  unknown_identity: "Unter dieser Identität ist niemand bekannt. Bitten Sie um eine Einladung.",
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

  key_format: "Schlüssel: ein Buchstabe, dann Buchstaben ohne Umlaute, Ziffern oder Unterstriche.",
  key_taken: ({ key }) => `Der Schlüssel „${key}“ ist bereits vergeben.`,
  column_exists: ({ name, table }) =>
    `Das Feld „${name}“ gibt es bereits in der Tabelle ${tableName(table)}.`,
  property_exists: ({ name, archived }) =>
    `Die Eigenschaft „${name}“ gibt es bereits.${archived ? " Sie ist archiviert: Stellen Sie sie wieder her." : ""}`,
  property_used: "Einträge verwenden diese Eigenschaft: Archivieren Sie sie.",
  table_busy: "An diesen Einträgen wird gerade gearbeitet. Versuchen Sie es gleich noch einmal.",
  too_many_properties: "Diese Tabelle hat die maximale Anzahl an Eigenschaften erreicht.",
  options_mismatch: "Mindestens eine Auswahl ist nötig.",
  duplicate_option: ({ name }) => `Die Auswahl „${name}“ kommt doppelt vor.`,
  nested_only_in_groups: "Nur eine Feldgruppe kann andere Felder enthalten.",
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
  choice_expected: "Wählen Sie aus der Liste.",
  group_expected: "Eine Feldgruppe wird erwartet.",

  unknown_member: "Diese Person ist kein Mitglied des Unternehmens.",
  unknown_account: "Diese Firma gibt es nicht.",
  group_in_itself: "Eine Firma kann nicht zu ihrem eigenen Konzern gehören.",
  unknown_industry: "Diese Branche gibt es nicht.",
  industry_archived: "Diese Branche ist archiviert oder gehört zu einer archivierten.",
  industry_in_itself: "Eine Branche kann nicht zu sich selbst gehören.",
  too_many_levels: ({ max }) => `Der Baum hat höchstens ${max} Ebenen.`,
  industry_exists: ({ name, archived }) =>
    `Die Branche „${name}“ gibt es dort bereits.${archived ? " Sie ist archiviert: Stellen Sie sie wieder her." : ""}`,
  industry_used: "Firmen verwenden diese Branche: Archivieren Sie sie.",
  industry_not_empty: "Diese Branche enthält weitere: Verschieben oder löschen Sie diese zuerst.",
  last_type: "Mindestens ein Typ muss bleiben.",
  type_exists: ({ name, archived }) =>
    `Den Typ „${name}“ gibt es bereits.${archived ? " Er ist archiviert: Stellen Sie ihn wieder her." : ""}`,
  type_used: "Einträge verwenden diesen Typ: Archivieren Sie ihn.",
  type_archived: "Dieser Typ ist archiviert.",
  unknown_type: "Diesen Typ gibt es nicht.",

  already_linked: "Dieser Kontakt ist bereits mit dieser Firma verknüpft.",
  already_there: "Dieser Kontakt hat sie bereits.",
};

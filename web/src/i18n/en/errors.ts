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
  unreachable: "The server is not answering. Check your connection, then try again.",
  unreadable: "The server is not answering properly. Try again in a moment.",
  internal: "The server ran into a problem. Try again in a moment.",
  unavailable: "This company is unavailable for now. Try again in a moment.",
  unfinished: "Sign-in was not completed. Start again.",
  unauthorized: "Your session has ended. Sign in again.",
  forbidden: "You are not allowed to do this.",
  too_many_attempts: "Too many attempts. Wait a few minutes, then try again.",
  too_many_calls: "Too many calls in one minute. Wait a moment, then try again.",
  too_slow: "The answer takes too long to prepare. Ask for less at a time, or try again in a moment.",
  identity_provider: "The sign-in service did not answer as expected. Try again.",
  not_found: "Not found. This item may have been deleted.",
  invalid: "This value is not accepted.",
  conflict: "Something changed in the meantime. Reload the page.",
  bad_request: "The request was not understood. Reload the page, then start again.",
};

export const permissions: PermissionTexts = {
  "schemas.write": "customise the properties of records",
  "schemas.create_modules": "create modules",
  "guards.write": "create and change guards",
  "feed.read": "read the data for reports",
  "views.export": "export to a spreadsheet",
  "imports.run": "import an Excel or CSV file",
  "relations.write": "add and change types of relation",
  "workflows.force": "force a step of a workflow",
  "presets.write": "create and change presets",
  "accounts.read": "see accounts",
  "accounts.write": "edit accounts",
  "accounts.archive": "archive accounts",
  "accounts.merge": "merge accounts",
  "contacts.read": "see contacts",
  "contacts.write": "edit contacts",
  "contacts.archive": "archive contacts",
  "contacts.merge": "merge contacts",
  "api.connect_agent": "connect an agent",
  "api.create_key": "create an API key",
  "api.manage_connections": "manage API connections",
  "reports.create": "create reports",
  admin: "administer the company",
  member: "be a member of the company",
  manage_site: "administer the CRM",
};

/** What else comes with some of them. */
export const permissionHelp: Partial<PermissionTexts> = {
  "schemas.create_modules":
    "This role can also save a version in a test environment. Applying in production is still up to the administrator.",
  "feed.read":
    "They can give a program such as Excel a key that reads what an administrator chose to expose, among the records that they see themselves.",
  "views.export":
    "They can take what lists and tables show them away in an Excel file. No right follows a file any more.",
  "imports.run":
    "They set up imports and run them again, within their other rights: they only fill the objects that they can change.",
  "relations.write":
    "In the production too, at once and without any version. Relating two records only takes the permission to change the record.",
  "workflows.force":
    "They move a record to the next step without the condition being met, and give a reason. If the button is reserved for some roles, they need one of them.",
  "api.connect_agent":
    "They can let an agent, such as Claude, work for them, never beyond their own permissions.",
  "api.create_key":
    "They can give other software a key that works for them, never beyond their own permissions. A key can be copied and passed on.",
  "api.manage_connections":
    "They can see the API connections of the whole company, and cut them off.",
  "reports.create":
    "They create their reports in Superset. There, they only see the records and the fields that they see in the CRM.",
};

const patternProblems: Record<PatternProblem, string> = {
  class_unclosed: "a bracket “[” is not closed.",
  group_unclosed: "a parenthesis “(” is not closed.",
  group_unopened: "a parenthesis “)” is not opened.",
  repetition: "a repetition between braces “{ }” is not correct.",
  nothing_to_repeat: "“*”, “+”, “?” or “{” follows nothing to repeat.",
  range: "between brackets, a range is reversed, such as “9-0”.",
  escape: "a “\\” is followed by an unknown sign.",
  unsupported: "it uses a notation that the CRM does not accept, such as “(?=” or “\\1”.",
  other: "the CRM does not understand it.",
};

const day = (date: string) => (date === "today" ? "today" : calendarDate(date));

/** What leads from a module to another one. */
function thing(use: ModuleUse): string {
  if ("field" in use) return `the field “${named(use.field)}”`;
  if ("table" in use) return `the table “${named(use.table)}”`;
  if ("page" in use) return `the page “${named(use.page)}”`;
  if ("guard" in use) return `the guard “${named(use.guard)}”`;
  if ("screen" in use) return `the screen “${named(use.screen)}”`;
  if ("form" in use) return `the form “${named(use.form)}”`;
  if ("fill" in use) return `the filling of “${named(use.fill)}”`;
  if ("workflow" in use) return `the workflow “${named(use.workflow)}”`;
  if ("automation" in use) return `the automation “${named(use.automation)}”`;
  if ("transaction" in use) return `the transaction “${named(use.transaction)}”`;
  if ("public_form" in use) return `the public form “${named(use.public_form)}”`;
  if ("date_rule" in use) return `the date “${named(use.date_rule)}” of an event`;
  if ("duplicate_rule" in use) return `the duplicate rule “${named(use.duplicate_rule)}”`;
  if ("service" in use) return `the service “${named(use.service)}”`;
  return `the widget “${named(use.widget)}”`;
}

const uses = (all: Usage[]) => enumeration(all.map(({ labels }) => `“${named(labels)}”`));
const things = (uses: ModuleUse[]) => enumeration(uses.map(thing));
const quotedAll = (all: Labels[]) => enumeration(all.map((one) => `“${named(one)}”`));

/** Without a name, that of the program. */
const owner = (by: Labels | null) => (by ? `the module “${named(by)}”` : "the base module");

export const reasons: ReasonTexts = {
  required: "Please fill this in.",
  too_long: ({ max }) => `${number(max)} characters at most.`,
  forbidden_character: "Contains a character that is not allowed.",
  invalid_email: "This email address is not valid.",
  out_of_range: ({ min, max }) => `Between ${number(min)} and ${number(max)}.`,
  record_changed: "Someone else edited this record in the meantime.",
  list_changed: "The list changed in the meantime. Start again.",
  message_not_in_error: "This message is no longer in error: it has just been replayed, processed or abandoned.",
  message_replaying: "This message is being replayed.",
  message_anonymised: "This message has been anonymised: it can no longer be replayed.",
  message_erased: "This message has been erased: it can no longer be replayed.",
  chain_too_long: ({ max }) =>
    `Too many reactions in a row: ${number(max)} at most. Check that no workflows keep starting one another.`,
  missing_permission: ({ permission }) =>
    // Those about the objects of a company have no name here.
    permission in permissions
      ? `You do not have this permission: ${permissions[permission as keyof PermissionTexts]}.`
      : failures.forbidden,
  invalid_tenant: "This company does not exist.",
  missing_tenant: "The company concerned must be given.",
  other_tenant_token: "This access is for another company.",
  no_access: "Your sign-in does not open this company.",
  single_tenant_session: "Your sign-in only opens one company.",
  last_administrator: "At least one administrator must remain.",
  unknown_role: "This role does not exist.",
  unknown_profile: "This profile does not exist.",
  unknown_team: "This team does not exist.",
  team_named: "Records have this team: say which one replaces it, or none.",
  not_in_team: "This person is not in the team of this field.",
  several_ticked: ({ count }) =>
    `${plural(count, "record has", "records have")} several rows ticked: confirm that only the most recent one stays ticked.`,
  always_one: "One row must always have it: tick another one.",
  replacement_needed: "Say which row replaces it.",
  unknown_replacement: "This row cannot replace it.",
  opens_records: ({ count }) =>
    `${count} ${Number(count) === 1 ? "record opens" : "records open"} to the people named: please confirm.`,
  unknown_member: "This person is not a member of the company.",
  absence_over: "This day is already over.",
  owner_out_of_sight:
    "You would no longer see this record. Choose yourself, or someone whose records you see.",
  unknown_permission: ({ name }) => `The permission “${name}” does not exist.`,
  role_name_taken: "A role already has this name.",
  profile_name_taken: "A profile already has this name.",
  team_name_taken: "A team already has this name.",
  access_profile_name_taken: "One of your access profiles already has this name.",
  nothing_allowed: "Check at least one permission: without any, this access profile would allow nothing.",
  accesses_for_people: "An application has no access to the connections nor to the access profiles: only the person manages them.",
  last_access_profile: "This is your last access profile, and connections use it. Create another one, or cut them off first.",
  unknown_access_profile: "This access profile no longer exists. Choose another one.",
  last_day_over: "Choose today or a day to come.",
  reports_for_a_year: ({ latest }) => `A key that reads the data for reports lasts a year at most: choose an end no later than ${calendarDate(latest)}.`,
  reports_need_key: "This data is only read with an API key.",
  unknown_exposed_object: "This object does not exist, or cannot be exposed.",
  unknown_exposed_column: ({ name }) => `The column “${name}” no longer exists. Reload the page.`,
  view_key_format: "Use lowercase letters without accents, digits and “_”, starting with a letter.",
  view_key_taken: ({ key }) => `The technical name “${key}” is already taken by an object or another view.`,
  report_view_exists: ({ name }) => `Another view is already called “${name}”.`,
  view_guard_about_me:
    "This guard contains “is me”: what comes out would change with the owner of the key. Choose another one.",
  report_tool_stopped:
    "Superset does not answer. The rest of the CRM works: try again in a few minutes.",
  no_report_readers:
    "The server of this database does not let the CRM create the accounts that read the reports. Ask the administrator of the CRM.",
  snowflake_account_format: "Give the name of the account, for example “myorg-myaccount”, or its address in snowflakecomputing.com.",
  snowflake_name_format: "Use letters without accents, digits and “_”, starting with a letter.",
  snowflake_not_linked: "No Snowflake account is linked.",
  snowflake_not_tried: "Test the connection first.",
  snowflake_silent: "Snowflake does not answer. Check the name of the account.",
  snowflake_closed: ({ message }) => "Snowflake refuses access to the CRM. Check that the script was run." + (message && ` (${message})`),
  snowflake_refuses: ({ code, message }) => `Snowflake refused the request: ${message} (${code})`,
  snowflake_unread: "The CRM could not prepare the data.",
  view_guard_missing: ({ name }) => `The view “${named(name)}” uses a guard that is not there.`,
  invalid_agent_request: "This request is not valid. Nothing was authorized. Start again from the application.",
  key_in_address: "A key is never written in an address: send it in the Authorization header. Cut this one off, and create another one.",
  for_screens: () => "This address is only for the screens of the CRM. An application calls those that start with /api/v1.",
  already_member: "This person already has access to the company.",
  already_administrator: "This person already administers this customer account.",
  already_invited: "An invitation is already waiting for this person. Cancel it to create another one.",
  slug_taken: ({ free }) => `This address is already taken.${free ? ` Try ${free}, for example.` : ""}`,
  slug_reserved: "This address is reserved.",
  slug_format: "2 to 40 characters: lowercase letters without accents, digits and hyphens.",
  culture_required: "Keep at least one language.",
  closed_culture: "This language is not available in the company.",
  level_out_of_range: ({ least, most }) => `Choose a level from ${least} to ${most}.`,
  levels_reversed: "The smallest cell cannot be larger than the largest one.",
  not_geojson: ({ line }) => line > 0 ? `This file is not readable GeoJSON: it stops at line ${number(line)}.` : "This file is not GeoJSON.",
  no_contour: "This file has no boundary: only points or lines, or nothing.",
  other_coordinates: ({ system }) => `This file is not in latitude and longitude${system ? ` (it says ${system})` : ""}. Export it in WGS 84 (EPSG:4326).`,
  no_space_for_zones: "There is not enough space left for this file.",
  property_missing: ({ name }) => `The file has no property “${name}”.`,
  identifier_missing: "Say which property is the identifier of the zones.",
  role_taken: "Only one property can be the identifier, and only one the name.",
  property_name_taken: "Another property already has this name.",
  zone_set_name_taken: "Another zone set already has this name.",
  zones_not_ready: "The cells of this file are still being worked out.",
  no_zone_ready: "No zone is ready to be saved.",
  zone_file_changed: "This file was already saved or replaced.",
  unknown_country: "Unknown country.",
  unknown_currency: "Unknown currency.",
  currency_not_accepted: "The company does not accept this currency.",
  reference_currency: "This is the reference currency. Make another one the reference first.",
  already_installed: "The CRM is already installed. Sign in.",
  password_length: ({ min, max }) => `${number(min)} to ${number(max)} characters.`,
  wrong_credentials: "Wrong email or password.",
  code_expected: "Enter your code too.",
  wrong_code: "This code is wrong. It changes every 30 seconds: take the latest one.",
  code_key_expired: "This picture has expired. Start again to get another one.",
  code_required: "This company requires a code besides the password.",
  provider_required: ({ provider }) => `This company can only be entered with ${provider}.`,
  own_entrance_first: "First enter once with this service and turn on your code: otherwise, you could lock yourself out.",
  provider_imposed: "This company can only be entered with this service. First allow entering another way.",
  unknown_person: "Nobody has this email address.",
  no_code: "This person has no code.",
  invalid_challenge: "Sign-in was not completed. Start again.",
  invalid_invitation: "This invitation is no longer valid.",
  invalid_password_link: "This link no longer works. It lasted 1 hour and only worked once.",
  invalid_address: "A whole address is expected, starting with https://, with neither a password nor parameters.",
  no_general_address: "The CRM does not know its own address: it cannot send a link.",
  no_mailer: "The CRM does not send emails at the moment.",
  storage_taken: "Another CRM already keeps its backups here. Choose a bucket for this one only.",
  invalid_color: "A color is expected, such as #1b7a43.",
  not_a_picture: "A PNG or JPEG picture is expected.",
  file_too_large: ({ max }) => `File too heavy: ${fileSize(max)} at most.`,
  file_kind_refused: "This type of file is not accepted. A program, a script or a web page is always refused.",
  not_that_kind: ({ extension }) => `This file is not a ${extension.toUpperCase()}.`,
  file_with_macros: "This document has macros, which are small programs. Save it without them.",
  empty_file: "This file is empty.",
  images_only: "This field only accepts images.",
  documents_only: "This field only accepts documents, not images.",
  file_gone: "This file is no longer there.",
  files_unavailable: "Files cannot be reached for now. Tell your administrator.",
  disk_full: "There is no room left. Tell your administrator.",
  already_joined: "You already have access to this company. Sign in.",
  account_exists: "Someone already signs in with this email. Enter its password.",
  no_password: "This email signs in without a password. Ask the CRM support for one, then open this link again.",
  not_installed: "The CRM is not installed yet. Its administrator must create their account first.",
  terms_not_accepted: "Accept the terms of use to create your account.",
  terms_outdated: "The terms have just changed. Read the new version, then accept it.",
  terms_to_accept: "Accept the terms of use to continue.",
  legal_information_missing: ({ fields }) =>
    `Missing in this text: ${list(fields.map((field) => legal.fields[field]))}.`,
  legal_text_changed: "Someone has just changed this text. Reload the page to see their version.",
  email_taken: "Someone already signs in with this email. Sign in.",
  customer_exists: "You already have a customer account.",
  no_resources: "Your customer account has no resources yet. The administrator of the CRM must give it some.",
  tenant_limit_reached: ({ max }) => `Your customer account has reached its limit: ${plural(max, "company", "companies")}.`,
  space_full: "Your customer account has no space left for a new company. Ask the administrator of the CRM for some.",
  entry_blocked: "Entries are blocked: the company has run out of space. You can still view and delete.",
  providers_disabled: "Signing in with another service is not enabled on this CRM.",
  unknown_provider: "This sign-in service does not exist or is no longer active.",
  provider_name_taken: "A sign-in service already has this name.",
  no_provider_there: "No sign-in service answers at this address.",
  identity_taken: "This identity is already linked to someone else.",
  email_domain_format: ({ name }) => `“${name}” is not an email domain. Example: norelia.fr`,
  email_domain_taken: ({ name, provider }) => `Emails of ${name} already go to ${provider}.`,
  secret_refused:
    "The sign-in service refuses this secret. It may have expired, or was not copied correctly. At Microsoft, use its “Value”, not its “ID”.",
  provider_not_tested: "Test this sign-in first.",
  only_entrance:
    "No administrator could enter any more. An administrator must first have a password or another service.",
  other_tenant_invitation: "This invitation is for another company.",
  invited_email_expected: "Sign in with the email address that was invited.",
  sign_in_expired: "This sign-in has expired. Start again.",
  host_format: "A domain name is expected, such as yoops.org.",
  site_name_format: ({ name }) =>
    `“${name}” is not possible: lowercase letters without accents, digits and hyphens.`,
  too_many_names: ({ max }) => `${number(max)} names at most.`,
  site_name_used: ({ name, tenant }) => `“${name}” is already the address of ${tenant}.`,
  no_secret_key:
    "The CRM cannot keep a password: it started without an encryption key (CRM_SECRET_KEY).",
  registry_name_taken: "A registry already has this name.",
  registry_exists: ({ name }) => `This address is already allowed under the name “${name}”.`,
  registry_address_format: "The address of a registry is expected, such as ghcr.io/example.",
  registry_not_https: "The address must be in https: what comes from it must be protected.",
  registry_not_there: "No registry at this address.",
  registry_silent: "The registry does not answer.",
  registry_not_public:
    "This address leads to an internal network. Only a setting of the server can allow it (CRM_REGISTRY_ALLOW_PRIVATE_NETWORK).",
  registry_key_refused: "The registry refuses the key.",
  registry_refuses: ({ status }) => `The registry refuses the request (code ${status}).`,
  registry_unreadable:
    "The registry sends an answer that is incomplete or that the CRM cannot read.",
  registry_in_use: ({ count }) =>
    `${plural(count, "service comes", "services come")} from this registry: nothing can change.`,
  registry_uses_unknown: ({ count }) =>
    `${plural(count, "company does not answer", "companies do not answer")}: nobody can tell whether they use this registry. Try again later.`,
  registry_gone: "This registry is no longer allowed.",
  package_format: "The name of a package is expected: lowercase letters, digits, hyphens and /.",
  package_outside: ({ address }) => `This package is not in what is allowed (${address}).`,
  package_missing: "This package or this version does not exist in the registry.",
  package_private:
    "The registry does not let this package be read: it does not exist, or it asks for a key.",
  package_not_service: "This package does not hold a service of the CRM.",
  package_too_big: ({ max }) => `This file is too big: ${number(max)} MB at most.`,
  version_format: "A version number is expected, such as 1.4.0.",
  server_name_taken: "A connection already has this name.",
  server_exists: ({ name }) =>
    `This server is already connected under the name “${name}”.`,
  server_host_format:
    "Only an address is expected, such as db.example.com, without https:// or port.",
  server_unreachable: "No PostgreSQL server answers at this address and port.",
  server_unencrypted:
    "This server does not accept encrypted connections. Turn on SSL in PostgreSQL.",
  server_refuses:
    "The server refuses entry. Check the user, the password, and that the server accepts connections from the CRM.",
  server_fails: ({ code }) =>
    `The server answered with an error (PostgreSQL code ${code}).`,
  server_cannot_create: "This user is not allowed to create databases (CREATEDB).",
  server_too_old: ({ found, min }) =>
    `This server has PostgreSQL ${found}. Version ${min} or later is needed.`,
  server_in_use: ({ count }) =>
    `This server still holds ${plural(count, "database", "databases")}. It cannot be removed.`,
  server_allocated: ({ count }) =>
    `This server is given to ${plural(count, "customer account", "customer accounts")}. It cannot be removed.`,
  server_gone: "This server has just been removed. Choose another one.",
  server_lacks_databases: ({ count }) =>
    `Missing at this address: ${plural(count, "company database", "company databases")}.`,
  main_server: "This is the server of the CRM itself: its connection does not change here.",

  repository_address: "An address starting with https:// is expected, without a password in it.",
  repository_unreachable: "Nothing answers at the address of the git repository.",
  repository_not_found: "No git repository at this address, or the key does not let the CRM see it.",
  repository_key_refused: "The access key is refused. It may have expired, or was not copied correctly.",
  repository_read_only: "The key can read, but not write. At your git service, let it write to this repository.",
  repository_used: "This repository already holds versions of settings. Use another one, empty.",
  repository_branch: "This branch name is not possible. Use unaccented letters, digits, hyphens or dots.",
  repository_branch_used: "This branch already holds something else, or belongs to a copy. Choose another name.",
  repository_changed: "The git repository has changed: someone modified a branch of the CRM or a version tag. Put them back as they were, or link an empty repository.",
  repository_rejects: "The git repository refuses what the CRM sends. Check that the branches of the CRM are not protected there.",
  repository_key_needed: "The address changed: enter the access key of this repository.",
  settings_locked: "Settings are locked here. They are changed in a copy.",
  only_in_copy: "This is changed in a test environment, then applied in production.",
  only_people: "Only a person can do this, from the screen.",
  anonymised: "This person has been anonymised: their record can no longer be changed.",
  records_paused: "The settings are being updated. Entry will be back in a moment: what you typed stays here.",
  no_open_batch: "The settings of this copy are no longer being changed.",
  copy_behind: ({ version }) => `This copy does not have the latest settings (version ${version}). Take them first, from the page of the copy.`,
  other_batch_open: ({ environment, since }) => `The settings are being changed in the copy “${environment}”, since ${sinceDay(since, (day) => day)}. Only one copy at a time can change them.`,
  batch_open: "The settings of this environment are being changed. Finish, then copy it.",
  copy_in_progress: "A copy of this environment is not finished. Wait until it is ready, or give it up.",
  nothing_to_apply: "This environment already has this version.",
  version_changed: "This copy has changed meanwhile. Look again at what will change.",
  update_in_progress: "The settings are being updated. Wait until it is done.",
  used_settings: "Records use a setting that goes away. Say what should happen to it.",
  several_values: ({ count }) =>
    `${plural(count, "record has", "records have")} several values: correct them first.`,
  several_values_of: ({ name, count }) =>
    `“${titleText(name)}”: ${plural(count, "record has", "records have")} several values. Correct them first.`,
  duplicates_of: ({ name, duplicates }) =>
    `“${titleText(name)}”: ${plural(duplicates.count, "record is", "records are")} duplicated. Correct them first.`,
  value_taken: "Another record has just taken this value.",
  copy_refuses: "This is not done in a copy, but in production.",
  no_repository: "Creating a copy takes a git repository: it keeps every version of your settings.",
  no_copy_resources: "Your customer account is not entitled to copies yet. The administrator of the CRM can grant it some.",
  copy_limit_reached: ({ max }) => `Your customer account has reached its limit: ${plural(max, "copy", "copies")}. The administrator of the CRM can raise it.`,
  copy_space_full: "Your copies have run out of space. Ask the administrator of the CRM for some.",
  copy_name_taken: "An environment already has this name.",
  person_expected: "Only a person who is signed in can create a copy.",

  key_format: "Key: a letter, then letters without accents, digits or underscores.",
  key_taken: ({ key }) => `The key “${key}” is already taken.`,
  column_exists: ({ name, table }) =>
    // Not the table of an object that the company made.
    table in TABLES
      ? `The field “${name}” already exists in the ${tableName(table)} table.`
      : `The field “${name}” already exists.`,
  property_exists: ({ name, archived }) =>
    `The property “${name}” already exists.${archived ? " It is archived: restore it." : ""}`,
  property_used: "Some records use this property: archive it instead.",
  table_busy: "People are working on these records right now. Try again in a moment.",
  too_many_properties: "This table has reached its maximum number of properties.",
  nested_only_in_groups: "Only a group of fields can contain others.",
  link_mismatch: "Choose the object that this field leads to.",
  link_not_here: "A group of fields cannot have a link to an object.",
  group_not_here: "An event has no group of fields.",
  event_key_taken: ({ key, name, module, archived }) =>
    `The key “${key}” is already that of the event “${named(name)}”, in the module “${named(module)}”${archived ? ", which is archived" : ""}. Choose another name in English.`,
  unknown_workflow: ({ key }) => `The workflow “${key}” no longer exists in this module.`,
  unknown_business_event: "This event no longer exists.",
  event_out_of_reach: ({ module }) =>
    `This module does not say that it needs the module “${module}”, which brings this event.`,
  event_not_filled: () => "Some places send this event without filling in this field.",
  type_in_use: "Some records already have a value for this field: another type would lose it. Archive this field and create another one.",
  group_stays: "A group of fields keeps its type, and no other field becomes a group.",
  unknown_schema: "This group of fields does not exist.",
  schema_in_itself: "A group cannot contain itself.",
  table_schema: "The fields of a table cannot be used as a group.",
  no_custom_properties: "This table does not accept properties.",
  unknown_property: "This property does not exist.",
  list_expected: "A list is expected.",
  too_many_items: ({ max }) => `${number(max)} values at most.`,
  text_expected: "A text is expected.",
  number_expected: "A number is expected.",
  boolean_expected: "Yes or no is expected.",
  date_expected: "A date is expected.",
  file_expected: "A file is expected.",
  file_not_here: "A file goes neither in a group of fields nor in an event.",
  group_expected: "A group of fields is expected.",
  unknown_record: "This record does not exist, or you cannot see it.",
  linked_record_archived: "This record is archived: choose another one.",
  linked_record_off_guard: ({ guard }) => `This record does not meet “${named(guard)}”.`,
  not_reference: "Choose data delivered with the module.",
  reference_linked: ({ name }) => `“${name}” has a link to this data. Remove it first.`,

  unknown_account: "This account does not exist.",
  group_in_itself: "An account cannot be under itself, nor under an account that is already under it.",

  list_mismatch: "Choose a list of values.",
  list_exists: ({ name }) => `The list “${name}” already exists: choose it, or change the name.`,
  list_used: "A field uses this list: it cannot be deleted.",
  list_has_fields: ({ count }) => objects.listStays(count),
  supplied_by_crm: "Supplied by the CRM: it cannot be deleted.",
  personal_by_module: "Set by the module: this mark cannot be removed.",
  of_another_module: links.elsewhere,
  field_has_values: "Some records already have a value: this field is archived, not deleted.",
  only_on_screen: "For now, only a person can do this, on the screen.",
  duplicate_value: "This value is already chosen.",
  unknown_value: "This value does not exist.",
  value_archived: "This value was withdrawn from the list, by itself or with the one that contains it.",
  value_key_format: "Key: lowercase letters without accents, digits or underscores.",
  value_exists: ({ name, withdrawn }) =>
    `“${name}” ${withdrawn ? "was withdrawn from this list: put it back." : "already exists in this list."}`,
  value_in_itself: "A value cannot be placed in itself.",
  too_many_levels: ({ max }) => `The hierarchy has ${max} levels at most.`,
  last_value: "At least one value must remain.",

  module_key_taken: ({ key, name, archived }) =>
    archived
      ? "An archived module already has this key. Restore it, or choose another English name."
      : `The key “${key}” is already that of the module “${named(name)}”. Change the name in English.`,
  module_key_reserved: ({ key }) =>
    `The key “${key}” is reserved for the CRM. Change the name in English.`,
  module_exists: ({ name }) => `A module is already called “${name}”: choose another name.`,
  unknown_module: ({ key }) => `The module “${key}” no longer exists.`,
  module_circle: ({ path }) => {
    const names = path.map(named);
    const [from, to] = [names[0], names.at(-1)];
    const between = names.slice(1, -1).map((name) => `“${name}”`);
    if (names.length < 2) return "A module cannot need itself.";
    if (between.length === 0) {
      return `“${from}” already needs “${to}”. Two modules cannot need each other.`;
    }
    const through = enumeration(between);
    return `“${from}” already needs “${to}”, through ${through}. Two modules cannot need each other.`;
  },
  module_in_use: ({ by, uses }) =>
    `“${named(by)}” still uses this module: ${things(uses)}. Remove that first.`,
  module_archived: "This module is archived: restore it first.",
  module_needed: ({ by, archived, uses }) => {
    if (archived) {
      return `The module “${named(by)}”, archived too, needs this one. Delete it for good first.`;
    }
    return uses.length > 0
      ? `The module “${named(by)}” needs this one: ${things(uses)}. Delete “${named(by)}” first, or remove that, then untick this module in “Needs”.`
      : `The module “${named(by)}” needs this one. Delete “${named(by)}” first, or untick this module in “Needs”.`;
  },
  guard_needed: ({ guard, by, used }) =>
    `The guard “${named(guard)}” would go too, but ${owner(by)} uses it: ${thing(used)}. Remove it from there first.`,
  object_needed: ({ by, used }) =>
    `${capital(owner(by))} still uses it: ${thing(used)}. Remove that link first.`,
  object_key_taken: ({ key, name, archived }) =>
    archived
      ? "An archived object already has this key. Restore it, or choose another English name."
      : `The key “${key}” is already that of the object “${named(name)}”. Change the name in English.`,
  object_key_reserved: ({ key }) =>
    `The key “${key}” is reserved for the CRM. Change the name in English.`,
  object_exists: ({ name }) => `An object is already called “${name}”: choose another name.`,
  unknown_object: "This object no longer exists.",
  object_out_of_reach: ({ module }) =>
    module === "base"
      ? "This object belongs to the base module: tick it in “Needs”."
      : `This object belongs to another module, with the key “${module}”.`,
  table_key_taken: ({ key, name }) =>
    name
      ? `The key “${key}” is already that of “${ownName(name)}”, in this object. Change the name in English.`
      : `The key “${key}” is reserved for the CRM. Change the name in English.`,
  table_exists: ({ name }) => `A table of this object is already called “${name}”: choose another name.`,
  archived_record: "This record is archived: restore it to change it.",
  record_merged: "This record was merged into another one: it no longer changes.",
  merge_choice: "Choose which one to keep.",
  merged_with_its_group: "An account cannot be merged with its parent account. Detach them first.",
  merge_same_record: "Choose another record: this is the same one.",
  merge_archived: "An archived record cannot be merged.",
  merge_unseen: "You need to see both records to merge them.",
  specialization_inactive: ({ specialization, guard }) =>
    `“${named(specialization)}” does not apply to this record${guard ? `: it does not meet “${named(guard)}”` : ""}. Its information can no longer be changed.`,
  only_for_specialization: "Only a specialization can have a guard.",
  duplicate: ({ fields, record }) =>
    `Another record already has the same ${fields.length === 1 ? "value" : "values"} in ${quotedAll(fields)}${record ? `: ${record.name}` : ""}.`,
  archived_twins: () => "An archived record already has these values.",
  duplicates_exist: ({ duplicates }) =>
    `These settings do not fit yet: ${plural(duplicates.count, "record is", "records are")} duplicated.`,
  not_comparable: "This field cannot be compared.",
  duplicate_rule_exists: ({ name }) => `A rule is already called “${name}”. Choose another name.`,
  rule_field_missing: ({ rule }) => `The rule “${named(rule)}” compares a field that does not exist.`,
  retention_date_missing: ({ object }) => `The retention of “${named(object)}” is counted from a date that does not exist.`,
  rule_list_missing: ({ rule }) => `The rule “${named(rule)}” ignores the words of a list that does not exist.`,
  similar_records: () => "Some records look like this one: nothing was saved.",
  list_out_of_reach: ({ name, module }) =>
    module === "base"
      ? `The field “${named(name)}” uses a list of the base module: tick it in “Needs”.`
      : `The field “${named(name)}” uses a list of another module, with the key “${module}”: tick it in “Needs”.`,
  needed_module_missing: ({ name, needed }) =>
    `“${named(name)}” needs a module that is missing, with the key “${needed}”. Add it too, or untick it in the test environment.`,

  not_approvable: "This field cannot be approved by someone else.",
  changes_wait: ({ count }) =>
    `${count} ${Number(count) === 1 ? "change of this field is waiting" : "changes of this field are waiting"} for approval: say whether to accept or cancel.`,
  not_author: "Only the person who requested this change can withdraw it.",
  own_change: "Nobody approves their own change.",
  not_approver: "Your role does not allow you to approve this change.",
  change_decided: "This change is no longer waiting: someone has already answered.",
  own_change_alone: "You are the only person in the company: confirm that you approve your own change.",
  calculated: "This field is calculated: it cannot be typed by hand.",
  not_with_formula: "This setting does not go with a calculated field.",
  formula_not_here: "Only a field placed directly in a record or a linked table can be calculated.",
  formula_pieces: "This calculation cannot be read. Build it with the buttons.",
  formula_sign_missing: "A sign is missing between two values.",
  formula_value_missing: "A value is missing.",
  formula_parenthesis: "A parenthesis is not opened or not closed.",
  formula_too_deep: "Too many calculations inside one another.",
  formula_not_numbers: ({ left, right }) => `Only numbers can be added, subtracted, multiplied and divided. Here: ${formulas.kinds[left]} and ${formulas.kinds[right]}.`,
  formula_kind: ({ expected, found }) => `This takes ${formulas.kinds[expected]}, not ${formulas.kinds[found]}.`,
  formula_result: ({ expected, found }) => `The calculation gives ${formulas.kinds[found]}, but the field expects ${formulas.kinds[expected]}.`,
  formula_guard_personal: "This guard depends on who is signed in, but the result is the same for everyone.",
  formula_chain: ({ max }) => `This calculation follows too many others, one after the other. The maximum is ${max}.`,
  formula_loop: ({ path }) => `This calculation depends on itself: ${path.map(named).join(" → ")}.`,
  formula_personal: ({ field }) => `The field “${named(field)}” tells who someone is: it can only be used in the calculations of its own record.`,
  formula_broken: ({ field, why }) => `The calculation of “${named(field)}” would no longer work: ${why}`,
  number_not_here: "Only a field right in a record or in a linked table can have an automatic number.",
  not_with_number: "This setting does not go with an automatic number.",
  counter_fixed: "The name of a counter never changes: rules use it.",
  counter_unknown: ({ counter }) => `No counter is called “${counter}”.`,
  counter_used: ({ of }) => `The rule of “${named(of)}” counts with this counter: correct it first.`,
  number_rule_wrong: ({ line, detail }) => `The rule is badly written${line ? `, line ${line}` : ""}${detail ? `: ${detail}` : "."}`,
  number_rule_failed: ({ of, detail }) => `The rule of “${named(of)}” gives no number for this record${detail ? `: ${detail}` : "."} An administrator has to correct the rule.`,
  number_given: "The CRM gave this number: it never changes.",
  number_taken: ({ number, record }) => `“${number}” already exists${record ? `: ${record.name}` : ""}.`,
  numbers_taken: ({ count, last }) => `${count} numbers in a row are taken, up to ${last}. The record is not saved. An administrator moves “Next number” on, or corrects the rule if it always gives the same value.`,
  records_numbered: ({ count }) => plural(count, "record already exists and will get a number: to be confirmed.", "records already exist and will get a number: to be confirmed."),
  values_replaced: ({ count }) => plural(count, "value typed by hand would be replaced: to be confirmed.", "values typed by hand would be replaced: to be confirmed."),
  not_maskable: "Only a text field added to a record, with a single value, can be masked.",
  masked_in_reference: "A masked field cannot be in reference data.",
  unmasking: "The values of this field will no longer be masked: to be confirmed.",
  follows_again: ({ consequences }) =>
    `This specialization will follow the rights of the record again, to be confirmed: ${named(consequences)}`,
  mask_typed: "Type the whole value, without the dots.",
  rule_mismatch: "This rule does not suit this type of field.",
  limits_reversed: "The maximum is lower than the minimum: no value would be accepted.",
  unknown_norm: "This format does not exist.",
  norm_exists: ({ name }) => `The format “${name}” already exists: choose it, or change the name.`,
  norm_used: "A field uses this format: it cannot be deleted.",
  pattern_syntax: ({ problem }) => `The rule is not written correctly: ${patternProblems[problem]}`,
  pattern_too_big: "This rule is too heavy to check. Write it in a simpler way.",
  example_refused: "The example does not respect the rule.",
  off_norm: ({ messages, example }) => `${sentence(named(messages))} Example: ${example}`,
  off_format: (refusal) => offFormat(refusal, formats),
  norm_too_slow: "This record has too many values to check at once. Save them in several steps.",
  number_out_of_range: ({ min, max }) =>
    min === null
      ? `At most ${number(max!)}.`
      : max === null
        ? `At least ${number(min)}.`
        : `Between ${number(min)} and ${number(max)}.`,
  date_out_of_range: ({ min, max }) =>
    min === null
      ? `Not after ${day(max!)}.`
      : max === null
        ? `Not before ${day(min)}.`
        : `Between ${day(min)} and ${day(max)}.`,

  already_linked: "This contact is already linked to this account.",
  already_there: "This contact already has it.",

  file_too_big: ({ megabytes }) => `This file is too big: ${number(megabytes)} MB at most.`,
  file_too_heavy: "This file has too much data once it is open. Split it into several ones.",
  file_empty: "This file is empty: it needs a row of titles, then at least one row.",
  file_protected: "This file is protected by a password. Save a copy without one.",
  file_unreadable: "This file cannot be read. Save it as .xlsx or .csv.",
  too_many_rows: ({ max }) => `This file has too many rows: ${number(max)} at most.`,
  too_many_columns: ({ max }) => `This file has too many columns: ${number(max)} at most.`,
  cell_too_long: ({ row, max }) => `A cell of row ${number(row)} is too long: ${number(max)} characters at most.`,
  sheet_missing: ({ name, sheets }) => `This file has no sheet “${name}”. It has: ${list(sheets)}.`,
  no_space_for_file: "There is not enough space left for this file. Nothing was imported.",
  import_exists: ({ name }) => `The import “${name}” already exists.`,
  object_not_filled: "This object cannot be filled by an import.",
  object_gone: "The object that this import fills no longer exists.",
  required_without_column: ({ fields }) => `No column fills what is required: ${quotedAll(fields)}.`,
  field_twice: ({ name }) => `Another column already goes to “${named(name)}”.`,
  column_twice: ({ name }) => `The column “${name}” is there twice.`,
  fixed_gone: ({ name }) => `The value chosen for “${named(name)}” no longer exists: choose another one.`,
  preset_gone: "The preset of this import was deleted: choose another one, or “No preset”.",
  preset_not_offered: "Your profile does not offer this preset: choose another one, or “No preset”.",
  preset_value_gone: ({ preset, name }) => `The preset “${named(preset)}” gives “${named(name)}” a value that no longer exists: correct the preset, choose another one, or “No preset”.`,
  no_column_used: "Say where at least one column goes.",
  nothing_to_fill: "There is no object that you can fill. An import fills the objects made in “Modules”.",
  found_by_nothing: "Say which field the record is found by.",
  never_emptied: "This field is required: an empty cell cannot empty it.",
  word_without_value: ({ word }) => `“${word}” goes to a value that is no longer in the list.`,
  fields_gone: ({ columns }) => `These columns go to a field that no longer exists: ${list(columns)}. Review the settings.`,
  columns_missing: ({ columns }) => `Nothing was imported: the file lacks ${list(columns)}.`,
  sender_gone: "The person or the connection that sent this file no longer has access to the company.",
  import_archived: "This import was removed.",
  import_running: "This import is still working on a file. Wait until it is done.",
  trial_running: "The trial is not over.",
  import_changed: "The settings of this import have changed since. Run it again with the file.",
  nothing_to_import: "This file would not create or change any record.",
  already_imported: "This file was already imported.",
  rows_gone: "What these rows held is no longer kept.",
  nothing_refused: "No row was refused.",
  not_imported_yet: "Import this file first.",
  row_settled: "Someone has just settled this row. Go back to the list of refusals.",
  row_emptied: "What this row held is no longer kept. Send the file again, or give up the row.",
  choice_refused: ({ why }) => `This choice is not possible. ${why ?? ""}`,
  nothing_to_choose: "No row is left to decide.",
  none_looks_like_only_one: "No row to decide looks like a single active record: choose row by row.",
  choose_first: "All the records to create or change have to be decided: choose for at least one row first.",
  confirm_changed: ({ record }) => `The record${record ? ` “${record}”` : ""} has changed since this file.`,
  column_not_used: ({ name }) => `This import does not read the column “${name}”.`,
  masked_column_moved: ({ columns }) => `What this column holds is masked: ${list(columns)}. It now goes to a field that is not: only the person who sent the file can settle these rows.`,
  not_last_run: "Only the last run of an import can be undone.",
  already_undone: "This import is already undone.",
  nothing_to_undo: "This import did not create or change any record.",

  nothing_to_export: "There is nothing to export.",
  too_many_lines: ({ count, most }) => `${number(count)} lines: an export stops at ${number(most)}.`,
  export_running: "Another export is being made. Wait for its file.",
  views_read: () => "Connections read what you are changing: nothing was saved.",
  setting_used: ({ used_by }) =>
    `Some settings use it: ${used_by.map(({ labels }) => `“${named(labels)}”`).join(", ")}. Archive it, or change them first.`,
  guard_key_format: "Key: lowercase letters without accents, digits or underscores.",
  guard_key_taken: ({ key }) => `The key “${key}” is already taken.`,
  guard_exists: ({ name }) => `The guard “${name}” already exists for this type of record.`,
  unknown_guard: "This guard does not exist for this type of record.",
  unknown_record_type: "This type of record does not exist.",
  no_condition: "Add at least one condition.",
  too_many_conditions: ({ max }) => `${number(max)} conditions at most.`,
  too_many_group_levels: ({ max }) => `${number(max)} levels of groups at most.`,
  group_in_relation: "The conditions on a related object are in a single group.",
  chained_relations: "A condition only follows one relation.",
  unknown_condition_group: ({ key }) => `No group of conditions has the key “${key}”.`,
  unknown_information: ({ key }) => `The information “${key}” does not exist.`,
  unknown_relation: ({ key }) => `The relation “${key}” does not exist.`,
  unsuited_comparison: "This comparison does not go with this information.",
  value_needed: "Choose a value.",
  unsuited_value: "Value to fill in or correct.",
  unknown_list_value: ({ key }) => `The value “${key}” does not exist in this list.`,
  no_other_record: "This guard does not compare with another record.",
  other_record_needed: "This guard needs another record, which does not exist here.",

  element_key_format: "Key: lowercase letters without accents, digits or underscores.",
  widget_key_taken: ({ key }) => `The key “${key}” is already taken.`,
  unknown_component: ({ key }) => `The component “${key}” does not exist.`,
  unknown_widget: ({ key }) => `The widget “${key}” does not exist.`,
  unknown_place: ({ key }) => `This component has no place “${key}”.`,
  place_empty: "This place must be filled in.",
  too_many_in_place: ({ max }) => `${number(max)} at most in this place.`,
  unsuited_information: "This kind of information does not go in this place.",
  unsuited_calculation: "This calculation does not go with this information: a sum or an average needs a number.",
  unsuited_order: "Records cannot be sorted by this information.",
  unsuited_setting: "This setting does not exist for this component.",
  button_needed: "Choose what the button triggers.",
  button_value_unsuited: "This value does not suit this field of the event.",
  not_awaited: "Nothing waits for this event on this record any more: it has gone on since. Reload the page.",
  button_value_refused: ({ name }) =>
    `“${named(name)}” does not have a value that the event accepts. Correct the record, or ask whoever set this button.`,
  role_not_allowed: "Only some roles can click this button.",
  steps_needed: "Choose the steps.",
  step_count: ({ min, max }) => `From ${number(min)} to ${number(max)} steps.`,
  object_kept: "It is placed on a page, so it keeps its object.",
  widget_placed: ({ otherwise }) => named(otherwise) || "It is placed on pages. Remove it from there first.",
  confirmation_needed: "It has to be confirmed first.",
  path_not_from_central: "On this page, everything starts from the record shown.",
  path_start_needed: "Choose the object that the path starts from.",
  path_too_long: ({ max }) => `${number(max)} relations at most.`,
  path_leads_elsewhere: "This path does not lead to the object of the widget.",
  single_record_needed: "This widget shows a single record, and this path can give several.",
  report_is_table: "This page only takes reports: “Table” widgets.",
  too_many_section_levels: ({ max }) => `${number(max)} levels of sections at most.`,
  section_inside_itself: ({ key }) => `The section “${key}” cannot be inside itself.`,
  element_twice: ({ key }) => `The key “${key}” is used twice on this page.`,
  too_many_elements: ({ max }) => `${number(max)} elements at most on a page.`,
  tabs_or_content: "A section has either tabs or content, not both.",
  unknown_container: ({ key }) =>
    `No section nor tab of this page has the key “${key}”.`,
  unsuited_container:
    "A tab goes in a section in tabs, a section on the page, in a tab or in another section, and the rest in a section without tabs.",
  widget_kept_away: ({ otherwise }) => named(otherwise),
  unknown_supplied: ({ key }) => `No module supplies “${key}” to this page.`,
  unknown_tab: ({ key }) => `The tab “${key}” does not exist on this page.`,
  unknown_step: ({ key }) => `The step “${key}” does not exist.`,
  no_central_record: "This page shows no record: a guard has nothing to check here.",
  page_key_taken: ({ key, name }) =>
    `The key “${key}” is already that of the page “${named(name)}”. Change the name in English.`,
  page_exists: ({ name }) => `A page of this module is already called “${name}”: choose another name.`,
  unknown_menu_entry: "This entry is no longer in the menu. Choose another one.",
  menu_one_level: "The menu only has one level below the first: choose an entry of the first level.",
  unknown_page: () => "This page no longer exists. Choose another one.",
  page_lacks_object: ({ name }) => `The page “${named(name)}” shows a list of records that does not exist here.`,
  widget_out_of_reach: ({ module }) =>
    module === "base"
      ? "A widget uses the base module: tick it in “Needs”."
      : `A widget uses another module, with the key “${module}”: tick it in “Needs”.`,
  form_out_of_reach: ({ by, module }) =>
    module === "base"
      ? `The module with the key “${by}” does not say that it needs the base module: tick it in its “Needs”, or choose another form.`
      : `This form belongs to the module with the key “${module}”: tick it in “Needs” of the module with the key “${by}”, or choose another form.`,
  layout_format: ({ detail }) => `This part of the page is not written properly: ${detail}`,
  layout_changed: ({ by }) => `${by ?? "Someone"} changed this page in the meantime. Reload it.`,
  widget_changed: ({ by }) => `${by ?? "Someone"} changed a widget of this page in the meantime. Reload it.`,

  code_syntax: ({ line, message }) => `Line ${number(line)}: this code cannot be read (${message}).`,
  code_unknown_place: ({ line, place, places }) =>
    `Line ${number(line)}: ${forms.unknownPlace(place, places)}`,
  code_import_unknown: ({ line, name }) => `Line ${number(line)}: “${name}” is not a file of this form. Add it next to the code: nothing comes from the internet.`,
  code_import_computed: ({ line }) => `Line ${number(line)}: an import gives the name of the file, in quotes.`,
  code_circle: ({ line, name }) => `Line ${number(line)}: “${name}” and this file import each other.`,
  code_draws_nothing: "The code gives no drawing to “widget”.",
  file_name: ({ name }) => `This file name does not work: “${name}”. Letters without accents, digits, and .ts, .js or .mjs at the end.`,
  too_many_files: ({ max }) => `${number(max)} files at most for a form.`,
  code_too_long: ({ max }) => `The code is over the limit: ${number(max / 1_048_576)} MB for all the files.`,
  form_key_taken: ({ key }) => `The key “${key}” is already taken by another form of this module.`,
  form_changed: ({ by }) => `${by ?? "Someone"} changed this form in the meantime. Reload it.`,
  places_used: ({ widgets }) =>
    `Some widgets are concerned: ${enumeration(widgets.map(({ labels }) => `“${named(labels)}”`))}.`,
  action_refused: ({ action }) => `This form is not allowed to do this: ${named(action)}.`,
  code_not_accepted: ({ name }) => `The code of “${named(name)}” is not accepted, or has just changed. Read it again.`,
  code_stopped: "This widget is stopped: its code has changed since it was accepted. Tell an administrator.",

  address_unreadable: "This is not a web address.",
  address_not_public: "This address leads to a private network, or does not exist. The CRM only calls public sites.",
  body_not_written: ({ media }) => `This method expects “${media}” content, which the CRM cannot write.`,
  access_not_known: ({ name }) => `This method asks for an access that the CRM cannot give: ${name}.`,
  external_contract_unknown: "This external contract does not exist, or no longer does.",
  external_method_unknown: "The contract does not have this method, or no longer does.",
  part_out_of_reach: ({ module }) =>
    `This is in ${module === "base" ? "the base module" : `the module with the key “${module}”`}, which is not ticked in “Needs”.`,
  input_taken: ({ key }) => `The record already has a field “${key}”. Change the name in English.`,
  service_script_wrong: ({ line, column }) => `Incorrect script${line === null ? "" : `: error on line ${number(line)}${column === null ? "" : `, column ${number(column)}`}`}.`,
  service_key_taken: ({ key }) => `The key “${key}” is already taken by another service of this module.`,
  part_key_twice: ({ key }) => `The key “${key}” is used twice. Change the name in English.`,
  too_many_parts: ({ max }) => `${number(max)} at most.`,
  unknown_input: ({ key }) => `The service does not take “${key}”.`,
  unknown_output: ({ key }) => `The service does not keep “${key}”.`,
  unknown_service: "This service no longer exists.",
  context_missing: "First choose what the service works on.",
  context_unknown: "What the service works on does not exist, or no longer does.",
  service_changed: "Someone has just changed this service",
  service_in_use: ({ used_by }) => `This service is used by ${uses(used_by)}.`,
  service_needed: ({ used_by }) => `This service could no longer fill in ${uses(used_by)}.`,
  service_unsuited: "To fill in a table, a service only reads and takes a single text.",
  service_out_of_reach: ({ by, module }) =>
    module === "base"
      ? `The module with the key “${by}” has not ticked the base module in “Needs”.`
      : `The module with the key “${by}” has not ticked the one with the key “${module}” in “Needs”.`,
  unknown_fill_target: "A service cannot fill in this table.",
  field_filled_twice: "This field already receives something.",
  storage_secret_unreadable: "The CRM can no longer read the secret of this storage: its key CRM_SECRET_KEY has changed. Put the former key back, or type the secret again below.",
  storage_unexpected: "An error occurred on the machine of the CRM. The details are in the server log.",
  service_silent: "The service does not answer, or too slowly.",
  service_not_public: "The address of the service no longer leads to a public site.",
  service_key_missing: "The access key is missing in this environment.",
  service_site_to_approve: ({ site }) => `The site ${site} is not approved yet: nothing left.`,
  service_key_refused: "The service refuses the access key.",
  service_refuses: ({ status }) => `The service refuses the request (code ${status}).`,
  service_too_large: "The service sends too large an answer.",
  service_unreadable: "The service sends an answer that these settings cannot read.",
  service_script: ({ script, why, line, column }) => {
    const which = { parameters: "of the parameters", body: "of the body", keep: "of what is kept" }[script];
    const at = line === null ? "" : ` (line ${number(line)}${column === null ? "" : `, column ${number(column)}`})`;
    if (why === "data") return `The script ${which} does not work with this information${at}.`;
    if (why === "too_heavy") return `The script ${which} takes too much time or room${at}.`;
    return `The script ${which} is incorrect${at}.`;
  },
  service_unfit: ({ faults }) => {
    if (faults.length === 0) return "The CRM could not compare what is sent with the contract. Nothing was sent.";
    const told = {
      missing: (field: string) => `“${field}” is required, and the script does not give it.`,
      type: (field: string) => `“${field}” is not of the expected type.`,
      unknown: (field: string) => `“${field}” does not exist in the contract.`,
      value: (field: string) => `“${field}” has a value that the contract does not accept.`,
    };
    return faults.map(({ field, wrong }) => told[wrong](field || "the content")).join(" ");
  },
  service_method_gone: ({ method }) => `The contract no longer has the method “${method}”. Nothing was sent.`,
  service_too_many_calls: "Too many calls to services in a short time. Wait a minute.",
  rust_refused: ({ message }) => `“${named(message)}”`,
  rust_crashed: "The service stopped in the middle of its calculation. Nothing was saved.",
  rust_too_long: ({ seconds }) => `The service took more than ${number(seconds)} seconds: it was stopped.`,
  rust_too_much_memory: ({ mebibytes }) => `The service took more than ${number(mebibytes)} MB of memory: it was stopped.`,
  rust_answer_wrong: ({ field }) =>
    field ? `The service did not give “${named(field)}” as announced. Tell its developer.` : "The service did not answer as announced. Tell its developer.",
  rust_values_too_big: "The values given to the service are too long.",
  rust_file_missing: "The file of this service is missing in this CRM. Choose its version again to get it back.",
  rust_file_asks: ({ what }) => `This file asks to get out of its box (${what.join(", ")}). A service of the CRM only calculates.`,
  rust_service_to_choose: ({ services }) => `This package holds several services: ${services.join(", ")}. Choose one.`,
  rust_service_gone: ({ service }) => `This version no longer has the service “${service}”.`,
  rust_change_used: ({ used_by }) => `This version removes what is used by ${uses(used_by)}. Remove it from there first.`,

  automation_key_taken: ({ key, name }) =>
    `The key “${key}” is already that of the automation “${named(name)}” of this module.`,
  automation_exists: ({ name }) => `This module already has an automation “${name}”.`,
  automation_changed: ({ by }) => `${by ?? "Someone"} has just changed this automation`,
  box_missing: "Add at least one box.",
  box_key_taken: ({ key }) => `The key “${key}” is already that of another box.`,
  arrow_twice: "An arrow already leaves this box at this moment.",
  no_such_box: "Choose the box to go to.",
  box_out_of_reach: () => "No arrow leads to this box. Link it to another one, or delete it.",
  return_without_limit: "This arrow goes back. Choose how many times at most, and what comes next.",
  exit_returns: "This leads back again without end. Choose a box that does not come back.",
  box_done_after: ({ rank }) => `This value comes from box ${rank}, which is always done after this one.`,

  // Each rule tells it in the words of the company.
  refused_by_rules: ({ rules }) => rules.map(({ message }) => named(message)).join(" "),
  refusal_rule_exists: ({ name }) => `A rule is already named “${name}”. Choose another name.`,
  unknown_refused_action: "This type of record does not have this action, or no longer does.",
  unknown_refused_field: "This type of record does not have this field, or no longer does.",
  refusal_guard_missing: ({ name }) => `The rule “${named(name)}” uses a guard that does not exist.`,
  relation_type_exists: ({ name }) => `This module already has a type of relation “${name}” between these objects.`,
  relation_type_used: "Records are related with this type, or were. Archive it instead.",
  relation_objects_fixed: "Records are related with this type, or were: its objects no longer change.",
  relation_type_archived: "This type of relation is archived: no more can be added.",
  several_relations: ({ count }) =>
    `Impossible: ${plural(count, "record has", "records have")} several.`,
  relation_out_of_reach: ({ module }) =>
    `This type of relation uses an object of the module “${module}”, which its module has not ticked in “Needs”.`,
  relation_guard_missing: ({ name }) =>
    `The type of relation “${named(name)}” uses a guard that does not exist.`,
  middle_not_own: "Only an object of a module can be in the middle.",
  nothing_in_the_middle: "This type of relation has no object in the middle.",
  relation_off_guard: ({ guard }) => `This record does not meet “${named(guard)}”.`,
  already_related: "This record already has the only relation of this type that it can have.",
  other_already_related: "The other record already has the only relation of this type that it can have.",
  same_relation: "These two records are already related this way.",
  related_to_itself: "A record is not related to itself.",
  related_record_archived: "One of the two records is archived: the relation no longer changes.",
  workflow_key_taken: ({ key, name }) =>
    `The key “${key}” is already that of the workflow “${named(name)}” of this module.`,
  workflow_exists: ({ name }) => `This module already has a workflow “${name}”.`,
  date_rule_changed: ({ by }) => `${by ?? "Someone"} has just changed this date. Reload the page.`,
  unknown_date: "This date field does not exist, or no longer does, for this type of record.",
  invalid_time: "Enter a time, such as 08:00.",
  no_address_there: "No account is linked in this way to this type of record.",
  date_out_of_reach: ({ module }) =>
    `This module does not say that it needs the module “${module}”, which brings these records.`,
  unknown_event_field: "The event does not have this field.",
  date_value_unsuited: "This information does not suit this field of the event.",
  unknown_timezone: "This time zone does not exist.",
  workflow_changed: ({ by }) => `${by ?? "Someone"} has just changed this workflow`,
  start_missing: "Add at least one start.",
  step_missing: "Add at least one step.",
  step_key_taken: ({ key }) => `The key “${key}” is already that of another step.`,
  first_step: "The workflow begins here: this step cannot be deleted.",
  unknown_line: ({ key }) =>
    `Nothing has the key “${key}” here. Take a key that was read, or leave it empty to add something.`,
  trigger_missing: "Choose what leads to this step.",
  condition_missing: "Choose a guard: without it, the next cases would never be tried.",
  button_of_page: "A button is no longer set in a workflow: place a “Button” widget that sends the awaited event on the page.",
  no_such_step: "Choose the step to go to.",
  step_out_of_reach: ({ name }) => `Nothing ever leads to the step “${named(name)}”.`,
  change_of_nothing: "Only a change of the record itself can name a field.",
  same_value: "Choose another value: nothing would change.",
  unknown_event: "This event does not exist for this object. Choose another one.",
  asked_twice: "The button already asks for this field.",
  unknown_field: "This object does not have this field. It may have been deleted.",
  workflow_out_of_reach: ({ module }) =>
    module === "base"
      ? "This module has not ticked the base module in “Needs”."
      : `This module has not ticked the one whose key is “${module}” in “Needs”.`,
  step_changed: ({ step }) =>
    step
      ? `The record has changed step in the meantime. It is now at the step “${named(step)}”.`
      : "The record has changed step in the meantime. This is where it is now.",
  condition_unmet: ({ otherwise }) =>
    otherwise ? sentence(named(otherwise)) : "No case is met: the record stays at its step.",
  record_not_counted: "This workflow waits for no record of this object.",
  records_to_settle: () => "First look at what becomes of the records, and choose.",
  nothing_to_force: "The condition is met: there is nothing to force.",
  newer_version: ({ version }) => `This workflow has moved to version ${version} in the meantime. Check the new step, then try again.`,
  latest_version: "This record already follows the latest version.",
  followed_archived: "This record is archived: it no longer moves forward. Restore it first.",
  action_key_taken: ({ key }) => `The key “${key}” is already that of another action.`,
  service_changed_since: ({ name }) => `“${named(name)}” no longer suits a service in Rust that it calls: a value is missing, or it reads a result that the service no longer gives.`,
  made_after: ({ step, moment, rank }) => {
    const where = workflows.momentOf[moment](named(step));
    return `This value comes from action ${rank} ${where}, which is done after this one. Put it before.`;
  },
  after_expiration: "The step expires before that: give a shorter time, or remove this action.",
  normal_after_expiration: "The step expires before that: give a shorter normal time.",
  never_late: "The workflow ends at this step: no record is ever late there.",
  nothing_later: "This step ends the workflow: nothing can be done there later. Remove this action, or add something that can happen at the step.",
  unknown_source: "This value comes from something that does not exist here. Choose another one.",
  unsuited_source: "This source does not suit this field.",
  unsuited_look: "This format does not go with this information.",
  follows_several: ({ link, instead }) =>
    `“${named(link)}” can lead to several records: nothing would tell which one to follow. ` +
    (instead.length > 0
      ? `Choose ${enumeration(instead.map((one) => `“${named(one)}”`))} instead, which leads to a single one.`
      : "Add a “Link” field to a single record to this type of record, then choose it."),
  follows_another: "This link leads to another type of record than the one to follow.",
  not_single: ({ name }) => `Two records can have the same value in “${named(name)}”: nothing would tell which one to move forward.`,
  unlike_fields: "These two fields are not of the same type.",
  no_fixed_record: "A setting never names a given record or person. Choose where it comes from.",
  nobody_there:
    "This field receives the person who makes the passage. Nobody did, and this field is required.",
  nobody_free: "Nobody is free in the team, and this field is required.",
  too_many_days: ({ max }) => `${number(max)} days at most.`,
  action_failed: (details) =>
    actionFailed(details, {
      passage: (step) => `The record could not go to “${step}”.`,
      notMade: (object, name) =>
        name ? `The record “${name}” (${object}) was not created.` : `The record (${object}) was not created.`,
      failed: (rank, service) => `Action ${rank}, “${service}”, failed.`,
      field: (field, why) => `Field “${field}”: ${why}`,
      nothingKept: "Nothing was saved.",
    }),
  webhook_name_taken: "A webhook service already has this name.",
  contract_address: "Type a complete web address, starting with https://, without a password.",
  contract_not_public: "This address does not lead to a public site.",
  contract_silent: "The site does not answer at this address, or too slowly.",
  contract_refused: ({ status }) =>
    status === 404 ? "There is nothing at this address." : `The site refuses to give the contract (code ${status}).`,
  contract_too_large: ({ max }) => `This contract is too large: ${number(max / 1_048_576)} MB at most.`,
  contract_unreadable: ({ line, column }) =>
    line === null
      ? "This contract cannot be read: it is neither JSON nor YAML."
      : `This contract cannot be read: error on line ${number(line)}${column === null ? "" : `, column ${number(column)}`}.`,
  contract_too_complex: "This contract is too complex to be read.",
  contract_version: ({ found }) =>
    found === null
      ? "This is not an OpenAPI contract. An OpenAPI 3.1 contract is needed."
      : `This contract is in version ${found}. An OpenAPI 3.1 contract is needed.`,
  contract_without_webhook: "This contract describes no webhook.",
  calls_version: ({ found }) =>
    found === null
      ? "This is not an OpenAPI contract. An OpenAPI 3.0 or 3.1 contract is needed."
      : `This contract is in version ${found}. An OpenAPI 3.0 or 3.1 contract is needed.`,
  contract_without_method: "This is not a usable OpenAPI contract: it describes no method to call.",
  contract_without_site: "This contract names no site that the CRM can call. A complete address is needed, in https.",
  script_object_unknown: ({ object }) => `The script reads a record of the object “${object}”, which does not exist.`,
  script_object_out_of_reach: ({ object, module }) =>
    `The script reads a record of the object “${object}”, but this module has not ticked ${module === "base" ? "the base module" : `the one with the key “${module}”`} in “Needs”.`,
  category_exists: ({ name }) => `There is already a category named “${name}”.`,
  unknown_category: "This category no longer exists. Choose another one.",
  external_contract_name_taken: "A contract with this name is already in this module.",
  external_contract_changed: "Someone saved this contract in the meantime.",
  site_unknown: "Choose one of the sites of the contract.",
  site_to_choose: ({ sites }) => `Say which of these sites to call: ${sites.join(", ")}.`,
  contract_part_missing: ({ part }) => `This contract refers to a part that cannot be found: ${part}.`,
  contract_too_scattered: ({ max }) => `This contract refers to too many files: ${number(max)} at most.`,
  unknown_contract: "This contract is no longer in “Incoming contracts”.",
  unknown_method: ({ name }) => `The contract has no method “${name}”.`,
  identifier_script: ({ method, line, column }) =>
    `The identifier of ${method} has an incorrect expression${line === null ? "" : `: error on line ${number(line)}${column === null ? "" : `, column ${number(column)}`}`}.`,
  identifier_changes: ({ method }) =>
    `The identifier of ${method} would change with each message: it reads the time, a random value or a field specific to each message.`,
  unknown_model: "A GDPR mark is on a property that the contract does not have.",
  contract_not_read: "Read the contract of this address first.",
  contract_name_taken: "A contract with this name is already in “Incoming contracts”.",
  contract_used: ({ used_by }) => `This contract is used by ${uses(used_by)}.`,
  webhook_method_used: ({ method, used_by }) => `The method ${method} is used by ${uses(used_by)}. Remove it from there first.`,
  transaction_exists: ({ module }) => `This method already has a transaction${module ? `, in the module “${named(module)}”` : ""}.`,
  transaction_changed: ({ by }) => `${by ?? "Someone"} has just changed this transaction. Reload the page.`,
  transaction_method: "No service exposes this method.",
  transaction_without_step: "Add at least one step.",
  transaction_too_long: ({ max }) => `Too many steps: ${number(max)} at most.`,
  transaction_table: "Choose a table of this module.",
  transaction_parent: ({ object }) => `A step before has to save the record “${named(object)}”.`,
  transaction_message: "This text is not a message: it has to be a JSON object, between braces.",
  transaction_message_too_large: ({ max }) => `This message is too large: ${number(max / 1_048_576)} MB at most.`,
  transaction_message_other: ({ method }) => `This message is for another method: “${method}”.`,
  transaction_missing: "Only the rows of a linked table can be missing: choose a linked table, or keep them.",
  transaction_key: "This field cannot be a key. Choose a field with a single value that still exists.",
  transaction_script: ({ line, column }) => `The script is not correct${line === null ? "" : `: error on line ${number(line)}${column === null ? "" : `, column ${number(column)}`}`}.`,
  transaction_reads: ({ name }) => `The script reads “${name}”, which does not exist here. It can read event and the steps before.`,
  webhook_service_used: ({ used_by }) => `This service is used by ${uses(used_by)}. Remove it from there first.`,
  webhook_versions_full: ({ max }) => `A service has ${number(max)} versions at most. Delete the oldest one first.`,
  webhook_last_version: "This is the only version of this service. Delete the service instead.",
  webhook_sender_missing: ({ methods }) => `The key of the transaction of these methods does not say who sends: ${list(methods)}. Say whether the sender should be added.`,
  webhook_same_contract: "This contract is the same as that of the current version.",
  transactions_to_review: ({ transactions }) => `Transactions to review before you finish: ${uses(transactions)}.`,
  webhook_service_changed: "Someone has just changed this service. Reload the page.",
  sender_format: ({ max }) =>
    `This key can have small letters without accents, figures and dashes: ${number(max)} characters at most.`,
  sender_taken: "Another service has this sender, or had it. Choose another one.",
  retention_days: ({ min, max }) => `Between ${number(min)} and ${number(max)} days. A message is never kept for ever.`,
  retention_too_long: ({ max }) => `${plural(max, "day", "days")} at most: this is the company's limit.`,
  retention_too_long_for: ({ service, max }) => `The service ${service} keeps its messages longer than the company's limit, ${plural(max, "day", "days")}.`,
  retention_confirm: ({ messages: { count } }) => `This change concerns ${plural(count, "message already received", "messages already received")}.`,
  retention_above: ({ services }) => `These services keep their messages longer: ${services.map(({ name }) => name).join(", ")}.`,
  header_format: "This is not the name of a header: letters, figures and dashes, without spaces.",
  secret_too_short: ({ min }) => `Too short: at least ${number(min)} characters.`,
  only_in_automations: "Only an automation can wait. In a workflow, use the delay of an arrow.",
  unknown_automation: "This automation no longer exists. Choose another one.",
  automation_loop: ({ automation, with: others }) =>
    others.length > 0
      ? `The automation “${named(automation)}” and ${enumeration(others.map((one) => `“${named(one)}”`))} keep starting one another: it was stopped before starting again. Add a condition to the start of one of them.`
      : `The automation “${named(automation)}” keeps starting itself again: it was stopped before starting again. Add a condition to its start.`,
  box_failed: ({ service, on, why }) =>
    [
      `“${named(service)}” failed.`,
      on ? `Field “${named(on)}”: ${why}` : why,
      "Nothing is planned for that: the automation stopped there.",
    ].join(" "),
  service_result_unknown: "The CRM stopped or got no answer during the call: nobody knows whether the service acted. Check with the service.",
  run_ended: "This automation is no longer in progress.",
  several_records: "Several records match. Nothing was written.",
  run_archived: "The record is archived: the automation stopped.",
  workflow_loop: ({ to, with: others = [] }) =>
    others.length > 0
      ? `This workflow and ${enumeration(others.map((one) => `“${named(one)}”`))} keep starting one another: it was stopped before going back to the step “${named(to)}”. Add a condition to the start or to the actions of one of them.`
      : `The workflow keeps starting itself again: it was stopped before going back to the step “${named(to)}”. Add a condition to its start or to its actions.`,

  preset_exists: ({ name }) => `The preset “${name}” already exists for this object.`,
  unknown_preset_object: "This object cannot have presets.",
  unknown_preset: "This preset no longer exists. Reload the page.",
  unsuited_preset_source: "This source does not suit this field.",
  several_default_presets: "Only one default preset for each object.",

  // The public forms.
  public_form_changed: ({ by }) => `${by ?? "Someone"} changed this form in the meantime. Reload the page.`,
  public_form_key_taken: ({ key }) => `Another form already has the key “${key}”. Change its name in English.`,
  records_out_of_reach: () => "This module does not say that it needs that of these records.",
  field_not_asked: "This field does not exist, or a visitor cannot be asked for it.",
  field_repeated: "This field is already asked, or already filled in automatically.",
  nothing_asked: "A form asks at least one question.",
  unknown_duplicate_rule: "These records do not have this exact duplicate rule.",
  site_format: "Address of a site expected, without a page: https://www.example.com",
  page_format: "Address of a page expected: https://www.example.com/thanks",
};

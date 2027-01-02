/** Every reason the server has to refuse something. */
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
  unreachable: "Le serveur ne répond pas. Vérifiez votre connexion, puis réessayez.",
  unreadable: "Le serveur ne répond pas correctement. Réessayez dans un instant.",
  internal: "Le serveur a rencontré un problème. Réessayez dans un instant.",
  unavailable: "Cette entreprise est indisponible pour le moment. Réessayez dans un instant.",
  unfinished: "La connexion n'a pas abouti. Recommencez.",
  unauthorized: "Votre session est terminée. Reconnectez-vous.",
  forbidden: "Vous n'avez pas le droit de faire cela.",
  too_many_attempts: "Trop d'essais. Attendez quelques minutes, puis réessayez.",
  too_many_calls: "Trop d'appels en une minute. Attendez un instant, puis réessayez.",
  too_slow: "La réponse est trop longue à préparer. Demandez-en moins à la fois, ou réessayez dans un instant.",
  identity_provider: "Le service de connexion n'a pas répondu comme prévu. Réessayez.",
  not_found: "Introuvable. Cet élément a peut-être été supprimé.",
  invalid: "Cette valeur est refusée.",
  conflict: "Un changement a été fait entre-temps. Rechargez la page.",
  bad_request: "La demande n'a pas été comprise. Rechargez la page, puis recommencez.",
};

export const permissions: PermissionTexts = {
  "schemas.write": "personnaliser les propriétés des fiches",
  "schemas.create_modules": "créer des modules",
  "guards.write": "créer et modifier les guards",
  "feed.read": "lire les données pour les rapports",
  "views.export": "exporter vers un tableur",
  "imports.run": "importer un fichier Excel ou CSV",
  "relations.write": "ajouter et modifier les types de liaison",
  "workflows.force": "forcer une étape d'un workflow",
  "presets.write": "créer et modifier les presets",
  "accounts.read": "voir les comptes",
  "accounts.write": "modifier les comptes",
  "accounts.archive": "archiver les comptes",
  "accounts.merge": "fusionner les comptes",
  "contacts.read": "voir les contacts",
  "contacts.write": "modifier les contacts",
  "contacts.archive": "archiver les contacts",
  "contacts.merge": "fusionner les contacts",
  "api.connect_agent": "connecter un agent",
  "api.create_key": "créer une clé d'API",
  "api.manage_connections": "gérer les connexions API",
  "reports.create": "créer des rapports",
  admin: "administrer l'entreprise",
  member: "être membre de l'entreprise",
  manage_site: "administrer le CRM",
};

/** What else comes with some of them. */
export const permissionHelp: Partial<PermissionTexts> = {
  "schemas.create_modules":
    "Il peut aussi enregistrer une version dans un environnement de test. Appliquer en production reste à l'administrateur.",
  "feed.read":
    "Il peut donner à un logiciel comme Excel une clé qui lit ce qu'un administrateur a choisi d'exposer, parmi les fiches qu'il voit lui-même.",
  "views.export":
    "Il peut emporter dans un fichier Excel ce que les listes et les tableaux lui montrent. Un fichier ne suit plus aucun droit.",
  "imports.run":
    "Il règle des imports et les relance, sans dépasser ses autres droits : il ne remplit que les objets qu'il peut modifier.",
  "relations.write":
    "En production aussi, tout de suite et sans version. Relier deux fiches ne demande que le droit de modifier la fiche.",
  "workflows.force":
    "Il fait passer une fiche à l'étape suivante sans que la condition soit remplie, en donnant une raison. Si le bouton est réservé à certains rôles, il lui en faut un.",
  "api.connect_agent":
    "Il peut laisser un agent, comme Claude, travailler à sa place, sans dépasser ses propres droits.",
  "api.create_key":
    "Il peut donner à un autre logiciel une clé qui travaille à sa place, sans dépasser ses propres droits. Une clé se copie et se transmet.",
  "api.manage_connections":
    "Il peut voir les connexions API de toute l'entreprise, et les couper.",
  "reports.create":
    "Il crée ses rapports dans Superset. Il n'y voit que les fiches et les champs qu'il voit dans le CRM.",
};

/** What is wrong in a regular expression. */
const patternProblems: Record<PatternProblem, string> = {
  class_unclosed: "un crochet « [ » n'est pas fermé.",
  group_unclosed: "une parenthèse « ( » n'est pas fermée.",
  group_unopened: "une parenthèse « ) » n'est pas ouverte.",
  repetition: "une répétition entre accolades « { } » n'est pas correcte.",
  nothing_to_repeat: "« * », « + », « ? » ou « { » ne suit rien à répéter.",
  range: "entre crochets, un intervalle est à l'envers, comme « 9-0 ».",
  escape: "une barre « \\ » est suivie d'un signe inconnu.",
  unsupported: "elle utilise une écriture que le CRM n'accepte pas, comme « (?= » ou « \\1 ».",
  other: "le CRM ne la comprend pas.",
};

const day = (date: string) => (date === "today" ? "aujourd'hui" : `le ${calendarDate(date)}`);

/** What leads from a module to another one. */
function thing(use: ModuleUse): string {
  if ("field" in use) return `le champ « ${named(use.field)} »`;
  if ("table" in use) return `la table « ${named(use.table)} »`;
  if ("page" in use) return `la page « ${named(use.page)} »`;
  if ("guard" in use) return `le guard « ${named(use.guard)} »`;
  if ("screen" in use) return `l'écran « ${named(use.screen)} »`;
  if ("form" in use) return `la forme « ${named(use.form)} »`;
  if ("fill" in use) return `le remplissage de « ${named(use.fill)} »`;
  if ("workflow" in use) return `le workflow « ${named(use.workflow)} »`;
  if ("automation" in use) return `l'automatisme « ${named(use.automation)} »`;
  if ("transaction" in use) return `la transaction « ${named(use.transaction)} »`;
  if ("public_form" in use) return `le formulaire public « ${named(use.public_form)} »`;
  if ("date_rule" in use) return `la date « ${named(use.date_rule)} » d'un évènement`;
  if ("duplicate_rule" in use) return `la règle de dédoublonnage « ${named(use.duplicate_rule)} »`;
  if ("service" in use) return `le service « ${named(use.service)} »`;
  return `le widget « ${named(use.widget)} »`;
}

const uses = (all: Usage[]) => enumeration(all.map(({ labels }) => `« ${named(labels)} »`));
const things = (uses: ModuleUse[]) => enumeration(uses.map(thing));
const quotedAll = (all: Labels[]) => enumeration(all.map((one) => `« ${named(one)} »`));

/** Without a name, that of the program. */
const owner = (by: Labels | null) => (by ? `le module « ${named(by)} »` : "le module de base");

export const reasons: ReasonTexts = {
  required: "À remplir.",
  too_long: ({ max }) => `${number(max)} caractères au maximum.`,
  forbidden_character: "Contient un caractère interdit.",
  invalid_email: "Cette adresse e-mail n'est pas valide.",
  out_of_range: ({ min, max }) => `Entre ${number(min)} et ${number(max)}.`,
  record_changed: "Quelqu'un d'autre a modifié cette fiche entre-temps.",
  list_changed: "La liste a changé entre-temps. Recommencez.",
  message_not_in_error: "Ce message n'est plus en erreur : il vient d'être rejoué, traité ou abandonné.",
  message_replaying: "Ce message est en train d'être rejoué.",
  message_anonymised: "Ce message a été anonymisé : il ne peut plus être rejoué.",
  message_erased: "Ce message a été effacé : il ne peut plus être rejoué.",
  chain_too_long: ({ max }) =>
    `Trop de réactions en chaîne : ${number(max)} au maximum. Vérifiez que des workflows ne se relancent pas entre eux.`,
  missing_permission: ({ permission }) =>
    // Those about the objects of a company have no name here.
    permission in permissions
      ? `Il vous manque ce droit : ${permissions[permission as keyof PermissionTexts]}.`
      : failures.forbidden,
  invalid_tenant: "Cette entreprise n'existe pas.",
  missing_tenant: "Il faut dire de quelle entreprise il s'agit.",
  other_tenant_token: "Cet accès est réservé à une autre entreprise.",
  no_access: "Votre connexion n'ouvre pas cette entreprise.",
  single_tenant_session: "Votre connexion n'ouvre qu'une seule entreprise.",
  last_administrator: "Il faut garder au moins un administrateur.",
  unknown_role: "Ce rôle n'existe pas.",
  unknown_profile: "Ce profil n'existe pas.",
  unknown_team: "Cette équipe n'existe pas.",
  team_named: "Des fiches ont cette équipe : dites laquelle la remplace, ou aucune.",
  not_in_team: "Cette personne n'est pas dans l'équipe de ce champ.",
  several_ticked: ({ count }) =>
    `${plural(count, "fiche a", "fiches ont")} plusieurs lignes cochées : confirmez que seule la plus récente le reste.`,
  always_one: "Une ligne doit toujours l'avoir : cochez-en une autre.",
  replacement_needed: "Dites quelle ligne la remplace.",
  unknown_replacement: "Cette ligne ne peut pas la remplacer.",
  opens_records: ({ count }) =>
    `${count} ${Number(count) === 1 ? "fiche va s'ouvrir" : "fiches vont s'ouvrir"} aux personnes désignées : confirmez-le.`,
  unknown_member: "Cette personne n'est pas membre de l'entreprise.",
  absence_over: "Ce jour est déjà passé.",
  owner_out_of_sight:
    "Vous ne verriez plus cette fiche. Choisissez-vous, ou quelqu'un dont vous voyez les fiches.",
  unknown_permission: ({ name }) => `Le droit « ${name} » n'existe pas.`,
  role_name_taken: "Un rôle porte déjà ce nom.",
  profile_name_taken: "Un profil porte déjà ce nom.",
  team_name_taken: "Une équipe porte déjà ce nom.",
  access_profile_name_taken: "Un de vos profils d'accès porte déjà ce nom.",
  nothing_allowed: "Cochez au moins un droit : sans cela, ce profil d'accès ne permettrait rien.",
  accesses_for_people: "Une application n'a pas accès aux connexions ni aux profils d'accès : seule la personne les gère.",
  last_access_profile: "C'est votre dernier profil d'accès, et des connexions l'utilisent. Créez-en un autre, ou coupez-les d'abord.",
  unknown_access_profile: "Ce profil d'accès n'existe plus. Choisissez-en un autre.",
  last_day_over: "Choisissez aujourd'hui ou un jour à venir.",
  reports_for_a_year: ({ latest }) => `Une clé qui lit les données pour les rapports dure un an au plus : choisissez une fin au plus tard le ${calendarDate(latest)}.`,
  reports_need_key: "Ces données ne se lisent qu'avec une clé d'API.",
  unknown_exposed_object: "Cet objet n'existe pas, ou ne peut pas être exposé.",
  unknown_exposed_column: ({ name }) => `La colonne « ${name} » n'existe plus. Rechargez la page.`,
  view_key_format: "Utilisez des lettres minuscules sans accent, des chiffres et « _ », en commençant par une lettre.",
  view_key_taken: ({ key }) => `Le nom technique « ${key} » est déjà pris par un objet ou une autre vue.`,
  report_view_exists: ({ name }) => `Une autre vue s'appelle déjà « ${name} ».`,
  view_guard_about_me:
    "Ce guard contient « est moi » : ce qui sort changerait selon le propriétaire de la clé. Choisissez-en un autre.",
  report_tool_stopped:
    "Superset ne répond pas. Le reste du CRM fonctionne : réessayez dans quelques minutes.",
  no_report_readers:
    "Le serveur de cette base ne laisse pas le CRM créer les comptes de lecture des rapports. Demandez à l'administrateur du CRM.",
  snowflake_account_format: "Indiquez le nom du compte, par exemple « monorg-moncompte », ou son adresse en snowflakecomputing.com.",
  snowflake_name_format: "Utilisez des lettres sans accent, des chiffres et « _ », en commençant par une lettre.",
  snowflake_not_linked: "Aucun compte Snowflake n'est relié.",
  snowflake_not_tried: "Testez d'abord la connexion.",
  snowflake_silent: "Snowflake ne répond pas. Vérifiez le nom du compte.",
  snowflake_closed: ({ message }) => "Snowflake refuse l'accès au CRM. Vérifiez que le script a été exécuté." + (message && ` (${message})`),
  snowflake_refuses: ({ code, message }) => `Snowflake a refusé la demande : ${message} (${code})`,
  snowflake_unread: "Le CRM n'a pas réussi à préparer les données.",
  view_guard_missing: ({ name }) => `La vue « ${named(name)} » utilise un guard qui n'est pas là.`,
  invalid_agent_request: "Cette demande n'est pas valable. Rien n'a été autorisé. Recommencez depuis l'application.",
  key_in_address: "Une clé ne s'écrit jamais dans une adresse : envoyez-la dans l'en-tête Authorization. Coupez celle-ci, et créez-en une autre.",
  for_screens: () => "Cette adresse est réservée aux écrans du CRM. Une application appelle celles qui commencent par /api/v1.",
  already_member: "Cette personne a déjà accès à l'entreprise.",
  already_administrator: "Cette personne administre déjà ce compte client.",
  already_invited: "Une invitation attend déjà cette personne. Annulez-la pour en créer une autre.",
  slug_taken: ({ free }) =>
    `Cette adresse est déjà prise.${free ? ` Essayez par exemple ${free}.` : ""}`,
  slug_reserved: "Cette adresse est réservée.",
  slug_format: "De 2 à 40 caractères : minuscules sans accent, chiffres et tirets.",
  culture_required: "Gardez au moins une langue.",
  closed_culture: "Cette langue n'est pas ouverte dans l'entreprise.",
  level_out_of_range: ({ least, most }) => `Choisissez un niveau de ${least} à ${most}.`,
  levels_reversed: "La plus petite case ne peut pas être plus grande que la plus grande.",
  not_geojson: ({ line }) => line > 0 ? `Ce fichier n'est pas du GeoJSON lisible : il s'arrête à la ligne ${number(line)}.` : "Ce fichier n'est pas du GeoJSON.",
  no_contour: "Ce fichier n'a aucun contour : seulement des points ou des lignes, ou rien.",
  other_coordinates: ({ system }) => `Ce fichier n'est pas en latitude et longitude${system ? ` (il annonce ${system})` : ""}. Exportez-le en WGS 84 (EPSG:4326).`,
  no_space_for_zones: "Il ne reste pas assez de place pour ce fichier.",
  property_missing: ({ name }) => `Le fichier n'a pas de propriété « ${name} ».`,
  identifier_missing: "Dites quelle propriété est l'identifiant des zones.",
  role_taken: "Une seule propriété peut être l'identifiant, et une seule le nom.",
  property_name_taken: "Une autre propriété a déjà ce nom.",
  zone_set_name_taken: "Un autre référentiel a déjà ce nom.",
  zones_not_ready: "Les cases de ce fichier se calculent encore.",
  no_zone_ready: "Aucune zone n'est prête à être enregistrée.",
  zone_file_changed: "Ce fichier a déjà été enregistré ou remplacé.",
  unknown_country: "Pays inconnu.",
  unknown_currency: "Devise inconnue.",
  currency_not_accepted: "Cette devise n'est pas acceptée par l'entreprise.",
  reference_currency: "C'est la devise de référence. Mettez-en d'abord une autre en référence.",
  already_installed: "Le CRM est déjà installé. Connectez-vous.",
  password_length: ({ min, max }) => `De ${number(min)} à ${number(max)} caractères.`,
  wrong_credentials: "E-mail ou mot de passe incorrect.",
  code_expected: "Entrez aussi votre code.",
  wrong_code: "Ce code n'est pas bon. Il change toutes les 30 secondes : prenez le dernier.",
  code_key_expired: "Cette image a expiré. Recommencez pour en avoir une autre.",
  code_required: "Cette entreprise exige un code en plus du mot de passe.",
  provider_required: ({ provider }) => `On n'entre dans cette entreprise qu'avec ${provider}.`,
  own_entrance_first: "Entrez d'abord une fois avec ce service et activez votre code : sinon, vous pourriez vous enfermer dehors.",
  provider_imposed: "On n'entre dans cette entreprise qu'avec ce service. Permettez d'abord d'entrer autrement.",
  unknown_person: "Personne n'a cette adresse e-mail.",
  no_code: "Cette personne n'a pas de code.",
  invalid_challenge: "La connexion n'a pas abouti. Recommencez.",
  invalid_invitation: "Cette invitation n'est plus valable.",
  invalid_password_link: "Ce lien ne sert plus. Il durait 1 heure et ne servait qu'une fois.",
  invalid_address: "Une adresse complète est attendue, qui commence par https:// : sans mot de passe ni paramètre.",
  no_general_address: "Le CRM ne connaît pas sa propre adresse : il ne peut pas envoyer de lien.",
  no_mailer: "Le CRM n'envoie pas d'e-mails pour le moment.",
  storage_taken: "Un autre CRM garde déjà ses sauvegardes ici. Choisissez un espace réservé à celui-ci.",
  invalid_color: "Une couleur est attendue, comme #1b7a43.",
  not_a_picture: "Une image PNG ou JPEG est attendue.",
  file_too_large: ({ max }) => `Fichier trop lourd : ${fileSize(max)} au plus.`,
  file_kind_refused: "Ce type de fichier n'est pas accepté. Un programme, un script ou une page web est toujours refusé.",
  not_that_kind: ({ extension }) => `Ce fichier n'est pas un ${extension.toUpperCase()}.`,
  file_with_macros: "Ce document contient des macros, qui sont de petits programmes. Enregistrez-le sans elles.",
  empty_file: "Ce fichier est vide.",
  images_only: "Ce champ n'accepte que des images.",
  documents_only: "Ce champ n'accepte que des documents, pas des images.",
  file_gone: "Ce fichier n'existe plus.",
  files_unavailable: "Les fichiers ne sont pas accessibles pour le moment. Prévenez votre administrateur.",
  disk_full: "Il n'y a plus de place. Prévenez votre administrateur.",
  already_joined: "Vous avez déjà accès à cette entreprise. Connectez-vous.",
  account_exists: "Un compte existe déjà avec cet e-mail. Entrez son mot de passe.",
  no_password: "Cet e-mail se connecte sans mot de passe. Demandez-en un au support du CRM, puis rouvrez ce lien.",
  not_installed: "Le CRM n'est pas encore installé. Son administrateur doit d'abord créer son compte.",
  terms_not_accepted: "Acceptez les conditions générales d'utilisation pour créer votre compte.",
  terms_outdated: "Les conditions viennent de changer. Lisez la nouvelle version, puis acceptez-la.",
  terms_to_accept: "Acceptez les conditions d'utilisation pour continuer.",
  legal_information_missing: ({ fields }) =>
    `Il manque dans ce texte : ${list(fields.map((field) => legal.fields[field]))}.`,
  legal_text_changed: "Quelqu'un vient de modifier ce texte. Rechargez la page pour voir sa version.",
  email_taken: "Un accès existe déjà avec cet e-mail. Connectez-vous.",
  customer_exists: "Vous avez déjà un compte client.",
  no_resources: "Votre compte client n'a pas encore de ressources. L'administrateur du CRM doit lui en attribuer.",
  tenant_limit_reached: ({ max }) => `Votre compte client a atteint sa limite : ${plural(max, "entreprise", "entreprises")}.`,
  space_full: "Votre compte client n'a plus d'espace pour une nouvelle entreprise. Demandez-en à l'administrateur du CRM.",
  entry_blocked: "La saisie est bloquée : l'espace de l'entreprise est plein. Vous pouvez encore consulter et supprimer.",
  providers_disabled: "La connexion par un autre service n'est pas activée sur ce CRM.",
  unknown_provider: "Ce service de connexion n'existe pas ou n'est plus actif.",
  provider_name_taken: "Un service de connexion porte déjà ce nom.",
  no_provider_there: "Aucun service de connexion ne répond à cette adresse.",
  identity_taken: "Cette identité est déjà liée à une autre personne.",
  email_domain_format: ({ name }) => `« ${name} » n'est pas un domaine d'e-mail. Exemple : norelia.fr`,
  email_domain_taken: ({ name, provider }) => `Les e-mails de ${name} vont déjà vers ${provider}.`,
  secret_refused:
    "Le service de connexion refuse ce secret. Il a peut-être expiré, ou il a été mal recopié. Chez Microsoft, il faut sa « Valeur », pas son « ID ».",
  provider_not_tested: "Testez d'abord cette connexion.",
  only_entrance:
    "Aucun administrateur ne pourrait plus entrer. Un administrateur doit d'abord avoir un mot de passe ou un autre service.",
  other_tenant_invitation: "Cette invitation concerne une autre entreprise.",
  invited_email_expected: "Connectez-vous avec l'adresse e-mail qui a été invitée.",
  sign_in_expired: "Cette connexion a expiré. Recommencez.",
  host_format: "Un nom de domaine est attendu, comme yoops.org.",
  site_name_format: ({ name }) =>
    `« ${name} » n'est pas possible : minuscules sans accent, chiffres et tirets.`,
  too_many_names: ({ max }) => `${number(max)} noms au maximum.`,
  site_name_used: ({ name, tenant }) => `« ${name} » est déjà l'adresse de ${tenant}.`,
  no_secret_key:
    "Le CRM ne peut pas garder de mot de passe : il a démarré sans clé de chiffrement (CRM_SECRET_KEY).",
  registry_name_taken: "Un registre porte déjà ce nom.",
  registry_exists: ({ name }) => `Cette adresse est déjà autorisée sous le nom « ${name} ».`,
  registry_address_format: "Une adresse de registre est attendue, comme ghcr.io/exemple.",
  registry_not_https: "L'adresse doit être en https : ce qui en vient doit être protégé.",
  registry_not_there: "Aucun registre à cette adresse.",
  registry_silent: "Le registre ne répond pas.",
  registry_not_public:
    "Cette adresse mène à un réseau interne. Seul un réglage du serveur peut l'autoriser (CRM_REGISTRY_ALLOW_PRIVATE_NETWORK).",
  registry_key_refused: "Le registre refuse la clé.",
  registry_refuses: ({ status }) => `Le registre refuse la demande (code ${status}).`,
  registry_unreadable: "Le registre envoie une réponse incomplète ou que le CRM ne sait pas lire.",
  registry_in_use: ({ count }) =>
    `${plural(count, "service vient", "services viennent")} de ce registre : rien ne peut changer.`,
  registry_uses_unknown: ({ count }) =>
    `${plural(count, "entreprise ne répond pas", "entreprises ne répondent pas")} : impossible de savoir si ce registre leur sert. Réessayez plus tard.`,
  registry_gone: "Ce registre n'est plus autorisé.",
  package_format: "Un nom de paquet est attendu : lettres minuscules, chiffres, tirets et /.",
  package_outside: ({ address }) => `Ce paquet n'est pas dans ce qui est autorisé (${address}).`,
  package_missing: "Ce paquet ou cette version n'existe pas dans le registre.",
  package_private:
    "Le registre ne laisse pas lire ce paquet : il n'existe pas, ou il demande une clé.",
  package_not_service: "Ce paquet ne contient pas un service du CRM.",
  package_too_big: ({ max }) => `Ce fichier est trop gros : ${number(max)} Mo au maximum.`,
  version_format: "Un numéro de version est attendu, comme 1.4.0.",
  server_name_taken: "Une connexion porte déjà ce nom.",
  server_exists: ({ name }) =>
    `Ce serveur est déjà connecté sous le nom « ${name} ».`,
  server_host_format:
    "Une adresse seule est attendue, comme db.exemple.fr, sans https:// ni port.",
  server_unreachable: "Aucun serveur PostgreSQL ne répond à cette adresse et à ce port.",
  server_unencrypted:
    "Ce serveur n'accepte pas de connexion chiffrée. Activez SSL dans PostgreSQL.",
  server_refuses:
    "Le serveur refuse l'entrée. Vérifiez l'utilisateur, le mot de passe, et que le serveur accepte les connexions du CRM.",
  server_fails: ({ code }) =>
    `Le serveur a répondu par une erreur (code PostgreSQL ${code}).`,
  server_cannot_create: "Cet utilisateur n'a pas le droit de créer des bases (CREATEDB).",
  server_too_old: ({ found, min }) =>
    `Ce serveur a PostgreSQL ${found}. Il faut la version ${min} ou une plus récente.`,
  server_in_use: ({ count }) =>
    `Ce serveur contient encore ${plural(count, "base", "bases")}. Il ne peut pas être retiré.`,
  server_allocated: ({ count }) =>
    `Ce serveur est attribué à ${plural(count, "compte client", "comptes clients")}. Il ne peut pas être retiré.`,
  server_gone: "Ce serveur vient d'être retiré. Choisissez-en un autre.",
  server_lacks_databases: ({ count }) =>
    `À cette adresse, il manque ${plural(count, "base d'entreprise", "bases d'entreprises")}.`,
  main_server: "C'est le serveur du CRM lui-même : sa connexion ne change pas ici.",

  repository_address: "Une adresse qui commence par https:// est attendue, sans mot de passe dedans.",
  repository_unreachable: "Rien ne répond à l'adresse du dépôt git.",
  repository_not_found: "Aucun dépôt git à cette adresse, ou la clé ne permet pas de le voir.",
  repository_key_refused: "La clé d'accès est refusée. Elle a peut-être expiré, ou elle a été mal recopiée.",
  repository_read_only: "La clé permet de lire, mais pas d'écrire. Chez votre service git, donnez-lui le droit d'écrire dans ce dépôt.",
  repository_used: "Ce dépôt contient déjà des versions de réglages. Prenez-en un autre, vide.",
  repository_branch: "Ce nom de branche n'est pas possible. Prenez des lettres sans accent, des chiffres, des tirets ou des points.",
  repository_branch_used: "Cette branche contient déjà autre chose, ou c'est celle d'une copie. Prenez un autre nom.",
  repository_changed: "Le dépôt git a changé : quelqu'un a modifié une branche du CRM ou une étiquette de version. Remettez-les comme avant, ou reliez un dépôt vide.",
  repository_rejects: "Le dépôt git refuse ce que le CRM envoie. Vérifiez que les branches du CRM n'y sont pas protégées.",
  repository_key_needed: "L'adresse a changé : entrez la clé d'accès de ce dépôt.",
  settings_locked: "Les réglages sont verrouillés ici. Ils se modifient dans une copie.",
  only_in_copy: "Cela se change dans un environnement de test, puis s'applique en production.",
  only_people: "Seule une personne peut le faire, depuis l'écran.",
  anonymised: "Cette personne est anonymisée : sa fiche ne se modifie plus.",
  records_paused: "Un changement de réglages est en cours. La saisie revient dans un instant : ce que vous avez tapé reste ici.",
  no_open_batch: "Les réglages de cette copie ne sont plus en cours de modification.",
  copy_behind: ({ version }) => `Cette copie n'a pas les derniers réglages (version ${version}). Reprenez-les d'abord depuis la page de la copie.`,
  other_batch_open: ({ environment, since }) => `Les réglages sont en cours de modification dans la copie « ${environment} », depuis ${sinceDay(since, (day) => `le ${day}`)}. Une seule copie à la fois peut les changer.`,
  batch_open: "Les réglages de cet environnement sont en cours de modification. Terminez, puis copiez-le.",
  copy_in_progress: "Une copie de cet environnement n'est pas terminée. Attendez qu'elle soit prête, ou abandonnez-la.",
  nothing_to_apply: "Cet environnement a déjà cette version.",
  version_changed: "Cette copie a changé entre-temps. Regardez de nouveau ce qui va changer.",
  update_in_progress: "Un changement de réglages est en cours. Attendez qu'il soit fini.",
  used_settings: "Des fiches utilisent un réglage qui disparaît. Dites ce qu'il faut en faire.",
  several_values: ({ count }) =>
    `${plural(count, "fiche a", "fiches ont")} plusieurs valeurs : corrigez-les d'abord.`,
  several_values_of: ({ name, count }) =>
    `« ${titleText(name)} » : ${plural(count, "fiche a", "fiches ont")} plusieurs valeurs. Corrigez-les d'abord.`,
  duplicates_of: ({ name, duplicates }) =>
    `« ${titleText(name)} » : ${plural(duplicates.count, "fiche est", "fiches sont")} en double. Corrigez-les d'abord.`,
  value_taken: "Une autre fiche vient de prendre cette valeur.",
  copy_refuses: "Cela ne se fait pas dans une copie, mais en production.",
  no_repository: "Pour créer une copie, il faut un dépôt git : il garde chaque version de vos réglages.",
  no_copy_resources: "Votre compte client n'a pas encore droit à des copies. L'administrateur du CRM peut lui en attribuer.",
  copy_limit_reached: ({ max }) => `Votre compte client a atteint sa limite : ${plural(max, "copie", "copies")}. L'administrateur du CRM peut l'augmenter.`,
  copy_space_full: "Vos copies n'ont plus d'espace. Demandez-en à l'administrateur du CRM.",
  copy_name_taken: "Un environnement porte déjà ce nom.",
  person_expected: "Seule une personne connectée peut créer une copie.",

  key_format: "Clé : une lettre, puis des lettres sans accent, des chiffres ou des tirets bas.",
  key_taken: ({ key }) => `La clé « ${key} » est déjà prise.`,
  column_exists: ({ name, table }) =>
    // Not the table of an object that the company made.
    table in TABLES
      ? `Le champ « ${name} » existe déjà dans la table ${tableName(table)}.`
      : `Le champ « ${name} » existe déjà.`,
  property_exists: ({ name, archived }) =>
    `La propriété « ${name} » existe déjà.${archived ? " Elle est archivée : restaurez-la." : ""}`,
  property_used: "Des fiches utilisent cette propriété : archivez-la.",
  table_busy: "Des personnes travaillent sur ces fiches en ce moment. Réessayez dans un instant.",
  too_many_properties: "Cette table a atteint son nombre maximum de propriétés.",
  nested_only_in_groups: "Seul un groupe de champs peut en contenir d'autres.",
  link_mismatch: "Choisissez l'objet vers lequel mène ce champ.",
  link_not_here: "Un groupe de champs ne peut pas contenir de lien vers un objet.",
  group_not_here: "Un évènement ne contient pas de groupe de champs.",
  event_key_taken: ({ key, name, module, archived }) =>
    `La clé « ${key} » est déjà celle de l'évènement « ${named(name)} », dans le module « ${named(module)} »${archived ? ", qui est archivé" : ""}. Choisissez un autre nom en anglais.`,
  unknown_workflow: ({ key }) => `Le workflow « ${key} » n'existe plus dans ce module.`,
  unknown_business_event: "Cet évènement n'existe plus.",
  event_out_of_reach: ({ module }) =>
    `Ce module ne dit pas qu'il a besoin du module « ${module} », qui apporte cet évènement.`,
  event_not_filled: () => "Des endroits déclenchent cet évènement sans remplir ce champ.",
  type_in_use: "Des fiches ont déjà une valeur dans ce champ : elle serait perdue avec un autre type. Archivez ce champ et créez-en un autre.",
  group_stays: "Un groupe de champs ne change pas de type, et aucun autre champ ne devient un groupe.",
  unknown_schema: "Ce groupe de champs n'existe pas.",
  schema_in_itself: "Un groupe ne peut pas se contenir lui-même.",
  table_schema: "Les champs d'une table ne peuvent pas servir de groupe.",
  no_custom_properties: "Cette table n'accepte pas de propriétés.",
  unknown_property: "Cette propriété n'existe pas.",
  list_expected: "Liste attendue.",
  too_many_items: ({ max }) => `${number(max)} valeurs au maximum.`,
  text_expected: "Texte attendu.",
  number_expected: "Nombre attendu.",
  boolean_expected: "Oui ou non attendu.",
  date_expected: "Date attendue.",
  file_expected: "Fichier attendu.",
  file_not_here: "Un fichier ne va ni dans un groupe de champs, ni dans un évènement.",
  group_expected: "Groupe de champs attendu.",
  unknown_record: "Cette fiche n'existe pas, ou vous ne pouvez pas la voir.",
  linked_record_archived: "Cette fiche est archivée : choisissez-en une autre.",
  linked_record_off_guard: ({ guard }) => `Cette fiche ne remplit pas « ${named(guard)} ».`,
  not_reference: "Choisissez une donnée livrée avec le module.",
  reference_linked: ({ name }) => `« ${name} » a un lien vers cette donnée. Retirez-le d'abord.`,

  unknown_account: "Ce compte n'existe pas.",
  group_in_itself: "Un compte ne peut pas être rattaché à lui-même, ni à un compte qui lui est déjà rattaché.",

  list_mismatch: "Choisissez une liste de valeurs.",
  list_exists: ({ name }) => `La liste « ${name} » existe déjà : choisissez-la, ou changez de nom.`,
  list_used: "Un champ utilise cette liste : elle ne peut pas être supprimée.",
  list_has_fields: ({ count }) => objects.listStays(count),
  supplied_by_crm: "Fourni par le CRM : il ne se supprime pas.",
  personal_by_module: "Posé par le module : cette marque ne se retire pas.",
  of_another_module: links.elsewhere,
  field_has_values: "Des fiches ont déjà une valeur : ce champ s'archive, il ne se supprime pas.",
  only_on_screen: "Pour l'instant, seule une personne peut le faire, à l'écran.",
  duplicate_value: "Cette valeur est déjà choisie.",
  unknown_value: "Cette valeur n'existe pas.",
  value_archived: "Cette valeur a été retirée de la liste, seule ou avec celle qui la contient.",
  value_key_format: "Clé : des minuscules sans accent, des chiffres ou des tirets bas.",
  value_exists: ({ name, withdrawn }) =>
    `« ${name} » ${withdrawn ? "a été retirée de cette liste : remettez-la." : "existe déjà dans cette liste."}`,
  value_in_itself: "Une valeur ne peut pas être placée dans elle-même.",
  too_many_levels: ({ max }) => `La hiérarchie a ${max} niveaux au plus.`,
  last_value: "Il faut garder au moins une valeur.",

  module_key_taken: ({ key, name, archived }) =>
    archived
      ? "Un module archivé a déjà cette clé. Rétablissez-le, ou choisissez un autre nom anglais."
      : `La clé « ${key} » est déjà celle du module « ${named(name)} ». Changez le nom en anglais.`,
  module_key_reserved: ({ key }) =>
    `La clé « ${key} » est réservée au CRM. Changez le nom en anglais.`,
  module_exists: ({ name }) => `Un module s'appelle déjà « ${name} » : choisissez un autre nom.`,
  unknown_module: ({ key }) => `Le module « ${key} » n'existe plus.`,
  module_circle: ({ path }) => {
    const names = path.map(named);
    const [from, to] = [names[0], names.at(-1)];
    const between = names.slice(1, -1).map((name) => `« ${name} »`);
    if (names.length < 2) return "Un module ne peut pas avoir besoin de lui-même.";
    if (between.length === 0) {
      return `« ${from} » a déjà besoin de « ${to} ». Deux modules ne peuvent pas avoir besoin l'un de l'autre.`;
    }
    const through = enumeration(between);
    return `« ${from} » a déjà besoin de « ${to} », à travers ${through}. Deux modules ne peuvent pas avoir besoin l'un de l'autre.`;
  },
  module_in_use: ({ by, uses }) =>
    `« ${named(by)} » utilise encore ce module : ${things(uses)}. Retirez-les d'abord.`,
  module_archived: "Ce module est archivé : rétablissez-le d'abord.",
  module_needed: ({ by, archived, uses }) => {
    if (archived) {
      return `Le module « ${named(by)} », lui-même archivé, a besoin de celui-ci. Supprimez-le d'abord pour de bon.`;
    }
    return uses.length > 0
      ? `Le module « ${named(by)} » a besoin de celui-ci : ${things(uses)}. Supprimez d'abord « ${named(by)} », ou retirez cela, puis décochez ce module dans « A besoin de ».`
      : `Le module « ${named(by)} » a besoin de celui-ci. Supprimez d'abord « ${named(by)} », ou décochez ce module dans « A besoin de ».`;
  },
  guard_needed: ({ guard, by, used }) =>
    `Le guard « ${named(guard)} » partirait aussi, mais ${owner(by)} l'utilise : ${thing(used)}. Retirez-le d'abord de là.`,
  object_needed: ({ by, used }) =>
    `${capital(owner(by))} l'utilise encore : ${thing(used)}. Retirez d'abord ce lien.`,
  object_key_taken: ({ key, name, archived }) =>
    archived
      ? "Un objet archivé a déjà cette clé. Rétablissez-le, ou choisissez un autre nom anglais."
      : `La clé « ${key} » est déjà celle de l'objet « ${named(name)} ». Changez le nom en anglais.`,
  object_key_reserved: ({ key }) =>
    `La clé « ${key} » est réservée au CRM. Changez le nom en anglais.`,
  object_exists: ({ name }) => `Un objet s'appelle déjà « ${name} » : choisissez un autre nom.`,
  unknown_object: "Cet objet n'existe plus.",
  object_out_of_reach: ({ module }) =>
    module === "base"
      ? "Cet objet est celui du module de base : cochez-le dans « A besoin de »."
      : `Cet objet est celui d'un autre module, de clé « ${module} ».`,
  table_key_taken: ({ key, name }) =>
    name
      ? `La clé « ${key} » est déjà celle de « ${ownName(name)} », dans cet objet. Changez le nom en anglais.`
      : `La clé « ${key} » est réservée au CRM. Changez le nom en anglais.`,
  table_exists: ({ name }) => `Une table de cet objet s'appelle déjà « ${name} » : choisissez un autre nom.`,
  archived_record: "Cette fiche est archivée : restaurez-la pour la changer.",
  record_merged: "Cette fiche a été fusionnée dans une autre : elle ne change plus.",
  merge_choice: "Choisissez laquelle garder.",
  merged_with_its_group: "Un compte ne peut pas être fusionné avec son compte parent. Détachez-les d'abord.",
  merge_same_record: "Choisissez une autre fiche : c'est la même.",
  merge_archived: "Une fiche archivée ne peut pas être fusionnée.",
  merge_unseen: "Il faut voir les deux fiches pour les fusionner.",
  specialization_inactive: ({ specialization, guard }) =>
    `« ${named(specialization)} » ne s'applique pas à cette fiche${guard ? ` : elle ne remplit pas « ${named(guard)} »` : ""}. Ses informations ne se modifient plus.`,
  only_for_specialization: "Seule une spécialisation peut avoir un guard.",
  duplicate: ({ fields, record }) =>
    `Une autre fiche a déjà ${fields.length === 1 ? "la même valeur" : "les mêmes valeurs"} dans ${quotedAll(fields)}${record ? ` : ${record.name}` : ""}.`,
  archived_twins: () => "Une fiche archivée a déjà ces valeurs.",
  duplicates_exist: ({ duplicates }) =>
    `Ces réglages ne conviennent pas encore : ${plural(duplicates.count, "fiche est", "fiches sont")} en double.`,
  not_comparable: "Ce champ ne peut pas être comparé.",
  duplicate_rule_exists: ({ name }) => `Une règle s'appelle déjà « ${name} ». Choisissez un autre nom.`,
  rule_field_missing: ({ rule }) => `La règle « ${named(rule)} » compare un champ qui n'existe pas.`,
  retention_date_missing: ({ object }) => `La durée de conservation de « ${named(object)} » se compte à partir d'une date qui n'existe pas.`,
  rule_list_missing: ({ rule }) => `La règle « ${named(rule)} » ignore les mots d'une liste qui n'existe pas.`,
  similar_records: () => "Des fiches ressemblent à celle-ci : rien n'a été enregistré.",
  list_out_of_reach: ({ name, module }) =>
    module === "base"
      ? `Le champ « ${named(name)} » utilise une liste du module de base : cochez-le dans « A besoin de ».`
      : `Le champ « ${named(name)} » utilise une liste d'un autre module, de clé « ${module} » : cochez-le dans « A besoin de ».`,
  needed_module_missing: ({ name, needed }) =>
    `« ${named(name)} » a besoin d'un module qui manque, de clé « ${needed} ». Ajoutez-le aussi, ou décochez-le dans l'environnement de test.`,

  not_approvable: "Ce champ ne peut pas être validé par une autre personne.",
  changes_wait: ({ count }) =>
    `${count} ${Number(count) === 1 ? "changement de ce champ attend" : "changements de ce champ attendent"} une validation : dites s'il faut accepter ou annuler.`,
  not_author: "Seule la personne qui a demandé ce changement peut le retirer.",
  own_change: "Personne ne valide son propre changement.",
  not_approver: "Votre rôle ne permet pas de valider ce changement.",
  change_decided: "Ce changement n'attend plus : quelqu'un a déjà répondu.",
  own_change_alone: "Vous êtes la seule personne de l'entreprise : confirmez que vous validez votre propre changement.",
  calculated: "Ce champ est calculé : on ne peut pas l'écrire à la main.",
  not_with_formula: "Ce réglage ne va pas avec un champ calculé.",
  formula_not_here: "Seul un champ placé directement dans une fiche ou une table liée peut être calculé.",
  formula_pieces: "Ce calcul n'est pas lisible. Composez-le avec les boutons.",
  formula_sign_missing: "Il manque un signe entre deux valeurs.",
  formula_value_missing: "Il manque une valeur.",
  formula_parenthesis: "Une parenthèse n'est pas ouverte ou pas fermée.",
  formula_too_deep: "Trop de calculs les uns dans les autres.",
  formula_not_numbers: ({ left, right }) => `Seuls des nombres s'additionnent, se soustraient, se multiplient et se divisent. Ici : ${formulas.kinds[left]} et ${formulas.kinds[right]}.`,
  formula_kind: ({ expected, found }) => `Il faut ici ${formulas.kinds[expected]}, et non ${formulas.kinds[found]}.`,
  formula_result: ({ expected, found }) => `Le calcul donne ${formulas.kinds[found]}, alors que le champ attend ${formulas.kinds[expected]}.`,
  formula_guard_personal: "Ce guard dépend de la personne connectée, alors que le résultat est le même pour tout le monde.",
  formula_chain: ({ max }) => `Ce calcul en suit trop d'autres, les uns après les autres. Le maximum est de ${max}.`,
  formula_loop: ({ path }) => `Ce calcul dépend de lui-même : ${path.map(named).join(" → ")}.`,
  formula_personal: ({ field }) => `Le champ « ${named(field)} » dit qui est quelqu'un : il ne sert que dans les calculs de sa propre fiche.`,
  formula_broken: ({ field, why }) => `Le calcul de « ${named(field)} » ne tiendrait plus : ${why}`,
  number_not_here: "Seul un champ placé directement dans une fiche ou une table liée peut recevoir un numéro automatique.",
  not_with_number: "Ce réglage ne va pas avec un numéro automatique.",
  counter_fixed: "Le nom d'un compteur ne change plus : des règles s'en servent.",
  counter_unknown: ({ counter }) => `Aucun compteur ne s'appelle « ${counter} ».`,
  counter_used: ({ of }) => `La règle de « ${named(of)} » compte avec ce compteur : corrigez-la d'abord.`,
  number_rule_wrong: ({ line, detail }) => `La règle est mal écrite${line ? `, ligne ${line}` : ""}${detail ? ` : ${detail}` : "."}`,
  number_rule_failed: ({ of, detail }) => `La règle de « ${named(of)} » ne donne pas de numéro pour cette fiche${detail ? ` : ${detail}` : "."} Un administrateur doit corriger la règle.`,
  number_given: "Ce numéro est donné par le CRM : il ne change plus.",
  number_taken: ({ number, record }) => `« ${number} » existe déjà${record ? ` : ${record.name}` : ""}.`,
  numbers_taken: ({ count, last }) => `${count} numéros à la suite sont déjà pris, jusqu'à ${last}. La fiche n'est pas enregistrée. Un administrateur avance « Prochain numéro », ou corrige la règle si elle donne toujours la même valeur.`,
  records_numbered: ({ count }) => plural(count, "fiche existe déjà et recevra un numéro : à confirmer.", "fiches existent déjà et recevront un numéro : à confirmer."),
  values_replaced: ({ count }) => plural(count, "valeur saisie à la main serait remplacée : à confirmer.", "valeurs saisies à la main seraient remplacées : à confirmer."),
  not_maskable: "Seul un champ texte ajouté à une fiche, avec une seule valeur, peut être masqué.",
  masked_in_reference: "Un champ masqué ne peut pas être dans des données de référence.",
  unmasking: "Les valeurs de ce champ ne seront plus masquées : à confirmer.",
  follows_again: ({ consequences }) =>
    `Cette spécialisation suivra de nouveau les droits de la fiche, à confirmer : ${named(consequences)}`,
  mask_typed: "Saisissez la valeur entière, sans les points.",
  rule_mismatch: "Cette règle ne va pas avec ce type de champ.",
  limits_reversed: "Le maximum est plus petit que le minimum : aucune valeur ne serait acceptée.",
  unknown_norm: "Cette norme n'existe pas.",
  norm_exists: ({ name }) => `La norme « ${name} » existe déjà : choisissez-la, ou changez de nom.`,
  norm_used: "Un champ utilise cette norme : elle ne peut pas être supprimée.",
  pattern_syntax: ({ problem }) => `Règle mal écrite : ${patternProblems[problem]}`,
  pattern_too_big: "Cette règle est trop lourde à vérifier. Écrivez-la plus simplement.",
  example_refused: "L'exemple ne respecte pas la règle.",
  off_norm: ({ messages, example }) => `${sentence(named(messages))} Exemple : ${example}`,
  off_format: (refusal) => offFormat(refusal, formats),
  norm_too_slow: "Cette fiche a trop de valeurs à vérifier d'un coup. Enregistrez-les en plusieurs fois.",
  number_out_of_range: ({ min, max }) =>
    min === null
      ? `Au plus ${number(max!)}.`
      : max === null
        ? `Au moins ${number(min)}.`
        : `Entre ${number(min)} et ${number(max)}.`,
  date_out_of_range: ({ min, max }) =>
    min === null
      ? `Pas après ${day(max!)}.`
      : max === null
        ? `Pas avant ${day(min)}.`
        : `Entre ${day(min)} et ${day(max)}.`,

  already_linked: "Ce contact est déjà lié à ce compte.",
  already_there: "Ce contact l'a déjà.",

  file_too_big: ({ megabytes }) => `Ce fichier est trop gros : ${number(megabytes)} Mo au maximum.`,
  file_too_heavy: "Ce fichier contient trop de données une fois ouvert. Découpez-le en plusieurs.",
  file_empty: "Ce fichier est vide : il faut une ligne de titres, puis au moins une ligne.",
  file_protected: "Ce fichier est protégé par un mot de passe. Enregistrez-en une copie sans mot de passe.",
  file_unreadable: "Ce fichier ne peut pas être lu. Enregistrez-le en .xlsx ou en .csv.",
  too_many_rows: ({ max }) => `Ce fichier a trop de lignes : ${number(max)} au maximum.`,
  too_many_columns: ({ max }) => `Ce fichier a trop de colonnes : ${number(max)} au maximum.`,
  cell_too_long: ({ row, max }) => `Une case de la ligne ${number(row)} est trop longue : ${number(max)} caractères au maximum.`,
  sheet_missing: ({ name, sheets }) => `Ce fichier n'a pas de feuille « ${name} ». Il a : ${list(sheets)}.`,
  no_space_for_file: "Il ne reste pas assez d'espace pour ce fichier. Rien n'a été importé.",
  import_exists: ({ name }) => `L'import « ${name} » existe déjà.`,
  object_not_filled: "Cet objet ne peut pas être rempli par un import.",
  object_gone: "L'objet que cet import remplit n'existe plus.",
  required_without_column: ({ fields }) => `Aucune colonne ne remplit ce qui est obligatoire : ${quotedAll(fields)}.`,
  field_twice: ({ name }) => `Une autre colonne va déjà dans « ${named(name)} ».`,
  column_twice: ({ name }) => `La colonne « ${name} » est là deux fois.`,
  fixed_gone: ({ name }) => `La valeur choisie pour « ${named(name)} » n'existe plus : choisissez-en une autre.`,
  preset_gone: "Le preset de cet import a été supprimé : choisissez-en un autre, ou « Aucun preset ».",
  preset_not_offered: "Votre profil ne propose pas ce preset : choisissez-en un autre, ou « Aucun preset ».",
  preset_value_gone: ({ preset, name }) => `Le preset « ${named(preset)} » donne à « ${named(name)} » une valeur qui n'existe plus : corrigez le preset, choisissez-en un autre, ou « Aucun preset ».`,
  no_column_used: "Dites au moins où va une colonne.",
  nothing_to_fill: "Il n'y a aucun objet que vous pouvez remplir. Un import remplit les objets créés dans « Modules ».",
  found_by_nothing: "Dites par quel champ retrouver la fiche.",
  never_emptied: "Ce champ est obligatoire : une case vide ne peut pas le vider.",
  word_without_value: ({ word }) => `« ${word} » va dans une valeur qui n'est plus dans la liste.`,
  fields_gone: ({ columns }) => `Ces colonnes vont dans un champ qui n'existe plus : ${list(columns)}. Revoyez le réglage.`,
  columns_missing: ({ columns }) => `Rien n'a été importé : il manque au fichier ${list(columns)}.`,
  sender_gone: "La personne ou la connexion qui a envoyé ce fichier n'a plus accès à l'entreprise.",
  import_archived: "Cet import a été retiré.",
  import_running: "Cet import traite encore un fichier. Attendez qu'il ait fini.",
  trial_running: "L'essai n'est pas fini.",
  import_changed: "Le réglage de cet import a changé depuis. Relancez-le avec le fichier.",
  nothing_to_import: "Ce fichier ne créerait ni ne changerait aucune fiche.",
  already_imported: "Ce fichier a déjà été importé.",
  rows_gone: "Le contenu de ces lignes n'est plus conservé.",
  nothing_refused: "Aucune ligne n'a été refusée.",
  not_imported_yet: "Importez d'abord ce fichier.",
  row_settled: "Cette ligne vient d'être réglée par quelqu'un. Revenez à la liste des refus.",
  row_emptied: "Le contenu de cette ligne n'est plus gardé. Renvoyez le fichier, ou abandonnez la ligne.",
  choice_refused: ({ why }) => `Ce choix n'est pas possible. ${why ?? ""}`,
  nothing_to_choose: "Plus aucune ligne n'est à trancher.",
  none_looks_like_only_one: "Aucune ligne à trancher ne ressemble à une seule fiche active : choisissez ligne par ligne.",
  choose_first: "Toutes les fiches à créer ou à changer sont à trancher : choisissez d'abord pour au moins une ligne.",
  confirm_changed: ({ record }) => `La fiche${record ? ` « ${record} »` : ""} a changé depuis ce fichier.`,
  column_not_used: ({ name }) => `Cet import ne lit pas la colonne « ${name} ».`,
  masked_column_moved: ({ columns }) => `Ce que contient cette colonne est masqué : ${list(columns)}. Elle va maintenant dans un champ qui ne l'est pas : seule la personne qui a envoyé le fichier peut régler ces lignes.`,
  not_last_run: "Seul le dernier passage d'un import peut être annulé.",
  already_undone: "Cet import est déjà annulé.",
  nothing_to_undo: "Cet import n'a créé ni changé aucune fiche.",

  nothing_to_export: "Il n'y a rien à exporter.",
  too_many_lines: ({ count, most }) => `${number(count)} lignes : l'export s'arrête à ${number(most)}.`,
  export_running: "Un autre export est en cours. Attendez son fichier.",
  views_read: () => "Des connexions lisent ce que vous changez : rien n'a été enregistré.",
  setting_used: ({ used_by }) =>
    `Des réglages l'utilisent : ${used_by.map(({ labels }) => `« ${named(labels)} »`).join(", ")}. Archivez-le, ou changez-les d'abord.`,
  guard_key_format: "Clé : des minuscules sans accent, des chiffres ou des tirets bas.",
  guard_key_taken: ({ key }) => `La clé « ${key} » est déjà prise.`,
  guard_exists: ({ name }) => `Le guard « ${name} » existe déjà pour ce type de fiche.`,
  unknown_guard: "Ce guard n'existe pas pour ce type de fiche.",
  unknown_record_type: "Ce type de fiche n'existe pas.",
  no_condition: "Ajoutez au moins une condition.",
  too_many_conditions: ({ max }) => `${number(max)} conditions au maximum.`,
  too_many_group_levels: ({ max }) => `${number(max)} niveaux de groupes au maximum.`,
  group_in_relation: "Les conditions sur un objet relié forment un seul groupe.",
  chained_relations: "Une condition ne suit qu'une seule relation.",
  unknown_condition_group: ({ key }) => `Aucun groupe de conditions n'a la clé « ${key} ».`,
  unknown_information: ({ key }) => `L'information « ${key} » n'existe pas.`,
  unknown_relation: ({ key }) => `La relation « ${key} » n'existe pas.`,
  unsuited_comparison: "Cette comparaison ne va pas avec cette information.",
  value_needed: "Choisissez une valeur.",
  unsuited_value: "Valeur à remplir ou à corriger.",
  unknown_list_value: ({ key }) => `La valeur « ${key} » n'existe pas dans cette liste.`,
  no_other_record: "Ce guard ne compare pas avec une autre fiche.",
  other_record_needed: "Ce guard a besoin d'une autre fiche, qui n'existe pas ici.",

  element_key_format: "Clé : des minuscules sans accent, des chiffres ou des tirets bas.",
  widget_key_taken: ({ key }) => `La clé « ${key} » est déjà prise.`,
  unknown_component: ({ key }) => `Le composant « ${key} » n'existe pas.`,
  unknown_widget: ({ key }) => `Le widget « ${key} » n'existe pas.`,
  unknown_place: ({ key }) => `Ce composant n'a pas d'emplacement « ${key} ».`,
  place_empty: "Cet emplacement doit être rempli.",
  too_many_in_place: ({ max }) => `${number(max)} au maximum à cet emplacement.`,
  unsuited_information: "Ce genre d'information ne va pas à cet emplacement.",
  unsuited_calculation: "Ce calcul ne va pas avec cette information : une somme ou une moyenne demande un nombre.",
  unsuited_order: "Cette information ne permet pas de trier.",
  unsuited_setting: "Ce réglage n'existe pas pour ce composant.",
  button_needed: "Choisissez ce que le bouton déclenche.",
  button_value_unsuited: "Cette valeur ne convient pas à ce champ de l'évènement.",
  not_awaited: "Rien n'attend plus cet évènement sur cette fiche : elle a avancé depuis. Rechargez la page.",
  button_value_refused: ({ name }) =>
    `« ${named(name)} » n'a pas une valeur que l'évènement accepte. Corrigez la fiche, ou demandez à la personne qui a réglé ce bouton.`,
  role_not_allowed: "Seuls certains rôles peuvent cliquer sur ce bouton.",
  steps_needed: "Choisissez les étapes.",
  step_count: ({ min, max }) => `De ${number(min)} à ${number(max)} étapes.`,
  object_kept: "Il est placé sur une fiche : il garde son objet.",
  widget_placed: ({ otherwise }) => named(otherwise) || "Il est placé sur des fiches. Retirez-le d'abord de là.",
  confirmation_needed: "Il faut d'abord confirmer.",
  path_not_from_central: "Sur cette page, tout part de la fiche affichée.",
  path_start_needed: "Choisissez l'objet dont part le chemin.",
  path_too_long: ({ max }) => `${number(max)} relations au maximum.`,
  path_leads_elsewhere: "Ce chemin ne mène pas à l'objet du widget.",
  single_record_needed: "Ce widget montre une seule fiche, et ce chemin peut en donner plusieurs.",
  report_is_table: "Cette page ne reçoit que des rapports : des widgets « Tableau ».",
  too_many_section_levels: ({ max }) => `${number(max)} niveaux de sections au maximum.`,
  section_inside_itself: ({ key }) => `La section « ${key} » ne peut pas être dans elle-même.`,
  element_twice: ({ key }) => `La clé « ${key} » est utilisée deux fois sur cette page.`,
  too_many_elements: ({ max }) => `${number(max)} éléments au maximum sur une page.`,
  tabs_or_content: "Une section a des onglets, ou un contenu, pas les deux.",
  unknown_container: ({ key }) =>
    `Aucune section ni aucun onglet de cette page n'a la clé « ${key} ».`,
  unsuited_container:
    "Un onglet va dans une section en onglets, une section sur la page, dans un onglet ou dans une autre section, et le reste dans une section sans onglets.",
  widget_kept_away: ({ otherwise }) => named(otherwise),
  unknown_supplied: ({ key }) => `Aucun module ne fournit « ${key} » à cette page.`,
  unknown_tab: ({ key }) => `L'onglet « ${key} » n'existe pas sur cette page.`,
  unknown_step: ({ key }) => `L'étape « ${key} » n'existe pas.`,
  no_central_record: "Cette page ne montre pas de fiche : un guard n'a rien à vérifier ici.",
  page_key_taken: ({ key, name }) =>
    `La clé « ${key} » est déjà celle de la page « ${named(name)} ». Changez le nom en anglais.`,
  page_exists: ({ name }) => `Une page de ce module s'appelle déjà « ${name} » : choisissez un autre nom.`,
  unknown_menu_entry: "Cette entrée n'est plus dans le menu. Choisissez-en une autre.",
  menu_one_level: "Le menu n'a qu'un niveau sous le premier : choisissez une entrée du premier niveau.",
  unknown_page: () => "Cette page n'existe plus. Choisissez-en une autre.",
  page_lacks_object: ({ name }) => `La page « ${named(name)} » montre une liste de fiches qui n'existe pas ici.`,
  widget_out_of_reach: ({ module }) =>
    module === "base"
      ? "Un widget utilise le module de base : cochez-le dans « A besoin de »."
      : `Un widget utilise un autre module, de clé « ${module} » : cochez-le dans « A besoin de ».`,
  form_out_of_reach: ({ by, module }) =>
    module === "base"
      ? `Le module de clé « ${by} » n'a pas dit qu'il a besoin du module de base : cochez-le dans son « A besoin de », ou choisissez une autre forme.`
      : `Cette forme est au module de clé « ${module} » : cochez-le dans « A besoin de » du module de clé « ${by} », ou choisissez une autre forme.`,
  layout_format: ({ detail }) => `Cette partie de la fiche est mal écrite : ${detail}`,
  layout_changed: ({ by }) => `${by ?? "Quelqu'un"} a changé cette page entre-temps. Rechargez-la.`,
  widget_changed: ({ by }) => `${by ?? "Quelqu'un"} a changé un widget de cette page entre-temps. Rechargez-la.`,

  code_syntax: ({ line, message }) => `Ligne ${number(line)} : ce code ne se lit pas (${message}).`,
  code_unknown_place: ({ line, place, places }) =>
    `Ligne ${number(line)} : ${forms.unknownPlace(place, places)}`,
  code_import_unknown: ({ line, name }) => `Ligne ${number(line)} : « ${name} » n'est pas un fichier de cette forme. Déposez-le à côté : rien ne vient d'internet.`,
  code_import_computed: ({ line }) => `Ligne ${number(line)} : un import donne le nom du fichier, entre guillemets.`,
  code_circle: ({ line, name }) => `Ligne ${number(line)} : « ${name} » et ce fichier s'importent l'un l'autre.`,
  code_draws_nothing: "Le code ne donne aucun dessin à « widget ».",
  file_name: ({ name }) => `Ce nom de fichier ne va pas : « ${name} ». Des lettres sans accent, des chiffres, et .ts, .js ou .mjs à la fin.`,
  too_many_files: ({ max }) => `${number(max)} fichiers au maximum pour une forme.`,
  code_too_long: ({ max }) => `Le code dépasse la limite : ${number(max / 1_048_576)} Mo pour tous les fichiers.`,
  form_key_taken: ({ key }) => `La clé « ${key} » est déjà prise par une autre forme de ce module.`,
  form_changed: ({ by }) => `${by ?? "Quelqu'un"} a changé cette forme entre-temps. Rechargez-la.`,
  places_used: ({ widgets }) =>
    `Des widgets sont concernés : ${enumeration(widgets.map(({ labels }) => `« ${named(labels)} »`))}.`,
  action_refused: ({ action }) => `Cette forme n'a pas le droit de faire cela : ${named(action)}.`,
  code_not_accepted: ({ name }) => `Le code de « ${named(name)} » n'est pas accepté, ou il vient de changer. Relisez-le.`,
  code_stopped: "Ce widget est arrêté : son code a changé depuis qu'il a été accepté. Prévenez un administrateur.",

  address_unreadable: "Ce n'est pas une adresse web.",
  address_not_public: "Cette adresse mène à un réseau privé, ou n'existe pas. Le CRM n'appelle que des sites publics.",
  body_not_written: ({ media }) => `Cette méthode attend un contenu « ${media} », que le CRM ne sait pas écrire.`,
  access_not_known: ({ name }) => `Cette méthode demande un accès que le CRM ne sait pas donner : ${name}.`,
  external_contract_unknown: "Ce contrat externe n'existe pas ou n'existe plus.",
  external_method_unknown: "Le contrat n'a pas cette méthode, ou ne l'a plus.",
  part_out_of_reach: ({ module }) =>
    `Cet élément est dans ${module === "base" ? "le module de base" : `le module de clé « ${module} »`}, qui n'est pas coché dans « A besoin de ».`,
  input_taken: ({ key }) => `La fiche a déjà un champ « ${key} ». Changez le nom en anglais.`,
  service_script_wrong: ({ line, column }) => `Script incorrect${line === null ? "" : ` : erreur à la ligne ${number(line)}${column === null ? "" : `, colonne ${number(column)}`}`}.`,
  service_key_taken: ({ key }) => `La clé « ${key} » est déjà prise par un autre service de ce module.`,
  part_key_twice: ({ key }) => `La clé « ${key} » est utilisée deux fois. Changez le nom en anglais.`,
  too_many_parts: ({ max }) => `${number(max)} au maximum.`,
  unknown_input: ({ key }) => `Le service ne reçoit pas « ${key} ».`,
  unknown_output: ({ key }) => `Le service ne garde pas « ${key} ».`,
  unknown_service: "Ce service n'existe plus.",
  context_missing: "Choisissez d'abord sur quoi le service travaille.",
  context_unknown: "Ce sur quoi le service travaille n'existe pas, ou plus.",
  service_changed: "Quelqu'un vient de changer ce service",
  service_in_use: ({ used_by }) => `Ce service est utilisé par ${uses(used_by)}.`,
  service_needed: ({ used_by }) => `Ce service ne pourrait plus remplir ${uses(used_by)}.`,
  service_unsuited: "Pour remplir une table, un service lit seulement et reçoit un seul texte.",
  service_out_of_reach: ({ by, module }) =>
    module === "base"
      ? `Le module de clé « ${by} » n'a pas coché le module de base dans « A besoin de ».`
      : `Le module de clé « ${by} » n'a pas coché celui de clé « ${module} » dans « A besoin de ».`,
  unknown_fill_target: "Un service ne peut pas remplir cette table.",
  field_filled_twice: "Ce champ reçoit déjà quelque chose.",
  storage_secret_unreadable: "Le CRM ne sait plus lire le secret de ce stockage : sa clé CRM_SECRET_KEY a changé. Remettez l'ancienne clé, ou saisissez de nouveau le secret ci-dessous.",
  storage_unexpected: "Une erreur est survenue sur la machine du CRM. Son détail est dans le journal du serveur.",
  service_silent: "Le service ne répond pas, ou trop lentement.",
  service_not_public: "L'adresse du service ne mène plus à un site public.",
  service_key_missing: "La clé d'accès manque dans cet environnement.",
  service_site_to_approve: ({ site }) => `Le site ${site} n'est pas encore validé : rien n'est parti.`,
  service_key_refused: "Le service refuse la clé d'accès.",
  service_refuses: ({ status }) => `Le service refuse la demande (code ${status}).`,
  service_too_large: "Le service envoie une réponse trop grosse.",
  service_unreadable: "Le service envoie une réponse que ce réglage ne sait pas lire.",
  service_script: ({ script, why, line, column }) => {
    const which = { parameters: "des paramètres", body: "du corps", keep: "de ce qu'on garde" }[script];
    const at = line === null ? "" : ` (ligne ${number(line)}${column === null ? "" : `, colonne ${number(column)}`})`;
    if (why === "data") return `Le script ${which} ne fonctionne pas avec ces informations${at}.`;
    if (why === "too_heavy") return `Le script ${which} prend trop de temps ou de place${at}.`;
    return `Le script ${which} est incorrect${at}.`;
  },
  service_unfit: ({ faults }) => {
    if (faults.length === 0) return "Le CRM n'a pas pu comparer ce qui part avec le contrat. Rien n'est parti.";
    const told = {
      missing: (field: string) => `« ${field} » est obligatoire, et le script ne le donne pas.`,
      type: (field: string) => `« ${field} » n'est pas du type attendu.`,
      unknown: (field: string) => `« ${field} » n'existe pas dans le contrat.`,
      value: (field: string) => `« ${field} » a une valeur que le contrat n'accepte pas.`,
    };
    return faults.map(({ field, wrong }) => told[wrong](field || "le contenu")).join(" ");
  },
  service_method_gone: ({ method }) => `Le contrat n'a plus la méthode « ${method} ». Rien n'est parti.`,
  service_too_many_calls: "Trop d'appels à des services en peu de temps. Attendez une minute.",
  rust_refused: ({ message }) => `« ${named(message)} »`,
  rust_crashed: "Le service s'est arrêté en plein calcul. Rien n'a été enregistré.",
  rust_too_long: ({ seconds }) => `Le service a dépassé ${number(seconds)} secondes : il a été arrêté.`,
  rust_too_much_memory: ({ mebibytes }) => `Le service a dépassé ${number(mebibytes)} Mo de mémoire : il a été arrêté.`,
  rust_answer_wrong: ({ field }) =>
    field ? `Le service n'a pas rendu « ${named(field)} » comme annoncé. Prévenez son développeur.` : "Le service n'a pas répondu comme annoncé. Prévenez son développeur.",
  rust_values_too_big: "Les valeurs données au service sont trop longues.",
  rust_file_missing: "Le fichier de ce service manque dans ce CRM. Choisissez de nouveau sa version pour le reprendre.",
  rust_file_asks: ({ what }) => `Ce fichier demande à sortir de sa boîte (${what.join(", ")}). Un service du CRM ne fait que calculer.`,
  rust_service_to_choose: ({ services }) => `Ce paquet contient plusieurs services : ${services.join(", ")}. Choisissez-en un.`,
  rust_service_gone: ({ service }) => `Cette version n'a plus le service « ${service} ».`,
  rust_change_used: ({ used_by }) => `Cette version retire ce qui est utilisé par ${uses(used_by)}. Retirez-le d'abord de là.`,

  automation_key_taken: ({ key, name }) =>
    `La clé « ${key} » est déjà celle de l'automatisme « ${named(name)} » de ce module.`,
  automation_exists: ({ name }) => `Ce module a déjà un automatisme « ${name} ».`,
  automation_changed: ({ by }) => `${by ?? "Quelqu'un"} vient de changer cet automatisme`,
  box_missing: "Ajoutez au moins une case.",
  box_key_taken: ({ key }) => `La clé « ${key} » est déjà celle d'une autre case.`,
  arrow_twice: "Une flèche part déjà de cette case à ce moment.",
  no_such_box: "Choisissez la case où aller.",
  box_out_of_reach: () => "Aucune flèche ne mène à cette case. Reliez-la à une autre, ou supprimez-la.",
  return_without_limit: "Cette flèche revient en arrière. Choisissez combien de fois au plus, et la suite après.",
  exit_returns: "Cette suite ramène en arrière sans fin. Choisissez une case qui n'y revient pas.",
  box_done_after: ({ rank }) => `Cette valeur vient de la case ${rank}, qui se fait toujours après celle-ci.`,

  // Each rule tells it in the words of the company.
  refused_by_rules: ({ rules }) => rules.map(({ message }) => named(message)).join(" "),
  refusal_rule_exists: ({ name }) => `Une règle s'appelle déjà « ${name} ». Choisissez un autre nom.`,
  unknown_refused_action: "Cette action n'existe pas, ou plus, pour ce type de fiche.",
  unknown_refused_field: "Ce champ n'existe pas, ou plus, pour ce type de fiche.",
  refusal_guard_missing: ({ name }) => `La règle « ${named(name)} » utilise un guard qui n'existe pas.`,
  relation_type_exists: ({ name }) => `Ce module a déjà un type de liaison « ${name} » entre ces objets.`,
  relation_type_used: "Des fiches sont reliées avec ce type, ou l'ont été. Archivez-le à la place.",
  relation_objects_fixed: "Des fiches sont reliées avec ce type, ou l'ont été : ses objets ne changent plus.",
  relation_type_archived: "Ce type de liaison est archivé : on n'en ajoute plus.",
  several_relations: ({ count }) =>
    `Impossible : ${plural(count, "fiche en a", "fiches en ont")} plusieurs.`,
  relation_out_of_reach: ({ module }) =>
    `Ce type de liaison utilise un objet du module « ${module} », que son module n'a pas coché dans « A besoin de ».`,
  relation_guard_missing: ({ name }) =>
    `Le type de liaison « ${named(name)} » utilise un guard qui n'existe pas.`,
  middle_not_own: "Seul un objet d'un module peut être au milieu.",
  nothing_in_the_middle: "Ce type de liaison n'a pas d'objet au milieu.",
  relation_off_guard: ({ guard }) => `Cette fiche ne remplit pas « ${named(guard)} ».`,
  already_related: "Cette fiche a déjà la seule liaison possible de ce type.",
  other_already_related: "L'autre fiche a déjà la seule liaison possible de ce type.",
  same_relation: "Ces deux fiches sont déjà reliées ainsi.",
  related_to_itself: "Une fiche ne se relie pas à elle-même.",
  related_record_archived: "Une des deux fiches est archivée : la liaison ne change plus.",
  workflow_key_taken: ({ key, name }) =>
    `La clé « ${key} » est déjà celle du workflow « ${named(name)} » de ce module.`,
  workflow_exists: ({ name }) => `Ce module a déjà un workflow « ${name} ».`,
  date_rule_changed: ({ by }) => `${by ?? "Quelqu'un"} vient de changer cette date. Rechargez la page.`,
  unknown_date: "Ce champ date n'existe pas, ou plus, pour ce type de fiche.",
  invalid_time: "Saisissez une heure, comme 08:00.",
  no_address_there: "Aucun compte n'est relié de cette façon à ce type de fiche.",
  date_out_of_reach: ({ module }) =>
    `Ce module ne dit pas qu'il a besoin du module « ${module} », qui apporte ces fiches.`,
  unknown_event_field: "L'évènement n'a pas ce champ.",
  date_value_unsuited: "Cette information ne convient pas à ce champ de l'évènement.",
  unknown_timezone: "Ce fuseau horaire n'existe pas.",
  workflow_changed: ({ by }) => `${by ?? "Quelqu'un"} vient de changer ce workflow`,
  start_missing: "Ajoutez au moins un départ.",
  step_missing: "Ajoutez au moins une étape.",
  step_key_taken: ({ key }) => `La clé « ${key} » est déjà celle d'une autre étape.`,
  first_step: "Le workflow commence ici : cette étape ne se supprime pas.",
  unknown_line: ({ key }) =>
    `Rien n'a la clé « ${key} » ici. Reprenez une clé qui a été lue, ou laissez-la vide pour un ajout.`,
  trigger_missing: "Choisissez ce qui fait passer à cette étape.",
  condition_missing: "Choisissez un guard : sans lui, les cas suivants ne seraient jamais essayés.",
  button_of_page: "Un bouton ne se règle plus dans un workflow : placez sur la page un widget « Bouton » qui déclenche l'évènement attendu.",
  no_such_step: "Choisissez l'étape où aller.",
  step_out_of_reach: ({ name }) => `On ne peut jamais arriver à l'étape « ${named(name)} ».`,
  change_of_nothing: "Seule une modification de la fiche elle-même peut préciser un champ.",
  same_value: "Choisissez une autre valeur : rien ne changerait.",
  unknown_event: "Cet évènement n'existe pas pour cet objet. Choisissez-en un autre.",
  asked_twice: "Le bouton demande déjà ce champ.",
  unknown_field: "Cet objet n'a pas ce champ. Il a peut-être été supprimé.",
  workflow_out_of_reach: ({ module }) =>
    module === "base"
      ? "Ce module n'a pas coché le module de base dans « A besoin de »."
      : `Ce module n'a pas coché celui de clé « ${module} » dans « A besoin de ».`,
  step_changed: ({ step }) =>
    step
      ? `La fiche a changé d'étape entre-temps. Elle est maintenant à l'étape « ${named(step)} ».`
      : "La fiche a changé d'étape entre-temps. Voici où elle en est.",
  condition_unmet: ({ otherwise }) =>
    otherwise ? sentence(named(otherwise)) : "Aucun cas n'est rempli : la fiche reste à son étape.",
  record_not_counted: "Ce workflow n'attend aucune fiche de cet objet.",
  records_to_settle: () => "Regardez d'abord ce que deviennent les fiches, et choisissez.",
  nothing_to_force: "La condition est remplie : il n'y a rien à forcer.",
  newer_version: ({ version }) => `Ce workflow est passé à la version ${version} entre-temps. Vérifiez la nouvelle étape, puis recommencez.`,
  latest_version: "Cette fiche suit déjà la dernière version.",
  followed_archived: "Cette fiche est archivée : elle n'avance plus. Restaurez-la d'abord.",
  action_key_taken: ({ key }) => `La clé « ${key} » est déjà celle d'une autre action.`,
  service_changed_since: ({ name }) => `« ${named(name)} » ne convient plus à un service en Rust qu'il appelle : il lui manque une valeur, ou il lit un résultat que le service ne rend plus.`,
  made_after: ({ step, moment, rank }) => {
    const where = workflows.momentOf[moment](named(step));
    return `Cette valeur vient de l'action ${rank} ${where}, qui se fait après celle-ci. Placez-la avant.`;
  },
  after_expiration: "L'étape expire avant : donnez un délai plus court, ou retirez cette action.",
  normal_after_expiration: "L'étape expire avant : donnez une durée normale plus courte.",
  never_late: "Le workflow se termine à cette étape : une fiche n'y est jamais en retard.",
  nothing_later: "Cette étape termine le workflow : rien ne peut s'y faire plus tard. Retirez cette action, ou ajoutez ce qui peut arriver à l'étape.",
  unknown_source: "Cette valeur vient de quelque chose qui n'existe pas ici. Choisissez-en une autre.",
  unsuited_source: "Cette source ne convient pas à ce champ.",
  unsuited_look: "Cette présentation ne va pas avec cette information.",
  follows_several: ({ link, instead }) =>
    `« ${named(link)} » peut mener à plusieurs fiches : on ne saurait pas laquelle suivre. ` +
    (instead.length > 0
      ? `Choisissez plutôt ${enumeration(instead.map((one) => `« ${named(one)} »`))}, qui mène à une seule.`
      : "Ajoutez à ce type de fiche un champ « Lien » vers une seule fiche, puis choisissez-le."),
  follows_another: "Ce lien mène à un autre type de fiche que celui à suivre.",
  not_single: ({ name }) => `Deux fiches peuvent avoir la même valeur dans « ${named(name)} » : on ne saurait pas laquelle faire avancer.`,
  unlike_fields: "Ces deux champs ne sont pas du même type.",
  no_fixed_record: "Un réglage ne désigne jamais une fiche ni une personne précise. Choisissez d'où elle vient.",
  nobody_there:
    "Ce champ reçoit la personne qui fait le passage. Personne ne l'a fait, et ce champ est obligatoire.",
  nobody_free: "Personne n'est libre dans l'équipe, et ce champ est obligatoire.",
  too_many_days: ({ max }) => `Au plus ${number(max)} jours.`,
  action_failed: (details) =>
    actionFailed(details, {
      passage: (step) => `Le passage à « ${step} » n'a pas pu se faire.`,
      notMade: (object, name) =>
        name ? `La fiche « ${name} » (${object}) n'a pas été créée.` : `La fiche (${object}) n'a pas été créée.`,
      failed: (rank, service) => `L'action ${rank}, « ${service} », a échoué.`,
      field: (field, why) => `Champ « ${field} » : ${why}`,
      nothingKept: "Rien n'a été enregistré.",
    }),
  webhook_name_taken: "Un service webhook porte déjà ce nom.",
  contract_address: "Écrivez une adresse web complète, qui commence par https://, sans mot de passe.",
  contract_not_public: "Cette adresse ne mène pas à un site public.",
  contract_silent: "Le site ne répond pas à cette adresse, ou trop lentement.",
  contract_refused: ({ status }) =>
    status === 404 ? "Il n'y a rien à cette adresse." : `Le site refuse de donner le contrat (code ${status}).`,
  contract_too_large: ({ max }) => `Ce contrat est trop gros : ${number(max / 1_048_576)} Mo au maximum.`,
  contract_unreadable: ({ line, column }) =>
    line === null
      ? "Ce contrat est illisible : ce n'est ni du JSON, ni du YAML."
      : `Ce contrat est illisible : erreur à la ligne ${number(line)}${column === null ? "" : `, colonne ${number(column)}`}.`,
  contract_too_complex: "Ce contrat est trop complexe pour être lu.",
  contract_version: ({ found }) =>
    found === null
      ? "Ce n'est pas un contrat OpenAPI. Il faut un contrat OpenAPI 3.1."
      : `Ce contrat est en version ${found}. Il faut un contrat OpenAPI 3.1.`,
  contract_without_webhook: "Ce contrat ne décrit aucun webhook.",
  calls_version: ({ found }) =>
    found === null
      ? "Ce n'est pas un contrat OpenAPI. Il faut un contrat OpenAPI 3.0 ou 3.1."
      : `Ce contrat est en version ${found}. Il faut un contrat OpenAPI 3.0 ou 3.1.`,
  contract_without_method: "Ce fichier n'est pas un contrat OpenAPI utilisable : il ne décrit aucune méthode à appeler.",
  contract_without_site: "Ce contrat ne nomme aucun site que le CRM peut appeler. Il faut une adresse complète, en https.",
  script_object_unknown: ({ object }) => `Le script lit une fiche de l'objet « ${object} », qui n'existe pas.`,
  script_object_out_of_reach: ({ object, module }) =>
    `Le script lit une fiche de l'objet « ${object} », mais ce module n'a pas coché ${module === "base" ? "le module de base" : `celui de clé « ${module} »`} dans « A besoin de ».`,
  category_exists: ({ name }) => `Une catégorie s'appelle déjà « ${name} ».`,
  unknown_category: "Cette catégorie n'existe plus. Choisissez-en une autre.",
  external_contract_name_taken: "Un contrat de ce nom est déjà dans ce module.",
  external_contract_changed: "Quelqu'un a enregistré ce contrat entre-temps.",
  site_unknown: "Choisissez un des sites du contrat.",
  site_to_choose: ({ sites }) => `Dites lequel de ces sites appeler : ${sites.join(", ")}.`,
  contract_part_missing: ({ part }) => `Ce contrat renvoie à une partie introuvable : ${part}.`,
  contract_too_scattered: ({ max }) => `Ce contrat renvoie à trop de fichiers : ${number(max)} au maximum.`,
  unknown_contract: "Ce contrat n'est plus dans « Contrats entrants ».",
  unknown_method: ({ name }) => `Le contrat n'a pas de méthode « ${name} ».`,
  identifier_script: ({ method, line, column }) =>
    `L'identifiant de ${method} a une expression incorrecte${line === null ? "" : ` : erreur à la ligne ${number(line)}${column === null ? "" : `, colonne ${number(column)}`}`}.`,
  identifier_changes: ({ method }) =>
    `L'identifiant de ${method} changerait à chaque message : il lit l'heure, le hasard ou un champ propre à chaque message.`,
  unknown_model: "Une marque RGPD porte sur une propriété que le contrat n'a pas.",
  contract_not_read: "Lisez d'abord le contrat de cette adresse.",
  contract_name_taken: "Un contrat de ce nom est déjà dans « Contrats entrants ».",
  contract_used: ({ used_by }) => `Ce contrat est utilisé par ${uses(used_by)}.`,
  webhook_method_used: ({ method, used_by }) => `La méthode ${method} est utilisée par ${uses(used_by)}. Retirez-la d'abord de là.`,
  transaction_exists: ({ module }) => `Cette méthode a déjà une transaction${module ? `, dans le module « ${named(module)} »` : ""}.`,
  transaction_changed: ({ by }) => `${by ?? "Quelqu'un"} vient de changer cette transaction. Rechargez la page.`,
  transaction_method: "Aucun service n'expose cette méthode.",
  transaction_without_step: "Ajoutez au moins une étape.",
  transaction_too_long: ({ max }) => `Trop d'étapes : ${number(max)} au maximum.`,
  transaction_table: "Choisissez une table de ce module.",
  transaction_parent: ({ object }) => `Il faut avant une étape qui enregistre la fiche « ${named(object)} ».`,
  transaction_message: "Ce texte n'est pas un message : il faut un objet JSON, entre accolades.",
  transaction_message_too_large: ({ max }) => `Ce message est trop gros : ${number(max / 1_048_576)} Mo au maximum.`,
  transaction_message_other: ({ method }) => `Ce message est celui d'une autre méthode : « ${method} ».`,
  transaction_missing: "Seules les lignes d'une table liée peuvent manquer : choisissez une table liée, ou gardez-les.",
  transaction_key: "Ce champ ne peut pas servir de clé. Choisissez un champ à valeur unique, qui existe encore.",
  transaction_script: ({ line, column }) => `Script incorrect${line === null ? "" : ` : erreur à la ligne ${number(line)}${column === null ? "" : `, colonne ${number(column)}`}`}.`,
  transaction_reads: ({ name }) => `Le script lit « ${name} », qui n'existe pas ici. Il peut lire event et les étapes précédentes.`,
  webhook_service_used: ({ used_by }) => `Ce service est utilisé par ${uses(used_by)}. Retirez-le d'abord de là.`,
  webhook_versions_full: ({ max }) => `Un service a ${number(max)} versions au plus. Supprimez d'abord la plus ancienne.`,
  webhook_last_version: "C'est la seule version de ce service. Supprimez plutôt le service.",
  webhook_sender_missing: ({ methods }) => `Ces méthodes ne disent pas qui envoie, dans la clé de leur transaction : ${list(methods)}. Dites si l'expéditeur doit y être ajouté.`,
  webhook_same_contract: "Ce contrat est le même que celui de la version actuelle.",
  transactions_to_review: ({ transactions }) => `Transactions à revoir avant de terminer : ${uses(transactions)}.`,
  webhook_service_changed: "Quelqu'un vient de changer ce service. Rechargez la page.",
  sender_format: ({ max }) =>
    `Cette clé peut avoir des lettres minuscules sans accent, des chiffres et des tirets : ${number(max)} caractères au maximum.`,
  sender_taken: "Un autre service a cet expéditeur, ou l'a eu. Choisissez-en un autre.",
  retention_days: ({ min, max }) => `Entre ${number(min)} et ${number(max)} jours. Un message n'est jamais gardé pour toujours.`,
  retention_too_long: ({ max }) => `${plural(max, "jour", "jours")} au maximum : c'est la limite de l'entreprise.`,
  retention_too_long_for: ({ service, max }) => `Le service ${service} garde ses messages plus longtemps que la limite de l'entreprise, ${plural(max, "jour", "jours")}.`,
  retention_confirm: ({ messages: { count } }) => `${plural(count, "message déjà reçu est concerné", "messages déjà reçus sont concernés")} par ce changement.`,
  retention_above: ({ services }) => `Ces services gardent leurs messages plus longtemps : ${services.map(({ name }) => name).join(", ")}.`,
  header_format: "Ce n'est pas un nom d'en-tête : des lettres, des chiffres et des tirets, sans espace.",
  secret_too_short: ({ min }) => `Trop court : ${number(min)} caractères au minimum.`,
  only_in_automations: "Seul un automatisme peut attendre. Dans un workflow, utilisez le délai d'une flèche.",
  unknown_automation: "Cet automatisme n'existe plus. Choisissez-en un autre.",
  automation_loop: ({ automation, with: others }) =>
    others.length > 0
      ? `L'automatisme « ${named(automation)} » et ${enumeration(others.map((one) => `« ${named(one)} »`))} se relancent entre eux sans fin : il est arrêté avant de repartir. Ajoutez une condition au départ de l'un d'eux.`
      : `L'automatisme « ${named(automation)} » se relance lui-même sans fin : il est arrêté avant de repartir. Ajoutez une condition à son départ.`,
  box_failed: ({ service, on, why }) =>
    [
      `« ${named(service)} » a échoué.`,
      on ? `Champ « ${named(on)} » : ${why}` : why,
      "Rien n'est prévu dans ce cas : l'automatisme s'est arrêté là.",
    ].join(" "),
  service_result_unknown: "Le CRM s'est arrêté ou n'a pas eu de réponse pendant l'appel : on ne sait pas si le service a agi. Vérifiez auprès du service.",
  run_ended: "Cet automatisme n'est plus en cours.",
  several_records: "Plusieurs fiches correspondent. Rien n'a été écrit.",
  run_archived: "La fiche est archivée : l'automatisme s'est arrêté.",
  workflow_loop: ({ to, with: others = [] }) =>
    others.length > 0
      ? `Ce workflow et ${enumeration(others.map((one) => `« ${named(one)} »`))} se relancent entre eux sans fin : il est arrêté avant de revenir à l'étape « ${named(to)} ». Ajoutez une condition au départ ou aux actions de l'un d'eux.`
      : `Le workflow se relance lui-même sans fin : il est arrêté avant de revenir à l'étape « ${named(to)} ». Ajoutez une condition à son départ ou à ses actions.`,

  preset_exists: ({ name }) => `Le preset « ${name} » existe déjà pour cet objet.`,
  unknown_preset_object: "Cet objet ne peut pas avoir de preset.",
  unknown_preset: "Ce preset n'existe plus. Rechargez la page.",
  unsuited_preset_source: "Cette source ne convient pas à ce champ.",
  several_default_presets: "Un seul preset par défaut pour chaque objet.",

  // The public forms.
  public_form_changed: ({ by }) => `${by ?? "Quelqu'un"} a modifié ce formulaire entre-temps. Rechargez la page.`,
  public_form_key_taken: ({ key }) => `Un autre formulaire a déjà la clé « ${key} ». Changez son nom en anglais.`,
  records_out_of_reach: () => "Ce module ne dit pas qu'il a besoin de celui de ces fiches.",
  field_not_asked: "Ce champ n'existe pas, ou ne peut pas être demandé à un visiteur.",
  field_repeated: "Ce champ est déjà demandé, ou déjà rempli d'office.",
  nothing_asked: "Un formulaire pose au moins une question.",
  unknown_duplicate_rule: "Ces fiches n'ont pas cette règle de doublon exacte.",
  site_format: "Adresse d'un site attendue, sans page : https://www.exemple.fr",
  page_format: "Adresse d'une page attendue : https://www.exemple.fr/merci",
};

/** Every reason the server has to refuse something. */
import { tableName } from "../names.ts";
import { type FailureTexts, number, type PermissionTexts, plural, type ReasonTexts } from "../words.ts";

export const failures: FailureTexts = {
  unreachable: "Le serveur ne répond pas. Vérifiez votre connexion, puis réessayez.",
  unreadable: "Le serveur ne répond pas correctement. Réessayez dans un instant.",
  internal: "Le serveur a rencontré un problème. Réessayez dans un instant.",
  unavailable: "Cette entreprise est indisponible pour le moment. Réessayez dans un instant.",
  unfinished: "La connexion n'a pas abouti. Recommencez.",
  unauthorized: "Votre session est terminée. Reconnectez-vous.",
  forbidden: "Vous n'avez pas le droit de faire cela.",
  too_many_attempts: "Trop d'essais. Attendez quelques minutes, puis réessayez.",
  identity_provider: "Le service de connexion n'a pas répondu comme prévu. Réessayez.",
  not_found: "Introuvable. Cet élément a peut-être été supprimé.",
  invalid: "Cette valeur est refusée.",
  conflict: "Un changement a été fait entre-temps. Rechargez la page.",
  bad_request: "La demande n'a pas été comprise. Rechargez la page, puis recommencez.",
};

export const permissions: PermissionTexts = {
  "schemas.write": "personnaliser les propriétés des fiches",
  "accounts.read": "voir les comptes",
  "accounts.write": "modifier les comptes",
  "accounts.archive": "archiver les comptes",
  "contacts.read": "voir les contacts",
  "contacts.write": "modifier les contacts",
  "contacts.archive": "archiver les contacts",
  admin: "administrer l'entreprise",
  member: "être membre de l'entreprise",
  manage_site: "administrer le CRM",
};

export const reasons: ReasonTexts = {
  required: "À remplir.",
  too_long: ({ max }) => `${number(max)} caractères au maximum.`,
  forbidden_character: "Contient un caractère interdit.",
  invalid_email: "Cette adresse e-mail n'est pas valide.",
  out_of_range: ({ min, max }) => `Entre ${number(min)} et ${number(max)}.`,
  record_changed: "Quelqu'un d'autre a modifié cette fiche entre-temps.",
  list_changed: "La liste a changé entre-temps. Recommencez.",
  chain_too_long: ({ max }) => `Trop de réactions en chaîne : ${number(max)} au maximum.`,
  missing_permission: ({ permission }) =>
    `Il vous manque ce droit : ${permissions[permission as keyof PermissionTexts] ?? permission}.`,
  invalid_tenant: "Cette entreprise n'existe pas.",
  missing_tenant: "Il faut dire de quelle entreprise il s'agit.",
  other_tenant_token: "Cet accès est réservé à une autre entreprise.",
  no_access: "Votre connexion n'ouvre pas cette entreprise.",
  single_tenant_session: "Votre connexion n'ouvre qu'une seule entreprise.",
  last_administrator: "Il faut garder au moins un administrateur.",
  unknown_role: "Ce rôle n'existe pas.",
  unknown_member: "Cette personne n'est pas membre de l'entreprise.",
  unknown_permission: ({ name }) => `Le droit « ${name} » n'existe pas.`,
  role_name_taken: "Un rôle porte déjà ce nom.",
  already_member: "Cette personne a déjà accès à l'entreprise.",
  already_administrator: "Cette personne administre déjà ce compte client.",
  already_invited: "Une invitation attend déjà cette personne. Annulez-la pour en créer une autre.",
  slug_taken: ({ free }) =>
    `Cette adresse est déjà prise.${free ? ` Essayez par exemple ${free}.` : ""}`,
  slug_reserved: "Cette adresse est réservée.",
  slug_format: "De 2 à 40 caractères : minuscules sans accent, chiffres et tirets.",
  culture_required: "Gardez au moins une langue.",
  closed_culture: "Cette langue n'est pas ouverte dans l'entreprise.",
  unknown_country: "Pays inconnu.",
  already_installed: "Le CRM est déjà installé. Connectez-vous.",
  password_length: ({ min, max }) => `De ${number(min)} à ${number(max)} caractères.`,
  wrong_credentials: "E-mail ou mot de passe incorrect.",
  invalid_challenge: "La connexion n'a pas abouti. Recommencez.",
  invalid_invitation: "Cette invitation n'est plus valable.",
  already_joined: "Vous avez déjà accès à cette entreprise. Connectez-vous.",
  account_exists: "Un compte existe déjà avec cet e-mail. Entrez son mot de passe.",
  no_password: "Cet e-mail se connecte sans mot de passe. Demandez-en un au support du CRM, puis rouvrez ce lien.",
  not_installed: "Le CRM n'est pas encore installé. Son administrateur doit d'abord créer son compte.",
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
  repository_key_needed: "L'adresse a changé : entrez la clé d'accès de ce dépôt.",

  key_format: "Clé : une lettre, puis des lettres sans accent, des chiffres ou des tirets bas.",
  key_taken: ({ key }) => `La clé « ${key} » est déjà prise.`,
  column_exists: ({ name, table }) =>
    `Le champ « ${name} » existe déjà dans la table ${tableName(table)}.`,
  property_exists: ({ name, archived }) =>
    `La propriété « ${name} » existe déjà.${archived ? " Elle est archivée : restaurez-la." : ""}`,
  property_used: "Des fiches utilisent cette propriété : archivez-la.",
  table_busy: "Des personnes travaillent sur ces fiches en ce moment. Réessayez dans un instant.",
  too_many_properties: "Cette table a atteint son nombre maximum de propriétés.",
  options_mismatch: "Il faut au moins un choix.",
  duplicate_option: ({ name }) => `Le choix « ${name} » est en double.`,
  nested_only_in_groups: "Seul un groupe de champs peut en contenir d'autres.",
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
  choice_expected: "Choisissez dans la liste.",
  group_expected: "Groupe de champs attendu.",

  unknown_account: "Ce compte n'existe pas.",
  group_in_itself: "Un compte ne peut pas faire partie de son propre groupe.",
  unknown_industry: "Ce secteur n'existe pas.",
  industry_archived: "Ce secteur est archivé, ou placé dans un secteur archivé.",
  industry_in_itself: "Un secteur ne peut pas être placé dans lui-même.",
  too_many_levels: ({ max }) => `L'arbre a ${max} niveaux au plus.`,
  industry_exists: ({ name, archived }) =>
    `Le secteur « ${name} » existe déjà à cet endroit.${archived ? " Il est archivé : restaurez-le." : ""}`,
  industry_used: "Des comptes utilisent ce secteur : archivez-le.",
  industry_not_empty: "Ce secteur en contient d'autres : déplacez-les ou supprimez-les d'abord.",
  last_type: "Il faut garder au moins un type.",
  type_exists: ({ name, archived }) =>
    `Le type « ${name} » existe déjà.${archived ? " Il est archivé : restaurez-le." : ""}`,
  type_used: "Des fiches utilisent ce type : archivez-le.",
  type_archived: "Ce type est archivé.",
  unknown_type: "Ce type n'existe pas.",

  already_linked: "Ce contact est déjà lié à ce compte.",
  already_there: "Ce contact l'a déjà.",
};

/** What other programs send to the company: who they are, their contracts, and what is about people. */
import { number, plural } from "../words.ts";

export default {
  title: "Services webhook",
  intro: "Un service webhook reçoit les données d'un autre logiciel et les donne à vos modules.",
  none: "Aucun service",
  add: "Ajouter un service",
  exposes: (count: number) =>
    count === 0 ? "Aucune méthode exposée" : plural(count, "méthode exposée", "méthodes exposées"),

  name: "Nom du service",
  example: "Exemple : Boutique en ligne",
  from: "Où est le contrat",
  address: "Adresse externe",
  space: "Contrats entrants",
  spaceHelp: "Les contrats que vous déposez ici peuvent servir à plusieurs services.",
  contractAddress: "Adresse du contrat",
  read: "Lire le contrat",
  reading: "Lecture…",
  contract: "Contrat",
  choose: "Choisissez un contrat",
  chooseFirst: "Choisissez d'abord un contrat.",
  emptySpace: "Aucun contrat pour l'instant. Déposez-en un.",
  deposit: "Déposer un contrat",
  depositHelp: "Un fichier JSON ou YAML, enregistré tout de suite.",
  nothingSaved: "Rien n'est enregistré.",
  usedBy: (services: string) => `Utilisé par ${services}`,
  unused: "Aucun service ne l'utilise",
  deleteContract: "Supprimer le contrat",

  here: "Adresse de cet environnement",
  inProduction: "Vous êtes en production. Un environnement de test a sa propre adresse et son propre secret.",
  inCopy: "Vous êtes dans un environnement de test. La production a sa propre adresse et son propre secret.",
  receivingAddress: "Adresse de réception",
  secrets: { hmac: "Secret", api_key: "Clé d'API" },
  savedOn: {
    hmac: (day: string) => `Enregistré : ${day}`,
    api_key: (day: string) => `Enregistrée : ${day}`,
  },
  noSecret: { hmac: "Aucun secret enregistré", api_key: "Aucune clé enregistrée" },
  replace: "Remplacer",
  refusedWithoutSecret: "Tous les messages sont refusés tant que rien n'est enregistré ici.",
  secretForOther:
    "La preuve d'identité a changé : ce qui était enregistré ne sert plus. Tous les messages sont refusés en attendant.",
  giving: { hmac: "Enregistrer le secret", api_key: "Enregistrer la clé d'API" },
  replacing: { hmac: "Remplacer le secret", api_key: "Remplacer la clé d'API" },
  replaces: "L'ancien cesse de fonctionner tout de suite. L'expéditeur reste le même.",
  secretHelp: "Le même que chez l'expéditeur. Il ne sera plus jamais affiché.",
  refusedToday: (count: number, time: string) =>
    `${plural(count, "message refusé", "messages refusés")} aujourd'hui, le dernier à ${time}`,
  refusedLately: (count: number, when: string) =>
    `${plural(count, "message refusé", "messages refusés")} ces 30 derniers jours. Le dernier : ${when}`,
  refusedBecause: (told: string, why: string | null) =>
    why ? `${told}. Raison du dernier refus : ${why}` : `${told}.`,
  refusals: {
    proof: "signature ou clé fausse ou absente. Vérifiez ces réglages.",
    time: "horodatage absent, ou à plus de 5 minutes de l'heure du CRM.",
    no_secret: "rien n'était enregistré pour vérifier l'expéditeur.",
    unreadable: "le message n'est pas un objet JSON lisible.",
    too_large: "le message dépasse 1 Mo.",
    not_exposed: "la méthode n'est pas exposée.",
    too_many: "trop de messages dans la même minute.",
  },

  reception: "Réception",
  sender: "Expéditeur",
  senderOfName: "Écrit dans chaque message reçu. Sans rien, il est fait du nom du service.",
  senderHelp: "Écrit dans chaque message reçu. Ceux déjà reçus gardent l'ancien.",
  contractKey: "Identifiant du contrat",
  contractKeyHelp: "Écrit dans chaque message reçu. Il ne change jamais.",
  methodIn: "Méthode lue dans",
  methodSources: { field: "Un champ du message", header: "Un en-tête" },
  methodField: "Nom du champ",
  methodHeader: "Nom de l'en-tête",
  identity: "Preuve d'identité",
  proofs: { hmac: "Signature HMAC", api_key: "Clé d'API" },
  hmacHelp: "Chaque message est signé avec un secret qui ne circule pas.",
  apiKeyHelp: "Moins sûre qu'une signature : la clé circule dans chaque message.",
  algorithm: "Algorithme",
  weak: (name: string) => `${name} (faible)`,
  weakHelp: "SHA-1 est un algorithme faible. Ne le gardez que si l'expéditeur n'en propose pas d'autre.",
  encoding: "Écriture de la signature",
  encodings: { hex: "Hexadécimal" },
  signatureHeader: "En-tête de la signature",
  prefix: "Préfixe",
  signed: "Ce qui est signé",
  signedParts: { body: "Le corps seul", timestamp_body: "L'horodatage et le corps" },
  timestampHeader: "En-tête de l'horodatage",
  separator: "Séparateur",
  margin: "Un message signé à plus de 5 minutes de l'heure du CRM est refusé.",
  headerNotSigned:
    "La signature ne protège pas les en-têtes : quelqu'un qui intercepte un message pourrait en changer la méthode.",
  keyHeader: "En-tête de la clé",

  methods: "Méthodes à exposer",
  expose: (method: string) => `Exposer ${method}`,
  count: (exposed: number, all: number) =>
    `${number(exposed)} sur ${number(all)} ${exposed > 1 ? "exposées" : "exposée"}`,
  lost: (names: string) => `Ce contrat n'a plus : ${names}. Ces choix seront retirés à l'enregistrement.`,
  reserved:
    "Ce contrat décrit des champs dont le nom est réservé au CRM, qui les ajoute lui-même à chaque message reçu :",

  structure: (method: string) => `Structure de ${method}`,
  quoted: (text: string) => `« ${text} »`,
  noBody: "Le contrat ne décrit aucune donnée JSON pour cette méthode.",
  onlyOne: (type: string) => `Cette méthode envoie une seule valeur : ${type}.`,
  property: "Propriété",
  model: (name: string) => `Modèle ${name}`,
  object: (path: string) => `Objet ${path}`,
  message: "Message",
  same: (model: string, many: boolean) => `comme ${model}${many ? " (liste)" : ""}`,
  also: (models: string) => `Avec aussi les propriétés de ${models}, décrites dans une autre partie.`,
  choice: "Une des formes possibles",
  required: "obligatoire",
  optional: "facultatif",
  kinds: {
    text: "texte",
    number: "nombre",
    integer: "nombre entier",
    boolean: "oui ou non",
    object: "objet",
    list: "liste",
  },
  formats: {
    "date-time": "date et heure",
    date: "date",
    time: "heure",
    email: "e-mail",
    uri: "adresse web",
    url: "adresse web",
    uuid: "identifiant",
  },
  wraps: { list: "liste", map: "par nom" },
  or: " ou ",
  orEmpty: ", peut être vide",
  unsaid: "type non précisé",

  personal: "RGPD",
  isPersonal: (what: string) => `RGPD : ${what}`,
  whole: "Tout ce modèle est traité comme personnel. Précisez plutôt les propriétés concernées.",
  shared: (model: string, methods: string) =>
    `Le modèle ${model} sert aussi à ${methods} : ses marques y sont reprises.`,
  clearing: (model: string) => `Retirer la marque RGPD : ${model} ?`,
  clears: (count: number): string =>
    count === 1 ? "Cette propriété ne sera plus marquée non plus :" : "Ces propriétés ne seront plus marquées non plus :",
  clear: "Retirer les marques",

  /** What a message is about. */
  identifier: {
    title: (method: string) => `Identifiant de ${method}`,
    help: "Il dit de quoi parle un message, par exemple de quelle commande. Deux messages sur la même commande ont le même identifiant.",
    way: "D'où vient l'identifiant",
    ways: { none: "Aucun identifiant", fields: "Un ou plusieurs champs", expression: "Une expression JSLT" },
    field: "Champ",
    addField: "Ajouter un autre champ",
    choose: "Choisissez un champ",
    joined: "Les champs sont réunis dans cet ordre, séparés par « / ».",
    gone: "Le contrat n'a pas ce champ.",
    noField: "Le contrat ne décrit aucun champ qui convienne. Écrivez plutôt une expression.",
    missingField: "Choisissez au moins un champ.",
    expression: "Expression",
    expressionHelp: "Elle lit le message reçu : $.numero pour un champ, [$.boutique, $.numero] pour en réunir deux.",
    missingExpression: "Écrivez une expression.",
    wrongAt: ({ line, column }: { line: number | null; column: number | null }) =>
      line === null
        ? "Cette expression ne peut pas fonctionner."
        : `Erreur à la ligne ${number(line)}${column === null ? "" : `, colonne ${number(column)}`}.`,
    shorten: "Raccourcir l'identifiant",
    shortenHelp: "Il fera toujours 16 caractères. L'original est gardé à côté.",
    personal:
      "Cet identifiant est marqué RGPD : il est calculé avec une donnée personnelle. Même raccourci, il désigne encore la même personne.",
    try: "Essayer sur le dernier message reçu",
    trying: "Essai…",
    obtained: "Identifiant obtenu",
    original: "Original",
    noMessage: "Aucun message de cette méthode n'est encore gardé ici.",
    changing: "Changer l'identifiant ?",
    changes: (methods: string) => `Des messages ont déjà été reçus pour ${methods}.`,
    mayChange: (methods: string) => `La production a peut-être déjà reçu des messages pour ${methods}.`,
    consequence:
      "Les prochains messages auront un autre identifiant : les nouvelles fiches ne retrouveront plus les anciennes. Les messages déjà reçus gardent le leur.",
    saveAnyway: "Enregistrer quand même",
  },

  /** A contract that another service has already. */
  copies: {
    title: "Contrat déjà utilisé",
    used: (service: string) => `Ce contrat est déjà utilisé par « ${service} ».`,
    otherVersion: (service: string) => `« ${service} » utilise une autre version de ce contrat.`,
    usedBySeveral: "Plusieurs services utilisent déjà ce contrat.",
    proposes: "Vous pouvez copier les réglages déjà faits, ou partir de rien.",
    which: "Service à copier",
    sameContract: "Le même contrat",
    anotherVersion: "Une autre version de ce contrat",
    accept: (service: string) => `Copier les réglages de « ${service} »`,
    refuse: "Partir de rien",

    from: (service: string) => `Copie de « ${service} »`,
    copied: "Ce qui est copié : méthodes exposées, marques RGPD, identifiants, réception et conservation des messages.",
    notCopied: "Ce qui ne l'est pas : expéditeur, secret ou clé d'API, adresse de réception et messages reçus.",
    apart: "Ensuite, chaque service a ses propres réglages : changer l'un ne change pas l'autre.",
    version: (version: string) => `Ce service a deux versions du contrat. C'est ${version} qui est copiée.`,
    changes: (service: string) => `Ce qui change par rapport au contrat de « ${service} »`,
    reviewed: "Les transactions qui ne fonctionnent plus seront marquées « À revoir ».",
    senderHelp: "Il distingue ce service de l'autre. Il est écrit dans chaque message reçu.",
    withTransactions: (count: number) =>
      count === 1 ? "Copier aussi sa transaction" : `Copier aussi ses ${number(count)} transactions`,
    later: "Sinon, une personne qui a le droit « créer des modules » pourra les copier plus tard, depuis le nouveau service.",
    withoutRight: (count: number) =>
      `${count === 1 ? "Sa transaction ne sera pas copiée" : `Ses ${number(count)} transactions ne seront pas copiées`} : il faut le droit « créer des modules ». Une personne qui a ce droit pourra le faire ensuite, depuis le nouveau service.`,
    secretAfter: "Une fois le service créé, son secret ou sa clé d'API vous sera demandé.",

    mixed: "Deux expéditeurs pourraient modifier la même fiche",
    overwrites: "Les deux services écrivent dans les mêmes tables. Si chacun a une commande C-1042, l'une remplace l'autre, car ces clés ne disent pas qui envoie :",
    key: (table: string, fields: string) => `table ${table}, clé ${fields}`,
    addSender: "Ajouter l'expéditeur (_sender) à ces clés",
    newField: (field: string, table: string) => `Le champ « ${field} » est créé dans la table ${table}.`,
    knownField: "Un champ de la table le contient déjà.",
    byHand: "Ici, le CRM ne peut pas le faire à votre place. Ajoutez l'expéditeur dans la transaction, après la copie :",
    otherToo: (service: string) =>
      `« ${service} » garde ses clés. Ajoutez-y aussi l'expéditeur : sinon, ses messages peuvent modifier les fiches du nouveau service, ou se mettre en erreur.`,

    waiting: (service: string) => `Les transactions de « ${service} » restent à copier`,
    waitingHelp: (service: string) => `Sans elles, les messages de « ${service} » arrivent mais n'enregistrent rien pour ces méthodes :`,
    toCopy: (count: number) => plural(count, "transaction à copier", "transactions à copier"),
    nothingWaits: "Aucune transaction à copier pour ce service.",
    onlyTransactions: "Les autres réglages de ce service sont réservés aux administrateurs.",
  },

  /** While the sender goes from a version of its contract to the next one. */
  versions: {
    one: "Version du contrat",
    two: "Deux versions du contrat",
    version: "Version",
    state: "État",
    last: "Dernier message en production",
    transactions: "Transactions",
    see: (version: string) => `Voir ${version}`,
    shown: "(affichée ci-dessous)",
    given: (version: string) => `Contrat ${version}`,
    accepted: "Acceptée",
    prepared: "En préparation",
    noMessage: "Aucun",
    noTransaction: "Aucune",
    states: {
      ready: (count: number) => plural(count, "prête", "prêtes"),
      review: (count: number) => `${number(count)} à revoir`,
      check: (count: number) => `${number(count)} à vérifier`,
    },
    saveFirst: "Enregistrez d'abord ce que vous avez changé sur cette page.",
    contractOf: (version: string) => `Contrat de ${version}`,

    changes: (version: string) => `Ce qui change avec ${version}`,
    changesFrom: (version: string) => `Ce qui change par rapport à ${version}`,
    looks: { removed: "Retiré", added: "Ajouté", changed: "Modifié" },
    method: "Méthode",
    whole: "Tout le message",
    becomes: (before: string, after: string) => `était : ${before}, devient : ${after}`,
    otherType: "change de type",
    nowOptional: "devient facultatif",
    nowRequired: "devient obligatoire",
    more: "D'autres changements ne sont pas montrés.",
    toReview: (fields: string) => `la transaction lit ${fields}. Elle est à revoir.`,
    toCheck: "la transaction est à vérifier. Le CRM ne peut pas savoir tout ce qu'elle lit.",
    renamed: (former: string, next: string) =>
      `Une méthode retirée a peut-être un autre nom dans ${next}. Vous pouvez y copier son réglage de ${former}.`,
    copyOf: (method: string) => `Copier le réglage de ${method}`,
    copyHelp: "Son identifiant et sa transaction sont copiés, et la méthode choisie est exposée.",
    copyTo: (version: string) => `Méthode de ${version}`,
    chooseMethod: "Choisissez une méthode",
    nowhere: (version: string) => `Toutes les méthodes de ${version} ont déjà une transaction.`,

    addHelp: (version: string) =>
      `Ce que vous avez réglé pour ${version} est copié. Ensuite, chaque version a ses propres réglages.`,
    same: (version: string) => `Ce contrat est le même que celui de ${version}. Il n'y a rien à ajouter.`,
    confirmAdd: "Ajouter cette version",

    removeThis: (version: string) => `Supprimer ${version}`,
    onlyOther: (version: string) =>
      `Une fois ces changements appliqués en production, seuls les messages de ${version} seront acceptés.`,
    lastOf: (version: string, when: string) => `Dernier message de ${version} en production : ${when}.`,
    neverOf: (version: string) => `Aucun message de ${version} n'est arrivé en production.`,
    noError: "Aucun message en erreur.",
    errors: (count: number) =>
      count === 1
        ? "1 message est encore en erreur : il ne pourra plus être rejoué."
        : `${number(count)} messages sont encore en erreur : ils ne pourront plus être rejoués.`,
    takesAway: (version: string) =>
      `Les transactions de ${version} sont supprimées avec elle. Ses messages et ses fiches restent.`,

    recognise: "Reconnaître la version",
    where: "Où lire la version",
    whereHelp:
      "L'expéditeur peut y écrire v1 ou v2, ou la version que le contrat se donne. Sinon, le CRM compare le message aux contrats.",
    nowhereTold: "Le message ne la dit pas",
    field: "Champ de la version",
    header: "En-tête de la version",
    unknown: "Si la version est inconnue",
    unknownHelp: "Quand le message respecte les deux contrats et que rien ne permet de les distinguer.",
    policies: {
      error: "Mettre en erreur",
      oldest: "Traiter comme la plus ancienne",
      newest: "Traiter comme la plus récente",
    },
  },

  /** How long the messages are kept as they came. */
  retention: {
    title: "Durée de conservation des messages",
    after: "Après ce nombre de jours",
    what: "Ce qui est fait",
    actions: { anonymise: "Anonymiser les champs « RGPD »", erase: "Effacer le message" },
    help: {
      anonymise: "Les champs que le contrat ne décrit pas sont vidés aussi. Les fiches créées par ces messages ne changent pas.",
      erase: "Le journal garde le service, la méthode, la date et le résultat. Les fiches créées par ces messages ne changent pas.",
    },
    atMost: (days: number) => `${plural(days, "jour", "jours")} au maximum : c'est la limite de l'entreprise.`,
    days: (days: number) => plural(days, "jour", "jours"),

    maximum: "Durée maximale de conservation des messages, en jours",
    maximumHelp: "Aucun service ne peut garder ses messages plus longtemps. Sans rien, il n'y a pas de limite.",
    saved: "Enregistré.",
    above: "Réduire la durée de ces services ?",
    aboveHelp: (max: string) => `Ils gardent leurs messages plus longtemps. Leur durée passe à ${max} :`,
    aboveOne: (service: string, days: string) => `${service} : ${days} aujourd'hui`,
    later: "Le nombre de messages concernés sera donné au moment d'appliquer ces changements en production.",
    reduce: "Réduire leur durée",

    confirm: "Changer aussi les messages déjà reçus ?",
    touched: (count: number) =>
      `${plural(count, "message déjà reçu est concerné", "messages déjà reçus sont concernés")} : ce qui est RGPD et la date prévue sont recalculés.`,
    atOnce: (count: number) =>
      `${plural(count, "message sera anonymisé ou effacé", "messages seront anonymisés ou effacés")} tout de suite. On ne pourra pas revenir en arrière.`,
    save: "Enregistrer et recalculer",
    received: "Messages déjà reçus",

    fresh: "Nouvelle, à relire",
    freshHelp: (version: string) => `Des propriétés n'étaient pas dans ${version}. Dites si elles sont RGPD.`,
    freshMethod: (version: string) => `Cette méthode n'était pas dans ${version}. Relisez toutes ses propriétés et dites lesquelles sont RGPD.`,
  },

  askDeletion: "Supprimer le service…",
  delete: "Supprimer le service",
  deletes:
    "Ses réglages, son adresse et son secret seront supprimés avec lui, dans cet environnement. Ses messages seront refusés ; ceux déjà reçus restent dans le journal. On ne pourra pas revenir en arrière.",
};

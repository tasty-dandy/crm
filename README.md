# CRM

CRM modulaire et multi-entreprises, en Rust et PostgreSQL. Il se construit bloc par bloc, comme un ERP : chaque module se branche sur les précédents.

L'analyse des solutions existantes et les prochaines étapes sont dans la [feuille de route](docs/feuille-de-route.md).

## Organisation

| Dossier | Rôle |
|---|---|
| `crates/kernel` | Le noyau : entreprises utilisatrices (*tenants*), personnes, rôles, connexion, base de données, journal des événements, branchement des modules |
| `crates/sandbox` | L'exécution des services écrits en Rust (WebAssembly), dans une boîte fermée : ni réseau, ni fichiers, ni heure. Pas un module. Moteur : `wasmi` |
| `crates/scripts` | L'exécution des scripts JSLT écrits par une entreprise, chacun dans un processus à part. Pas un module. Moteur : `urban-json` |
| `sdk` | De quoi écrire un service en Rust : la bibliothèque, l'outil d'essai, un exemple à copier et [le guide](sdk/GUIDE.md). Compilé à part du CRM ; `sdk/test.sh` essaie le tout |
| `crates/openapi` | La lecture des contrats OpenAPI : ce qu'un logiciel envoie, et ce qu'on peut lui demander. Pas un module |
| `crates/modules/schemas` | Les structures de données personnalisées, réutilisables par tous les modules |
| `crates/modules/guards` | Les guards : des conditions qui ont un nom, utilisables par tous les modules |
| `crates/modules/refusals` | Les règles « Refuser une action » : ce qu'une entreprise refuse de faire sur les fiches qui remplissent un guard |
| `crates/modules/presets` | Les presets : des valeurs de départ pour ce qu'on crée, données par le profil |
| `crates/modules/widgets` | Les widgets et le rangement des écrans : ce que chaque entreprise montre sur ses fiches, sans code |
| `crates/modules/filling` | Ce que les réglages ont en commun pour remplir et demander : copies d'une fiche, textes composés, boutons. Pas un module : il ne garde rien |
| `crates/modules/records` | Les fiches des objets que chaque entreprise crée dans ses modules, sans code |
| `crates/modules/search` | La recherche globale : retrouve les fiches par les champs que l'entreprise a choisis, leur aperçu, et les dernières que chacun a ouvertes |
| `crates/modules/linked` | Les lignes des tables que chaque entreprise lie à un objet, le sien ou un du CRM |
| `crates/modules/services` | Les services, avec une seule base : ceux du CRM sur les fiches, et ceux que chaque entreprise règle dans ses modules d'après un contrat OpenAPI, avec les tables qu'ils remplissent |
| `crates/modules/webhooks` | Les services webhook : ce que d'autres logiciels envoient à l'entreprise, d'après leur contrat OpenAPI, et ce qui y est personnel |
| `crates/modules/imports` | Les imports : un fichier Excel ou CSV remplit un objet, sans script |
| `crates/modules/transactions` | Les transactions : ce que les modules font des messages reçus, rangés dans leurs tables en tout ou rien |
| `crates/modules/agenda` | Les dates des fiches qui déclenchent un évènement, réglées par chaque entreprise, et leurs prochains départs |
| `crates/modules/public_forms` | Les formulaires publics : ce que n'importe qui remplit sans compte, qui crée une fiche ou la complète |
| `crates/modules/workflows` | Les workflows que chaque entreprise règle dans ses modules, sans code, et les fiches qui les suivent étape par étape. Moteur : `urban-workflow` |
| `crates/modules/accounts` | Les comptes clients : fiche, propriétés personnalisées, adresses, groupes, archivage, historique |
| `crates/modules/contacts` | Les contacts : fiche, e-mails et téléphones avec leur type, propriétés personnalisées, comptes où chacun travaille et sa fonction dans chacun, archivage, historique |
| `crates/modules/territories` | Le territoire de l'entreprise, découpé en cases (H3), et la case de chaque adresse |
| `crates/modules/views` | L'API des programmes : les vues du menu, leurs fiches, et le contrat qui les décrit. Il ne garde rien |
| `crates/modules/feed` | Les données pour les rapports : ce qu'Excel, Power BI ou un autre logiciel lit dans le CRM, par OData V4. Un administrateur choisit ce qui sort |
| `crates/odata-params` | La lecture des filtres OData. Notre copie d'une bibliothèque qui n'est plus suivie, que nous maintenons. Pas un module. Voir son `README.md` |
| `crates/app` | Le programme `crm`, qui assemble le tout et sert les écrans |
| `superset` | L'outil où l'on crée des rapports, réglé pour le CRM. Facultatif |
| `web` | Les écrans, en TypeScript et React. Un dossier par module dans `web/src/modules` |
| `web/src/map` | La carte, commune à tous les écrans, et son fond servi par le CRM |
| `web/src/property-grid` | La grille de propriétés, qui ne connaît rien du CRM et en sortira. Voir son `README.md` |
| `web/src/diagram` | Le diagramme de tables et de liens, qui ne connaît rien du CRM non plus |

## Démarrer

Il faut Rust, Node.js 22 et Docker.

```bash
docker compose -f compose.dev.yaml up -d
```

```bash
(cd web && npm ci && npm run build)
```

```bash
export DATABASE_URL=postgres://crm:crm@localhost:5432/crm
```

```bash
cargo run -- serve
```

Les bases se mettent à jour toutes seules. Ouvrir ensuite http://127.0.0.1:3000 : tant que le CRM est vide, il propose de créer votre compte. Le premier visiteur devient l'administrateur général : créer son compte dès la mise en ligne.

L'administrateur général règle les serveurs de bases et donne des ressources aux comptes clients. `allow-administration <e-mail>` donne ce droit à quelqu'un d'autre, `--revoke` le retire. Il ne vient d'aucun rôle, et n'ouvre aucune entreprise.

Une entreprise se crée depuis un compte client, dans la limite de ses ressources : un serveur, un nombre d'entreprises et un espace, ou « sans limite ». Chacun crée le sien en s'inscrivant, l'administrateur général aussi s'il veut ses propres entreprises. Sa base va sur le serveur attribué.

Plusieurs personnes peuvent administrer un compte client, et une personne peut en administrer plusieurs. On invite quelqu'un avec un lien, envoyé par [e-mail](#e-mails) ou à remettre soi-même : il sert une fois, pendant 7 jours, et n'ouvre un accès existant qu'avec son mot de passe. Un administrateur du compte client voit toutes ses entreprises sans y entrer d'office. Il peut s'en donner l'accès : l'évènement `user.let_in` l'écrit dans l'historique de l'entreprise. Retirer un administrateur annule aussi les invitations qu'il a faites, mais lui laisse ses accès aux entreprises. Le dernier ne peut pas être retiré.

L'espace compte pour toutes les entreprises du compte client. À 85 %, ses administrateurs sont prévenus. À 100 %, il ne peut plus créer d'entreprise. À 110 %, plus rien ne peut être ajouté ni modifié dans ses entreprises : le serveur n'y accepte que `GET` et `DELETE`, pour tous les modules (`entry_blocked`). Une route qui ne change rien doit donc être un `GET`. Donner plus d'espace débloque aussitôt. Les bases sont mesurées toutes les deux minutes ; un serveur qui ne répond pas garde sa dernière mesure. Supprimer des fiches ne libère pas forcément d'espace : PostgreSQL garde la place pour la suite.

Les copies, où l'on essaie des réglages, ont leurs propres ressources : les serveurs où elles peuvent aller, un nombre et un espace. Les seuils sont les mêmes, mais une copie trop grosse ne bloque que les copies, jamais les entreprises.

En ligne de commande, sans compte client ni limite : `create-tenant "Mon entreprise"`, puis `invite-admin <id-affiché> vous@exemple.fr`, qui affiche l'adresse où créer le compte.

Pour installer le CRM ailleurs, `cargo build --release` donne un seul fichier, `target/release/crm`, qui contient aussi les écrans.

Chaque entreprise a un nom court dans l'adresse, par exemple `/norelia`. Il est tiré de son nom, ou choisi avec `--slug`. Son administrateur le change dans « Réglages », ou la commande `set-slug <entreprise> <nom-court>`. L'ancienne adresse mène à la nouvelle.

### Une adresse par entreprise

L'administrateur général peut régler un host commun, par exemple `yoops.org`, depuis « Administrer le CRM ». Chaque entreprise a alors sa propre adresse : `norelia.yoops.org`.

- **Enregistrer ne bloque pas** : le host est gardé même s'il n'est pas prêt. Il est « en attente », et les entreprises gardent leur adresse. Le CRM vérifie chaque minute, en s'appelant lui-même, et l'utilise dès que ses adresses arrivent chez lui.
- **Pour qu'il soit prêt** : choisir un host dont `*.host` ne sert à rien d'autre, et le faire pointer vers le CRM, avec un certificat qui couvre ces adresses.
- **Adresse générale** : `CRM_PUBLIC_URL`, en https, est nécessaire et continue de marcher. C'est là que se trouvent l'administration et le retour des services de connexion.
- **Autres sites du même host** : indiquer leurs noms, pour qu'aucune entreprise ne les prenne.
- **Un host par CRM** : deux CRM ne peuvent pas partager le même.
- **En secours** : `set-host <host>` règle le host sans vérification, `set-host ""` le retire.
- **Session** : le navigateur garde une session par adresse. Le CRM la transmet de l'une à l'autre avec un code à usage unique, et se déconnecter ferme toutes ces sessions. Aucun cookie n'est partagé avec les autres sites du host.

Autres commandes : `create-token <entreprise> <nom>` et `revoke-token <entreprise> <jeton>` pour relier un autre logiciel, `reset-password <e-mail>` pour quelqu'un qui a perdu son mot de passe, `remove-code <e-mail>` pour le dernier administrateur général qui a perdu son téléphone et ses codes de secours.

## Une base par entreprise

| Base | Contenu |
|---|---|
| La base système, celle de `DATABASE_URL` | Les entreprises et l'emplacement de leur base, les personnes et leurs connexions, qui a accès à quoi, les services de connexion, l'adresse du site, les pays et les devises |
| La base d'une entreprise, comme `norelia_production` | Ses membres, leurs profils, leurs équipes et leurs rôles, ses réglages, ses comptes, ses contacts, ses propriétés, son historique et ses évènements |

- **Créer une entreprise** crée sa base. Le nom de cette base ne change plus, même si l'entreprise change de nom. Le compte PostgreSQL du CRM a donc besoin du droit `CREATEDB`, et de `CREATEROLE` pour les rapports en SQL, mais ne doit jamais être superutilisateur.
- **Création interrompue** : le CRM garde ce qu'il faut pour la finir (`system.creations`), et chaque étape peut être refaite. Un programme en marche reprend, en quelques secondes, celles que plus personne ne termine. La personne la voit « en cours » si elle dure plus de 2 secondes.
- **Création échouée** : elle attend que la personne choisisse de réessayer ou d'abandonner. La cause exacte est dans le journal du CRM. Depuis la ligne de commande, un échec ne laisse rien.
- **Bases des autres** : le CRM marque chaque base qu'il crée avec un commentaire. Il n'écrit pas dans une base sans cette marque et ne la supprime pas : il en crée une autre, comme `norelia_production_2`.
- **Étanchéité** : chaque base porte l'identifiant de son entreprise. Il est vérifié à chaque transaction : une mauvaise adresse donne une erreur, jamais les données d'une autre. Dans la base système, PostgreSQL filtre lui-même les lignes de chaque entreprise.
- **Mise à jour** : au démarrage, la base système d'abord ; si elle échoue, le CRM ne démarre pas. Puis chaque entreprise dans sa propre transaction : tout passe, ou rien ne change chez elle. Une entreprise pas encore à jour est « indisponible pour le moment », les autres ouvrent sans l'attendre. Plusieurs CRM lancés ensemble ne font pas deux fois le même travail.
- **Mise à jour échouée** : elle est retentée au plus une fois par minute, et au démarrage suivant. `list-tenants` montre chaque entreprise, sa base, sa version et l'erreur. La cause corrigée, `upgrade-tenants [entreprise]` la met à jour, et le CRM en marche la rouvre aussitôt.
- **En cas de panne** : une base qui ne répond pas rend son entreprise « indisponible pour le moment » (503, `unavailable`). Les autres continuent.
- **Deux bases, pas de transaction commune** : un accès est donné d'abord dans la base de l'entreprise, puis dans la base système, et retiré dans l'ordre inverse. Un arrêt entre les deux n'ouvre rien, et recommencer termine le travail.
- **Plusieurs serveurs** : l'administrateur du CRM en ajoute dans Administration › Serveurs de bases. PostgreSQL 16 ou plus récent, un compte avec le droit `CREATEDB` (et `CREATEROLE` pour les rapports en SQL), et `CRM_SECRET_KEY`. Les échanges sont chiffrés, sauf sur la machine du CRM, mais le certificat du serveur n'est pas vérifié. Pour l'instant, les nouvelles entreprises vont toutes sur le serveur du CRM.
- **Connexions** : une base que personne n'utilise n'en garde aucune, et une entreprise en utilise 5 au plus. Le CRM n'en ouvre pas plus de `CRM_CONNECTIONS` (50 par défaut, 20 au moins) vers un même serveur, base système comprise. Au-delà, une demande attend 5 secondes, puis reçoit « indisponible pour le moment ». Créer, copier ou mesurer une base en demande quelques-unes de plus : garder de la marge sous le `max_connections` de PostgreSQL (100 par défaut), surtout si plusieurs CRM partagent le serveur.

## Connexion et droits

Une personne a un seul compte, et peut accéder à plusieurs entreprises avec un profil dans chacune.

| Qui appelle | En-têtes |
|---|---|
| Une personne connectée | `Authorization: Bearer ses_…` et `X-Tenant: <entreprise>` |
| Un autre logiciel | `Authorization: Bearer crm_…` (accès complet à une seule entreprise) |

| Appel | Effet |
|---|---|
| `GET /api/auth/setup` | Savoir si le CRM est vide, sans jeton : `needed` |
| `POST /api/auth/setup` | Créer le premier compte, une seule fois. Il administre le CRM : `name`, `email`, `password`. Répond comme la connexion |
| `POST /api/auth/sign-up` | S'inscrire, sans jeton : `name`, `email`, `password`, et `terms` si des conditions d'utilisation sont publiées (voir [Textes légaux](#textes-légaux)). L'accès créé n'ouvre aucune entreprise. Répond comme la connexion |
| `POST /api/auth/customers` | Créer son compte client, un par personne : `name`. La personne en devient l'administrateur. Répond comme `GET /api/auth/me`, où il est dans `customers`, avec ses limites (`limits`, vide tant qu'il attend ses ressources) et ses entreprises (`tenants`), même celles où la personne n'entre pas |
| `GET /api/auth/customers/{id}/use` | L'espace occupé par les entreprises de son compte client : `used`, le détail par entreprise (`tenants`) et l'alerte en cours (`level` : `soon_full`, `full`, `blocked`, ou rien) |
| `GET /api/auth/customers/{id}/admins`, `DELETE …/admins/{personne}` | Les administrateurs de son compte client et les invitations en attente, en retirer un |
| `POST /api/auth/customers/{id}/invitations`, `DELETE …/invitations/{invitation}` | Inviter un administrateur : `email`, et `language` pour l'e-mail. Annuler une invitation. `sending` et `token` : comme pour un membre |
| `POST …/invitations/{invitation}/renew` | Faire un nouveau lien : `by_email` |
| `POST /api/auth/customer-invitation`, `POST …/preview` | Accepter une telle invitation, ou la voir avant, comme `/api/auth/invitation` |
| `POST /api/auth/customers/{id}/tenants/{entreprise}/access` | Devenir administrateur d'une entreprise de son compte client. Répond comme `GET /api/auth/me` |
| `POST /api/auth/tenants` | Créer une entreprise : `name`, le compte client (`customer_id`) et sa langue de référence (`culture`, `fr-FR` par défaut). Refusé si le compte client n'a pas de ressources, ou a atteint son nombre d'entreprises. La personne en devient l'administrateur. Répond comme `GET /api/auth/me` : l'entreprise est dans `tenants`, ou dans `creations` si elle n'est pas finie |
| `POST /api/auth/creations/{entreprise}/retry` | Réessayer une création échouée (`failure` : `unreachable` ou `unexpected`). Réservé à la personne qui l'a demandée |
| `DELETE /api/auth/creations/{entreprise}` | Abandonner une création échouée : sa base est supprimée et son nom court libéré |
| `POST /api/auth/login` | Se connecter : `email`, `password`, et `code` pour qui en a un (la réponse `code_expected` le demande). Donne le jeton (7 jours) et la liste des entreprises |
| `POST /api/auth/invitation` | Accepter une invitation : `token`, `password`, `name`, et `terms` comme pour s'inscrire. Si le compte existe déjà, donner son mot de passe actuel, et son `code` |
| `POST /api/auth/invitation/preview` | Voir une invitation avant de l'accepter, sans jeton : `token` |
| `GET /api/auth/me`, `POST /api/auth/logout` | Son compte, se déconnecter. `terms_to_accept` donne la version des conditions que la personne doit encore accepter |
| `POST /api/auth/password/forgotten` | Demander un lien pour un nouveau mot de passe : `email`, `language`, et `slug` si c'est depuis la page d'une entreprise. Répond 204 même si personne n'a cette adresse |
| `POST /api/auth/password/reset`, `POST …/preview` | Choisir ce mot de passe : `token`, `password`. Ferme toutes les connexions, puis en ouvre une, sauf pour qui a un code : il se connecte avec. Ou voir pour qui est le lien |
| `GET /api/auth/site` | Host commun et adresse générale, et si le CRM envoie des e-mails (`sends_emails`), sans jeton |
| `GET`, `PUT /api/auth/site/settings` | Régler `host` et `reserved_names`. Un host pas encore prêt est rendu dans `waiting_host`, avec ce qui manque dans `obstacle`. Réservé à l'administrateur général |
| `GET /api/auth/customers`, `GET …/{id}` | Les comptes clients : qui les a créés, leurs ressources (`resources`, vide tant qu'ils attendent) ce qu'ils utilisent et l'alerte en cours (`space_level`). Réservé à l'administrateur général |
| `PUT /api/auth/customers/{id}/resources` | Attribuer des ressources : `server_id` et `limits`, avec `tenants` (nombre d'entreprises) et `space_gb` (pour toutes ensemble), ou rien pour ne pas limiter. Dépasser la capacité du serveur, ou descendre sous ce qui est utilisé, est accepté : c'est l'écran qui prévient. `copies` dit où peuvent aller ses copies (`servers`), et leurs `limits` : `copies` et `space_gb`. Sans lui, pas de copie |
| `GET`, `POST /api/auth/servers`, `GET`, `PUT`, `DELETE …/{id}` | Serveurs de bases : `name`, `space_gb` (espace réservé au CRM) et `login` (`host`, `port`, `username`, `password`). Le mot de passe n'est jamais rendu. Un serveur qui contient des bases ne se retire pas. Réservé à l'administrateur général |
| `POST /api/auth/servers/test`, `POST …/{id}/test` | Essayer une connexion sans l'enregistrer, ou celle qui est enregistrée |
| `GET`, `PUT`, `DELETE /api/auth/translation` | La clé DeepL qui sert à proposer les noms dans les autres langues : `key`. Elle est essayée avant d'être gardée, et n'est jamais rendue. `usage` donne les caractères utilisés, `failure` ce qui ne va pas. Réservé à l'administrateur général |
| `GET`, `POST /api/auth/registries` | Les registres où les modules prennent des services en Rust : `name`, `address` et `access` (`username` et `key`, ou `null`). Chacun est essayé avant d'être gardé, et sa clé n'est jamais rendue. Avec le nombre de services qui s'en servent et la trace de ce qui a été fait. Réservé à l'administrateur général |
| `POST /api/auth/registries/test` | Essayer un registre sans rien garder |
| `GET`, `PUT`, `DELETE /api/auth/registries/{id}` | Un registre et les services qui en viennent. Sans `key`, celle qui est gardée reste. Le retirer, ou changer son adresse, est refusé tant qu'un service en vient |
| `GET`, `PUT`, `DELETE /api/auth/mailer` | Le Listmonk qui envoie les e-mails : `address`, `api_user`, `key`, `sender_name`, `sender_email`. Il est essayé avant d'être gardé, et la clé n'est jamais rendue. `unsent` donne les e-mails qui ne sont pas partis. Réservé à l'administrateur général |
| `POST /api/auth/mailer/trial`, `POST …/unsent/retry` | S'envoyer un e-mail d'essai, réessayer ceux qui ne sont pas partis |
| `GET /api/auth/legal` | Les textes légaux publiés (`terms`, `notice` : `number`, `published_at`, ou rien), sans jeton |
| `GET /api/auth/legal/{terms\|notice}?version=&language=` | Lire un texte, sans jeton : `body`, sa `language`, et toutes ses `versions`. Sans `version`, la dernière |
| `POST /api/auth/legal/terms/acceptance` | Accepter les conditions : `version`, `language`. Répond comme `GET /api/auth/me` |
| `GET /api/auth/legal/settings` | Les brouillons, les versions, les informations de l'éditeur et celles qui manquent (`missing`). Réservé à l'administrateur général, comme les trois suivants |
| `PUT /api/auth/legal/settings/publisher` | Les informations de l'éditeur : `company`, `address`, `registration`, `director`, `contact`, `host`, `host_address`, `data_country`, `jurisdiction` |
| `PUT`, `DELETE /api/auth/legal/settings/{terms\|notice}/{language}` | Le brouillon d'une langue : `body`, et `before`, le texte qu'on avait sous les yeux. Supprimer revient au texte du CRM en français, et retire le texte dans une autre langue |
| `POST /api/auth/legal/{terms\|notice}/publication` | Publier le brouillon : `revision`, celle qu'on a lue, et `asks` pour demander à chacun d'accepter |
| `GET`, `PUT /api/auth/backups` | Les sauvegardes de la nuit : `hour`, `timezone`, `days` (combien de jours elles sont gardées). `last` décrit la dernière nuit, `failed` les bases qui n'ont pas pu être sauvegardées. Réservé à l'administrateur général |
| `PUT`, `DELETE /api/auth/backups/storage` | Leur second emplacement, au format S3 : `address`, `bucket`, `region`, `key_id`, `secret`. Il est essayé avant d'être gardé, et le secret n'est jamais rendu. `waiting` dit combien de sauvegardes restent à y envoyer |
| `POST /api/auth/handoff`, `…/open` | Transmettre sa session à une autre adresse du CRM (voir `handoff.rs`) |
| `GET /api/auth/access/{entreprise}` | Ce qu'on peut faire dans une entreprise : `profile_name`, `is_admin`, `permissions`, `has_connections` (la personne a des connexions API, même coupées), ses langues, son pays de référence (`country`), et l'alerte d'espace (`space`) |
| `PUT /api/tenant` | Changer le `name`, le `slug` et le pays de référence (`country`, code ISO2, facultatif) de l'entreprise. Réservé à ses administrateurs |
| `GET /api/tenant/address`, `GET …/test` | Adresse de l'entreprise sous le host commun, utilisée ou non, et vérification qu'elle mène à ce CRM. Réservé à ses administrateurs |
| `PUT /api/tenant/timezone` | Changer le fuseau horaire de l'entreprise (`timezone`, nom IANA comme `Europe/Paris`, qui est celui de départ). Sert partout où rien d'autre n'est choisi, et fait partie des réglages versionnés. Réservé à ses administrateurs |
| `GET /api/tenant/currencies` | Les devises acceptées par l'entreprise (`currencies` : `code`, `is_reference`, `actions`), ce qui permet d'en accepter une (`accept`), et celle du pays de référence quand elle n'en fait pas partie (`proposed`). Ouvert à tous ses membres |
| `POST /api/tenant/currencies`, `DELETE …/{code}`, `PUT …/{code}/reference` | En accepter une (`code`, ISO 4217), la retirer, la mettre en référence. Rend la liste à jour. Fait partie des réglages versionnés. Réservé à ses administrateurs |
| `PUT /api/tenant/cultures` | Ouvrir des langues : `cultures`, et celle de référence (`culture`). Réservé à ses administrateurs |
| `PUT /api/auth/culture` | Choisir sa langue dans une entreprise : `tenant_id`, `culture` (vide pour suivre le navigateur) |
| `GET /api/auth/code` | Son code de connexion : depuis quand (`since`), et combien de codes de secours restent (`codes_left`) |
| `POST /api/auth/code/prepare`, `…/activate` | Créer son code : reçoit une clé pour son téléphone, puis prouve qu'il l'a avec `code`. Rend 8 codes de secours, une seule fois. Pour en changer, `password` est demandé |
| `POST /api/auth/code/withdraw` | Retirer son code, avec `password` |
| `POST /api/auth/codes/remove` | Retirer le code de quelqu'un qui a tout perdu : `email`, `language`. Ferme ses connexions et le prévient par e-mail. Réservé à l'administrateur général |
| `GET`, `PUT /api/entrance` | Comment on entre dans l'entreprise : `requires_code`, et `only_provider` pour n'entrer qu'avec ce service. Dit aussi qui serait gêné. Réservé à ses administrateurs |
| `PUT /api/auth/password` | Changer de mot de passe (`current`, `new`). Ferme les autres connexions |
| `GET /api/users`, `PUT /api/users/{id}` | Membres, changer un profil : `profile_id` |
| `GET /api/users/{id}/assigned` | Combien de fiches une personne a en charge, par type, et combien la désignent, par champ (`field`) |
| `DELETE /api/users/{id}?successor=…&fields=…` | Couper un accès. Ses fiches passent à `successor`, ou restent sans responsable. `fields` dit qui la remplace dans chaque champ qui la désigne : `<champ>:<personne>,…`. Personne dans les autres |
| `POST /api/users/{id}/restore` | Rendre un accès, avec le profil d'avant |
| `GET`, `POST /api/users/invitations`, `DELETE …/{id}` | Inviter : `email`, `profile_id`, et `language` pour l'e-mail. Le lien est valable 7 jours. `sending` dit ce que devient l'e-mail. Si rien ne l'envoie, `token` est à transmettre à la personne, et n'est donné que dans cette réponse |
| `POST /api/users/invitations/{id}/renew` | Faire un nouveau lien, envoyé (`by_email`) ou à transmettre. L'ancien ne sert plus |
| `GET /api/emails`, `PUT`, `DELETE …/{message}/{language}` | Textes des e-mails de l'entreprise (`invitation`, `forgotten_password`) : `subject`, `body`, `button`. Supprimer revient au texte du CRM. Réservé à ses administrateurs |
| `PUT /api/emails/look` | Leur `color`, et leur logo : `logo` vaut `keep`, `remove` ou `replace`, avec `content` en Base64 (PNG ou JPEG, 200 Ko au plus) |
| `POST /api/emails/preview`, `…/trial` | Voir un e-mail avant de l'enregistrer, ou se l'envoyer : `message`, `language`, `draft` |
| `GET`, `POST /api/profiles`, `PUT /api/profiles/{id}` | Profils : `name`, `role_id`, et `team_id` (facultatif) |
| `DELETE /api/profiles/{id}?successor=` | Supprime un profil. Ses membres et ses invitations passent au profil `successor`, obligatoire s'il y en a |
| `GET`, `POST /api/teams`, `PUT`, `DELETE /api/teams/{id}` | Équipes : `name`. En supprimer une garde ses profils, qui n'ont plus d'équipe. Si des fiches la désignent (`GET …/{id}/assigned`), `?successor=` est obligatoire : l'équipe qui la remplace, ou vide pour aucune |
| `GET`, `POST /api/roles`, `PUT /api/roles/{id}` | Rôles : `name`, `permissions`, et `scopes`, les fiches que chaque droit laisse voir : `{ "accounts.read": "team" }`, ou `own`. Un droit absent les laisse toutes voir |
| `DELETE /api/roles/{id}?successor=` | Supprime un rôle. Les profils qui l'ont passent au rôle `successor`, obligatoire s'il y en a |
| `GET /api/permissions` | Droits proposés par les modules installés : `name`, `needs`, le droit qui va avec, et `scoped`, s'il peut avoir un `scope` |
| `GET`, `POST /api/access-profiles`, `PUT`, `DELETE …/{id}` | Ses profils d'accès : `name`, `permissions`. `available` donne les droits que la personne peut y mettre, `gained` ceux reçus depuis le dernier enregistrement, `used_by` le nom des connexions qui s'en servent. En supprimer un qui sert demande `?successor=`, celui qui le remplace |
| `GET`, `POST /api/connections` | Ses connexions, et créer une clé d'API : `name`, `access_profile_id`, `end` (`"never"`, ou `{ "last_day": "2027-12-31" }`). `key` n'est donnée que dans cette réponse. `state` vaut `active`, `suspended`, `ended` ou `cut` |
| `GET /api/connections/all` | Celles de toute l'entreprise, pour qui a le droit de les gérer. Filtres : `search` (nom ou propriétaire), `kind`, `state`, `limit` (200 au plus), `offset`. Rend `items`, `total`, et `has_any` (l'entreprise en a, quels que soient les filtres) |
| `GET`, `PUT /api/connections/limit` | Seuil d'appels : `calls_per_minute`, le même pour chaque connexion de l'entreprise, et `most`, le plus qu'on peut choisir. Demande le droit de gérer les connexions |
| `GET /api/connections/{id}` | Une des siennes, ou n'importe laquelle avec ce droit. `permissions` et `scopes` : ce qu'elle peut faire aujourd'hui, c'est-à-dire son profil d'accès limité par les droits actuels de son propriétaire. `refused_today`, `last_refused_at` : appels refusés aujourd'hui par le seuil. `blocked`, là et dans les listes : ils le sont en ce moment |
| `DELETE /api/connections/{id}` | Couper une des siennes, ou n'importe laquelle avec ce droit, pour de bon. `cut_by` garde le nom de la première personne qui l'a coupée |

- Seuls les administrateurs gèrent les membres, les profils, les équipes et les rôles. Il en reste toujours au moins un.
- « Recevoir de nouvelles fiches » (`PUT /api/users/{id}/absence`, `until` : dernier jour sans, ou `null`) : chacun le dit pour soi dans « Mon profil », un administrateur pour les autres. La personne n'est alors plus choisie par ce qui répartit les fiches ; elle garde les siennes, se connecte, et on peut toujours lui en donner à la main. Elle en reçoit de nouveau le lendemain, sans rien faire.
- Un membre a un profil, et le profil donne le rôle, et une équipe s'il en a une. Ce qui s'ajoutera pour une personne ira dans le profil, jamais dans le membre.
- Chaque entreprise a deux profils d'office (`builtin`) : `admin` donne le rôle « Administrateur », `default` le rôle « Membre ». Ils ne se modifient ni ne se suppriment : seuls leurs presets se choisissent.
- Chaque entreprise a deux rôles d'office. « Administrateur » permet tout. « Membre » (`is_default`) permet de lire, créer, modifier et archiver les fiches de tous les modules, sans toucher aux réglages. Aucun des deux ne se modifie ni ne se supprime.
- Un rôle dit quelles fiches sont vues, par type : toutes, celles de l'équipe (`team`), ou les siennes (`own`). C'est le responsable de la fiche qui compte : `team` montre celles des personnes de la même équipe, et les siennes à qui n'a pas d'équipe. Une fiche sans responsable n'est vue que par ceux qui les voient toutes. Un champ ajouté peut en plus ouvrir une fiche à ceux qu'il désigne : voir « Champs qui désignent des personnes ».
- Une fiche qui n'est pas vue n'existe pas pour la personne : listes, totaux, adresse directe (404), historique, compte d'un contact. Elle ne peut pas non plus donner une fiche à quelqu'un dont elle ne voit pas les fiches (`owner_out_of_sight`). Les administrateurs et les jetons d'API voient tout. Les fiches copiées dans un environnement n'ont pas de responsable : un rôle limité n'y voit donc que celles qu'on lui donne.
- Un droit peut en demander un autre (`Permission::needing`) : modifier ou archiver demande de voir. Le serveur ajoute le droit manquant.
- « Créer des modules » (`schemas.create_modules`) demande celui sur les propriétés. Aucun rôle ne l'a au départ, sauf l'administrateur. Il permet aussi d'enregistrer une version dans une copie où la personne a accès. Appliquer en production, créer ou supprimer une copie, revenir à la dernière version, revenir à une sauvegarde et régler git restent à l'administrateur.
- « Créer et modifier les guards » (`guards.write`) ne demande aucun autre droit. Aucun rôle ne l'a au départ, sauf l'administrateur. Tous les membres lisent les guards.
- « Créer et modifier les presets » (`presets.write`) suit la même règle. Donner un preset à un profil reste à l'administrateur.
- « Forcer une étape d'un workflow » (`workflows.force`) ne demande aucun autre droit, et le droit de modifier une fiche ne le donne pas. Aucun rôle ne l'a au départ, sauf l'administrateur.
- Trois droits ouvrent l'API : connecter un agent (`api.connect_agent`), créer une clé (`api.create_key`) et gérer les connexions de tous (`api.manage_connections`). Aucun rôle ne les a au départ, sauf l'administrateur.
- Un **profil d'accès** dit ce qu'une personne laisse une application ou un agent faire à sa place. À ne pas confondre avec le profil d'un membre. Un des deux premiers droits suffit pour en créer, dans « Accès API », sous son nom dans le menu. Il ne contient que des droits que la personne a, et jamais les trois droits de l'API. Un droit qu'elle perd y reste sans effet, et reprend s'il lui est rendu. Un droit qu'elle reçoit n'y entre pas tout seul. Personne d'autre ne le modifie, même un administrateur ; qui gère les connexions voit ce que permet celui d'une connexion. Ce n'est pas un réglage : il change en production, n'est ni dans git ni dans les copies, et revenir à une sauvegarde garde ceux du moment.
- Une **clé d'API** (`crmkey_…`) laisse une application travailler à la place d'une personne. Elle s'envoie comme un jeton (`Authorization: Bearer`), sans `X-Tenant`. Elle peut ce que permettent à la fois son profil d'accès et les droits de la personne, relus à chaque appel, et ne voit que les fiches que la personne voit. Celle d'un administrateur n'administre rien, et aucune n'atteint les connexions ni les profils d'accès. Elle n'ouvre que [l'API des programmes](#api-des-programmes) : les adresses des écrans la refusent (403, `for_screens`).
- Un **agent** (type `agent`) se connecte sans clé : la personne l'autorise à l'écran. Il suit les mêmes règles que les clés, avec le droit « Connecter un agent » ([détail](#connecter-un-agent-sans-copier-de-clé)).
- Une clé n'est montrée qu'une fois. Seule son empreinte est gardée, dans la base système (`system.connection_keys`) ; le reste est dans la base de l'entreprise (`kernel.connections`). Une clé écrite dans une adresse est refusée (`key_in_address`) : les adresses finissent dans les journaux des serveurs.
- Une clé inconnue, coupée, finie ou suspendue reçoit la même réponse (401) : seul l'écran de la personne dit pourquoi. Elle est suspendue tant que la personne n'a plus le droit d'en créer. Couper l'accès de la personne coupe ses clés pour de bon ; changer de mot de passe ne les coupe pas.
- « Réglages › Connexions API » montre les connexions de toute l'entreprise à qui a le droit « Gérer les connexions API ». On y voit et on y coupe, sans modifier le profil d'accès de quelqu'un d'autre. Pour qui n'est pas administrateur, « Réglages » n'ouvre que cette page. Le propriétaire voit qui a coupé la sienne.
- **Seuil d'appels** (`auth/calls.rs`) : 120 par minute au départ, pour chaque connexion séparément. Il se change sur la même page et vaut dès la minute suivante, en production comme ailleurs : il n'est ni dans les lots, ni dans git, ni dans les copies, et un retour à une sauvegarde le garde. Au-delà, l'appel ne change rien et reçoit 429 (`too_many_calls`), avec les secondes à attendre dans `Retry-After` et `retry_after`. Les personnes à l'écran et les autres connexions ne sont pas gênées.
- `CRM_API_CALLS` (600 par défaut) fixe le plus qu'une entreprise peut choisir, pour tout le CRM. Une entreprise qui avait choisi plus est ramenée à ce plafond. Les appels sont comptés dans la mémoire de chaque programme : deux CRM lancés ensemble en laissent passer deux fois plus. Seuls les refus sont écrits, groupés, dans un compteur par connexion : ni l'historique ni le journal ne se remplissent.
- L'historique dit « Claire Morvan, via Site web ». `Context::user_id()` donne la personne, même quand une application travaille pour elle : ce qui est réservé à une personne seule passe par `connections::by_themselves`.
- Les jetons `crm_…` de `create-token` ne sont pas des clés d'API : ils ont tous les droits et n'appartiennent à personne.
- Couper un accès garde le nom de la personne dans l'historique. Chaque fiche qui change de responsable y a une ligne. Rendre l'accès ne rend pas ces fiches.
- Un changement de profil, de rôle ou un retrait d'accès prend effet immédiatement.
- Après 10 mots de passe faux en 15 minutes, l'adresse e-mail est bloquée jusqu'à la fin de ce délai.
- Après 10 inscriptions en 15 minutes depuis la même adresse réseau, les suivantes sont refusées jusqu'à la fin de ce délai. Derrière un proxy, `CRM_CLIENT_ADDRESS_HEADER` donne l'en-tête où il écrit l'adresse du visiteur (`CF-Connecting-IP` pour Cloudflare) : sans lui, tous les visiteurs comptent ensemble. Sans proxy, ne pas le régler : chacun pourrait l'écrire.
- L'adresse e-mail d'une personne qui s'inscrit n'est pas vérifiée. Elle ne donne donc aucun droit : une invitation demande toujours son lien.

### E-mails

Le CRM envoie les invitations et les liens de mot de passe oublié avec un [Listmonk](https://listmonk.app), le même pour toutes les entreprises. L'administrateur général le relie dans **Administration > E-mails**. Sans lui, rien ne change : on remet les liens soi-même.

- **Dans Listmonk** : créer un utilisateur de type API, avec les droits `templates:get`, `templates:manage` et `tx:send`. Le CRM y fait un seul modèle, « CRM (do not edit) », et garde ses textes chez lui. L'adresse de l'expéditeur doit être acceptée par le serveur d'envoi de Listmonk.
- **Chaque entreprise** change les textes, le logo et la couleur dans **Réglages > E-mails**, dans chacune de ses langues. Elle écrit du texte simple, jamais du HTML. Le bouton avec son lien, sa durée et la phrase du bas restent toujours.
- **Les liens** commencent par `CRM_PUBLIC_URL`, jamais par l'adresse d'une requête. Celui d'une invitation dure 7 jours, celui d'un mot de passe oublié 1 heure. Chacun sert une fois.
- **Un e-mail qui ne part pas** est réessayé pendant une heure, de moins en moins souvent, puis attend qu'on le demande. L'écran des membres et celui de l'administration disent pourquoi.
- **Contenu** : il porte un lien qui ouvre un accès. Il est chiffré avec `CRM_SECRET_KEY` pendant l'attente, effacé dès l'envoi, et jamais écrit dans les journaux. La ligne de l'e-mail, sans son contenu, est gardée 30 jours.
- **Limites** : 5 invitations en 15 minutes pour la même adresse, 100 par personne ; 3 liens de mot de passe pour la même adresse, 20 depuis le même réseau.
- **Code en plus du mot de passe** : il appartient à la personne, pas à une entreprise. Il est demandé à chaque fois qu'elle donne son mot de passe, où que ce soit. Chaque code ne sert qu'une fois, et 5 essais sont permis par quart d'heure. La clé est chiffrée ; des codes de secours, on ne garde que l'empreinte.
- **Règles d'entrée** : `check_entrance` les vérifie à chaque requête, donc aussi pour les connexions déjà ouvertes. Une copie suit les règles de sa production. Les clés d'API n'y sont pas soumises.
- **Service imposé** : le mot de passe n'ouvre plus l'entreprise, mais ouvre toujours les autres. Si le service est en panne, les administrateurs entrent avec leur mot de passe et leur code, et le journal le dit. Pour l'imposer, il faut être déjà entré avec et avoir un code.
- **Mot de passe oublié** : l'écran répond la même chose que l'adresse soit connue ou non. Qui n'a pas de mot de passe reçoit un e-mail qui le renvoie vers son service de connexion. Les textes d'une entreprise ne servent que pour ses membres.
- **Une copie** n'envoie rien.
- **Un e-mail de plus** : l'ajouter à `Message` et à `standard.rs`, dans `crates/kernel/src/emails/`, puis donner un `Outgoing` à la file dans la transaction de ce qu'il annonce.

### Textes légaux

Les conditions d'utilisation et les mentions légales valent pour tout le CRM. L'administrateur général les écrit dans **Administration > Textes légaux**, à partir d'un texte fourni, à faire relire par un juriste. Tant que rien n'est publié, rien n'apparaît nulle part.

- **Écrire** : du texte simple, jamais du HTML. Une ligne qui commence par `#` est un titre. Le nom de la société, l'hébergeur et les autres informations se remplissent une fois et sont repris dans les deux textes. S'il en manque une, le texte ne se publie pas.
- **Langues** : le français est obligatoire. Une langue sans texte montre le français. Rien n'est traduit tout seul.
- **Publier** crée une version qui ne change plus, avec les informations du moment. La base le garantit. Les anciennes versions restent lisibles par tous.
- **Accepter** : on coche une case pour créer son compte. Qui avait déjà un compte, ou entre par un service de connexion, accepte à sa prochaine ouverture. En publiant, on choisit de redemander à chacun ou non ; la première version le demande toujours. Les mentions légales se lisent, elles ne s'acceptent pas.
- **Tant qu'une personne n'a pas accepté**, le serveur refuse tout à sa session (403, `terms_to_accept`), sauf lire, accepter, se déconnecter, et corriger ces textes pour l'administrateur général. Les clés d'API, les agents, les messages reçus et les tâches de fond continuent.
- **Preuve** : qui, quelle version, dans quelle langue, quand (`system.legal_acceptances`). Elle ne se modifie pas et ne s'efface pas, même quand la personne perd ses accès.
- **Adresses** : `/conditions-utilisation` et `/mentions-legales`, que `?version=` ouvre sur une ancienne version. Aucune entreprise ne peut prendre ces noms courts.

### Connexion avec un service externe (OpenID Connect)

Chaque entreprise déclare ses propres services : Google, Microsoft, Keycloak… Elle peut en avoir plusieurs. Tout se fait dans **Réglages > Connexion**. Le serveur a besoin de deux réglages :

| Réglage | Rôle |
|---|---|
| `CRM_PUBLIC_URL` | Adresse du CRM, par exemple `https://crm.exemple.fr` |
| `CRM_SECRET_KEY` | Clé qui chiffre les secrets des services, les mots de passe des serveurs de bases et la clé de Listmonk. La créer avec `openssl rand -hex 32` et la conserver : si elle est perdue, il faut les ressaisir |
| `CRM_REGISTRY_ALLOW_PRIVATE_NETWORK` | `true` autorise aussi les registres de services en Rust situés sur le réseau interne. Sans elle, ils sont refusés |

Appels réservés aux administrateurs de l'entreprise :

| Appel | Effet |
|---|---|
| `GET /api/oidc-providers` | Services déclarés, avec leur `redirect_url` à recopier chez le fournisseur, le dernier test réussi (`tested_at`) et les personnes qui les utilisent (`people`) |
| `GET /api/oidc-providers/new` | Le `redirect_url` et l'`id` du prochain service, avant de le déclarer |
| `POST /api/oidc-providers` | Ajouter : `name`, `issuer`, `client_id`, `client_secret`, `domains`, et `id` si l'adresse de retour a été demandée avant. L'adresse `issuer` doit répondre. Personne ne voit encore le service |
| `POST /api/oidc-providers/{id}/test` | Commencer un test : n'ouvre aucune session et ne relie personne |
| `PUT /api/oidc-providers/{id}` | Modifier `name`, `client_id`, `client_secret` (gardé si absent), `domains`, `active`. Un service se propose (`active`) après un test réussi ; changer son identifiant ou son secret demande un nouveau test. Désactiver ferme les connexions ouvertes avec ce service, et est refusé si plus aucun administrateur ne pouvait entrer |

Pour Microsoft, `issuer` est `https://login.microsoftonline.com/<identifiant du client Microsoft>/v2.0`. L'adresse commune à tous (`common`) n'est pas acceptée.

Appels pour se connecter :

| Appel | Effet |
|---|---|
| `GET /api/auth/tenants/{nom-court}` | Page de connexion d'une entreprise, sans jeton : `id`, `name` et services proposés (`providers`) |
| `POST /api/auth/oidc/find` | Le service de quelqu'un d'après son `email` et, sur la page d'une entreprise, `tenant_id` |
| `POST /api/auth/oidc/start` | Commencer : `tenant_id`, `provider_id`, `email` si elle est connue, et `invitation` pour rejoindre l'entreprise. Donne l'adresse où envoyer la personne et un `flow_token` à garder dans le navigateur |
| `POST /api/auth/oidc/link` | Lier un service à son compte, une fois connecté : `tenant_id`, `provider_id` |
| `POST /api/auth/oidc/return` | Savoir à quelle adresse la connexion a commencé : `state` |
| `POST /api/auth/oidc/finish` | Terminer, au retour sur `/connexion/<provider_id>` : `provider_id`, `state`, `code`, `flow_token` |
| `POST /api/auth/oidc/claim` | Relier une identité encore inconnue à son compte, avec son mot de passe : `token` (donné par `finish`, valable 10 minutes), `email`, `password`, et son `code` |

**Le service trouvé par l'e-mail.** Un service peut avoir des domaines (`norelia.fr`) : qui saisit `claire@norelia.fr` part aussitôt chez lui. Une seule fois par onglet : au retour, le mot de passe reste possible. Sur la page générale, seules comptent les entreprises où la personne a déjà un accès. Sinon, n'importe quelle entreprise pourrait déclarer le domaine d'une autre et attirer ses collègues.

Une entreprise pourrait déclarer un service malveillant, qui se ferait passer pour n'importe qui. Pour cette raison :

- **Une seule entreprise ouverte** : la connexion par un service externe n'ouvre que l'entreprise qui l'a déclaré. Le mot de passe ouvre toutes celles de la personne.
- **Pas de lien automatique** : un compte qui a un mot de passe n'est jamais relié parce que l'e-mail est le même. Son propriétaire fait le lien lui-même, en donnant son mot de passe.
- **Réseau interne protégé** : le serveur ne contacte que des adresses publiques. `CRM_OIDC_ALLOW_PRIVATE_NETWORK=true` lève cette protection, pour un service interne : à réserver aux installations dont on connaît tous les administrateurs.

## Environnements

Une entreprise garde les versions de ses réglages dans un dépôt git à elle. Dans « Réglages › Environnements », un administrateur donne son adresse et une clé d'accès.

| Appel | Effet |
|---|---|
| `GET /api/environments` | La production puis ses copies, les versions de la plus récente à la plus ancienne, et le dépôt git (`null` s'il n'y en a pas) |
| `POST /api/environments` | Créer une copie : `name`, `source_id` (l'environnement copié) et `server_id` |
| `GET /api/environments/copies` | Ce qui reste pour créer une copie, les serveurs possibles, et `refusal` s'il manque quelque chose |
| `POST /api/environments/{id}/retry` | Reprendre une copie dont la création a échoué |
| `DELETE /api/environments/{id}` | Supprimer une copie, ou abandonner celle dont la création a échoué. `deleting` reste vrai tant que le serveur de sa base ne répond pas |
| `GET /api/environments/batch` | Dans une copie : ce qui a changé depuis sa version, ou `null` si ses réglages ne sont pas en cours de modification |
| `POST /api/environments/batch`, `DELETE /api/environments/batch` | Ouvrir un lot sans attendre le premier changement, ou revenir à la dernière version de la copie |
| `GET /api/environments/batch/back` | Ce que ce retour ferait : `to`, `changes` (combien de changements sont perdus), `lost` (ce qui a été saisi pour les essayer, et dans combien de fiches), `back` (ce qui revient, avec ses valeurs ou vide), et `action.off` si c'est refusé |
| `POST /api/environments/batch/close` | Enregistrer une version : `name` devient le nom de la nouvelle version. `number` est `null` si rien n'a changé |
| `POST /api/environments/version` | Dans une copie : prendre la dernière version, faite dans une autre. La suite se lit dans `update` de `GET /api/environments` |
| `GET /api/environments/{id}/update` | En production : ce que la version de cette copie y changerait. `used` : le réglage disparaît, mais des fiches l'ont |
| `POST /api/environments/{id}/update` | La mettre en production : `version`, le numéro qui a été montré, et `choices`, `keep` ou `erase` pour chaque réglage utilisé (pour un module, un objet ou une table : archiver ou supprimer pour de bon, et la réponse est obligatoire). `accepted` : les codes et les envois acceptés. `keys` : les clés d'accès des services qui n'en ont pas encore ici. La suite se lit dans `update` de `GET /api/environments` |
| `GET /api/environments/backups` | En production : celles de la nuit (`nightly`) et les 5 dernières faites avant un changement, avec la version ou le retour qui les a suivies |
| `GET /api/environments/backups/{id}` | Ce que ferait un retour à cette sauvegarde. `lost` : combien de fiches ont changé depuis, par type |
| `POST /api/environments/backups/{id}` | Y revenir. La suite se lit dans `update` de `GET /api/environments` |
| `PUT /api/environments/repository` | Relier un dépôt ou changer sa clé : `url`, `username`, `key`, `key_expires_on` (facultatif) et `branch`, celle de la production (inchangée si absente, `crm` au départ). Rien n'est gardé si le CRM ne peut pas y écrire |
| `POST /api/environments/repository/branches` | Les branches d'un dépôt, avant de le relier : `url`, `username`, `key`. `free` est faux si la branche contient autre chose, ou si c'est celle d'une copie |
| `POST /api/environments/repository/check` | Vérifier de nouveau, et envoyer les versions en attente. `problem` dit ce qui ne va pas |

- **Le CRM parle à git en `https`**, sans programme à installer. Il n'écrit que sur les branches des environnements et les étiquettes `v1`, `v2`… Un dépôt qui en a déjà, écrites par un autre, est refusé.
- **Chaque environnement a sa branche**, toujours placée sur la version qu'il utilise. Celle de la production se choisit avec le dépôt ; celle d'une copie est créée avec elle et porte son adresse. Mettre en production avance donc la branche de la production, un retour à une sauvegarde la recule. Une branche en retard est renvoyée toutes les 10 secondes, sauf si le dépôt a un problème : « Vérifier » la renvoie alors. Supprimer une copie supprime sa branche, sauf si quelqu'un d'autre y a écrit ou si le dépôt la protège ; les étiquettes gardent ses versions. L'ancienne branche de la production, elle, reste quand on en change.
- **Une version** contient les réglages (`settings/`, un fichier par table, et `modules/<clé>/` pour chaque module créé par l'entreprise), la forme de tables qu'il lui faut (`crm.json`) et un fichier SQL qui y mène depuis la version précédente (`supabase/migrations/`). Jamais de fiche (sauf les données de référence d'un module, dans son dossier), de personne ni de secret. Relier un dépôt enregistre la première, `v1`.
- **Les versions sont d'abord dans la base système.** Ce qui sera appliqué vient de là, jamais de git. Si l'envoi échoue, la version attend (`sent: false`) et « Vérifier » la renvoie. Si quelqu'un a changé une de ces branches ou une étiquette, le CRM le dit et n'écrit plus rien.
- **Une copie est une entreprise à part**, avec sa base et son adresse. Seule la personne qui l'a créée y entre au départ. Elle ne se crée que depuis la production.
- **Deux programmes la remplissent** : [Supabase](https://github.com/supabase/cli) applique les versions des réglages, [Greenmask](https://github.com/GreenmaskIO/greenmask) copie les comptes et masque les contacts. Le CRM n'écrit que leur configuration (`crates/kernel/src/environments/tools.rs`). Chaque module dit dans `copied()` quelles tables copier, et ce qu'il faut masquer : une nouvelle colonne qui contient des données personnelles s'y ajoute.
- **Ce qui est copié** : 1 000 comptes au plus, avec leurs comptes parents, et leurs contacts masqués. Ni l'historique, ni les évènements, ni les membres, ni les services de connexion.
- **Les réglages sont verrouillés dès la première copie**, pour toujours en production. La base elle-même refuse de les modifier (`kernel.settings_lock`) : une nouvelle table de réglages a besoin du même déclencheur.
- **Les réglages se modifient par lots, dans une copie.** Le lot s'ouvre tout seul au premier changement enregistré, fait à l'écran ou par un programme : personne n'a rien à ouvrir avant. Un changement refusé n'ouvre rien. Les fiches de la copie restent utilisables pour essayer les changements, avec les réglages du moment ; les automatismes, les workflows et l'API aussi. « Enregistrer une version » ferme le lot et fait une nouvelle version, sans les fiches saisies, qui restent dans la copie ; on peut continuer à modifier aussitôt. Un changement défait à la main ferme le lot, s'il n'en reste aucun : il ne bloque plus les autres copies.
- **Une seule copie à la fois peut changer les réglages**, et elle part de la dernière version. Sinon, le changement est refusé (`other_batch_open`, avec `environment` et `since`, ou `copy_behind`), et les écrans le disent dès l'ouverture, boutons grisés. Les fiches, elles, restent utilisables.
- **`copy` dans la réponse de `GET /api/auth/access/{id}`** : dans une copie, `version` (celle d'où elle part), `changes` (combien de changements depuis), `obstacle` (ce qui empêche de modifier, ou `null`) et `save` (l'action « Enregistrer une version », pour qui en a le droit et s'il y a des changements). Le bandeau de la copie est fait avec.
- **La règle est dans la base** : `kernel.enter_settings()`, appelée par les déclencheurs des tables de réglages, ouvre le lot dans la transaction du changement. `TenantTx::commit` l'inscrit dans la base système juste avant d'enregistrer, ou refuse le tout.
- **Revenir à la dernière version** (administrateur) : les réglages redeviennent ceux de cette version, et ce qui a été saisi pour les essayer part avec eux. Une valeur, une ligne ou un suivi de workflow s'efface et la fiche reste ; un objet créé depuis part avec ses fiches. `GET /api/environments/batch/back` dit tout cela avant. Tout se fait dans une seule transaction : en cas d'échec, rien n'a changé.
- **Deux verrous, tenus par la base elle-même** : les réglages là où ils ne se modifient pas, comme une production qui a des copies (`kernel.guard_settings`, refus `settings_locked`), et les fiches pendant qu'une version est appliquée ou une sauvegarde remise (`kernel.guard_records`, refus `records_paused`). Une nouvelle table de réglages a besoin du premier, une nouvelle table de fiches du second.
- **Un seul lot à la fois par entreprise**, et seulement dans une copie qui a la dernière version.
- **Une copie en retard prend la dernière version** : même méthode qu'en production, sans sauvegarde ni question, car ses fiches ne servent qu'à essayer. Elles perdent ce qui correspond à des réglages supprimés.
- **Mettre en production** : Greenmask sauvegarde la base pendant que l'équipe continue à saisir. La saisie est ensuite bloquée, les vérifications sont refaites, car une fiche a pu changer entre-temps, puis Supabase applique tout dans une seule transaction. Ce qui a été saisi pendant la sauvegarde est gardé, mais n'est pas dans cette sauvegarde : y revenir le compte parmi ce qui sera perdu. Si quelque chose échoue, rien n'a changé et la saisie est débloquée. Une propriété qui revient à une seule valeur est refusée avant de commencer, tant que des fiches de la production en ont plusieurs. Si le CRM s'arrête au milieu, il termine au redémarrage. Garder un réglage utilisé fait une version de plus, donnée aussi à la copie.
- **Supprimer une copie** : plus personne n'y entre, puis sa base est effacée. Si son serveur ne répond pas, le CRM réessaie chaque minute. Ses versions restent, les copies faites à partir d'elle aussi, et les réglages de la production restent verrouillés.
- **Les sauvegardes** vont dans le dossier `CRM_BACKUPS` (`backups` par défaut), lisible par le CRM seul : les 5 dernières de chaque entreprise faites avant un changement, et celles de la nuit. Voir « Sauvegardes ». Elles contiennent les vraies données.
- **Revenir à une sauvegarde** : la saisie est bloquée, la base est sauvegardée, puis Greenmask remet la sauvegarde dans une base neuve du même serveur. L'entreprise passe sur cette base d'un coup, et l'ancienne est effacée. Jusque-là, rien n'a changé et la consultation reste possible. Il faut donc sur le serveur la place d'une seconde base, le temps de l'opération. Les personnes gardent l'accès qu'elles ont aujourd'hui : un retour ne rouvre jamais un accès retiré.
- **Revenir à une sauvegarde de la nuit** marche aussi pour une entreprise qui n'a pas de copie. Si ses réglages n'étaient ceux d'aucune version, ils en deviennent une, dès qu'il y en a.
- **Une fiche supprimée reste dans les sauvegardes déjà faites**, jusqu'à ce que de plus récentes les remplacent.
- **Les changements se lisent en clair** grâce aux objets que déclarent les modules (`Module::objects`) : une table de réglages dont aucun objet ne parle empêche le CRM de démarrer. Pour les listes de valeurs, c'est l'objet qui porte la clé de la liste.
- **Un module déclare ses réglages** avec `Module::settings` : ses tables, chacune après celles dont elle dépend. `Module::restructure` donne les colonnes et les sous-tables à créer ou à retirer. `Module::removals` dit quelles fiches ont un réglage qui disparaît, et comment le garder ou l'effacer. `Module::corrections` dit quelles fiches ne permettent pas encore un changement, et comment n'y garder que la première valeur quand on revient en arrière. `Module::followed` dit ce qui suit encore un réglage qui disparaît alors. Leurs clés étrangères doivent être `DEFERRABLE`.
- **Un réglage qui appartient à un module de l'entreprise** se déclare avec `SettingsTable::in_modules`, qui donne la colonne de la clé du module : ses lignes sont alors écrites dans le dossier de ce module. `Module::check_settings` refuse des réglages qui ne tiennent pas ensemble, par exemple un module sans celui dont il a besoin : il est appelé avant d'appliquer une version. `Module::batches` donne les droits qui permettent d'ouvrir et de fermer un lot dans une copie.
- **La clé** est chiffrée avec `CRM_SECRET_KEY`, jamais relue, et ne part jamais vers une autre adresse que celle pour laquelle elle a été donnée.
- **L'adresse** suit les mêmes règles que celle d'un service de connexion : publique seulement, sauf avec `CRM_OIDC_ALLOW_PRIVATE_NETWORK=true`.

## Langues

Les écrans existent en français, anglais, espagnol, allemand et italien, avec 13 cultures (`fr-FR`, `en-GB`, `de-CH`…) qui règlent aussi les dates et les nombres.

- **L'administrateur** ouvre des cultures à son entreprise dans « Réglages » et désigne celle de référence, toujours ouverte.
- **Chacun** choisit la sienne dans le menu. Sans choix, celle du navigateur si elle est ouverte, sinon la référence. Si elle est fermée ensuite, la référence, et le choix revient à la réouverture.
- **Les noms créés par l'entreprise** (propriétés, listes de valeurs, normes, types d'adresse, d'e-mail et de téléphone, secteurs d'activité) ont un nom par langue : `{ "labels": { "fr": "Effectif", "en": "Headcount" } }`. Seul celui de la langue de référence est obligatoire : il remplace les autres quand ils manquent.
- **Le serveur n'écrit aucun texte.** Une erreur est un code, avec au besoin une raison et le champ en cause : `{ "error": { "code": "invalid", "field": "name", "reason": "required" } }`. L'écran la traduit.

## Pays, cultures, langues et devises

Un référentiel commun à toutes les entreprises, livré avec le programme et que personne ne modifie : `system.countries`, `system.cultures`, `system.languages`, `system.currencies`, `system.country_currencies`.

- **Un texte a un format** : une ligne, plusieurs lignes ou un schéma [Mermaid](https://mermaid.js.org). Il change la saisie et la largeur, pas ce qui est accepté. Un schéma est dessiné à part (`web/src/modules/schemas/diagrams/`), puis montré comme une image : rien de ce qu'une fiche contient ne s'exécute. Ajouter un format : `FieldType::formats` et la contrainte `fields_format_check`.
- **Un pays** a ses codes ISO2 et ISO3 et ses cultures. Il y en a 250 : ceux de la norme ISO 3166-1, et le Kosovo.
- **Une culture** relie un pays et une langue : `fr-CH` est le français de Suisse. C'est elle qui porte le LCID de Microsoft, car un pays en a autant que de langues. Toutes n'en ont pas reçu un.
- **Une devise** a son code ISO 4217 (`EUR`), son code numérique (`978`, un texte : `008` garde ses zéros), son symbole, son nom dans les cinq langues des écrans et son nombre de décimales. Plusieurs devises ont le même symbole, `$` ; celle qui n'en a pas a son code.
- **Les devises d'un pays** sont celles qui y ont cours aujourd'hui, la principale en premier : balboa puis dollar des États-Unis au Panama. L'Antarctique n'en a pas. Un test échoue si un autre pays n'en a plus.
- **D'où viennent les devises** : les codes et les décimales de la liste ISO 4217 du 1er janvier 2026, les noms, les symboles et les devises de chaque pays d'Unicode CLDR 49.1. Pour le Bhoutan et le Lesotho, les deux ne donnent pas la même en premier : la constante `MAIN` du script `currencies.mjs` en décide.
- **L'adresse d'un compte** n'accepte qu'un pays de cette liste.
- **Les 13 cultures des écrans** en font partie. Les autres n'ont pas de traduction : une entreprise ne peut pas les ouvrir.
- **Les jours fériés** viennent du package [calendarium](https://crates.io/crates/calendarium). La colonne `calendar` relie un pays à son calendrier dans le package. Il en couvre 110 ; les autres n'ont pas de jours fériés connus. Un test échoue si une nouvelle version du package ajoute un pays sans son lien.
- **Le pays de référence** d'une entreprise se choisit dans « Réglages ». Tant que personne ne l'a choisi, c'est celui de sa langue de référence. Il est proposé pour chaque nouveau compte et chaque nouvelle adresse.
- **Les devises acceptées** par une entreprise se choisissent dans « Réglages », et l'une est celle de référence : elle ne se retire pas. Tant que personne n'a rien choisi, il n'y en a qu'une, la principale du pays de référence. Changer de pays ou de langue n'y touche jamais : l'écran propose la devise du nouveau pays. Le pays de départ est gardé pour cela (`system.tenants.first_country`).
- **Les formats** : le pays d'un compte (`country`, facultatif) dit comment s'écrivent son numéro d'entreprise et son numéro de TVA, celui d'une adresse son code postal. Huit pays sont connus : FR, BE, CH, LU, DE, ES, IT, GB. Ailleurs, ou sans pays, rien n'est vérifié.
  - Une valeur s'écrit avec ou sans espaces et points ; elle est gardée sous une seule forme. Une mauvaise est refusée (`off_format`, avec `country`, `kind`, `fault`, `kept` et un `example`).
  - Changer le pays revérifie les valeurs. Une ancienne valeur fausse reste tant que personne n'y touche : `off_format`, dans la fiche, la signale.
  - Ajouter un pays : une ligne dans `crates/modules/schemas/src/formats.rs`, puis ses textes dans `web/src/i18n/<langue>/formats.ts`. La clé de contrôle n'est vérifiée que si une règle officielle la décrit (IDE suisse, code italien de 11 chiffres), et pour le SIREN, comme la norme « SIREN » du CRM.
- **Mettre à jour** : `crates/kernel/reference/countries.mjs` écrit les pays, les langues et les cultures, `currencies.mjs` les devises, à placer dans une nouvelle migration.

| Appel | Effet |
|---|---|
| `GET /api/reference/countries` | Pays et leurs cultures, sans jeton : `iso2`, `iso3`, `names`, `cultures` (`tag`, `language`, `lcid`), `currencies` (codes des devises, la principale en premier), `has_holidays` |
| `GET /api/reference/currencies` | Devises, sans jeton : `code`, `numeric_code`, `symbol`, `names`, `decimals` |
| `GET /api/reference/countries/{iso2}/holidays?year=2027` | Jours fériés, sans jeton, de 2020 à 2050 : `date`, `observed` (jour chômé, parfois reporté), `name`, `names`, `free`, `optional` (l'employeur peut ne pas le donner), `regions`, `exceptions` (ce que certaines régions font autrement). `unpublished` : fêtes dont la date officielle n'est pas encore connue |
| `GET /api/reference/languages` | Langues, sans jeton : `code`, `names` |

## API

### API des programmes

Ce qu'une application lit et fait avec une clé d'API. Elle voit et fait ce que la personne voit et fait à l'écran, ni plus ni moins.

| Appel | Effet |
|---|---|
| `GET /api/v1/openapi.json` | Le contrat, en OpenAPI 3.1, sans clé. « Accès API » y mène |
| `GET /api/v1/views` | Les vues : comptes, contacts, les listes des pages mises dans le menu, et les rapports. `name` ne change jamais, `label` suit la langue (`Accept-Language`) |
| `GET /api/v1/views/{vue}` | Ses colonnes, ses filtres et leurs valeurs, ses tris |
| `GET /api/v1/views/{vue}/records` | Ses fiches, par pages : `limit` (50, au plus 200), `offset`, `sort`, `search`, `archived`, et ses filtres. Sans rien, ce que montre la page quand on l'ouvre |
| `GET /api/v1/views/{vue}/records/{clé}` | Une fiche, avec les sections de sa page. Chaque section donne ses premières lignes et leur total ; `section`, `limit` et `offset` donnent la suite |
| `GET /api/v1/views/{vue}/actions/{action}` | Ce que demande une action de la liste, comme « Nouveau compte » : ses paramètres et leur valeur de départ. Avec `given` (des valeurs, en JSON), les paramètres qui en dépendent : `{"type": "link"}` pour un champ. Ne change rien |
| `POST /api/v1/views/{vue}/actions/{action}` | La fait, avec `values` et le `request` de la description. Rend la vue et la clé de la fiche à ouvrir |
| `GET` ou `POST /api/v1/views/{vue}/records/{clé}/actions/{action}` | Pareil pour une action d'une fiche |

- **Les actions** sont les boutons de l'écran. Une vue et une fiche disent les leurs (`actions`), avec `unavailable` et sa raison quand un bouton est gris. Sans le droit, l'action n'existe pas.
  - **Où elles sont écrites** : celles de toute fiche dans `crates/modules/views/src/deeds.rs`, celles d'un module dans son `deeds()` (modèle : `crates/modules/accounts/src/deeds.rs`). L'écran dessine les mêmes : `GET /api/views/{objet}/actions` et `/records/{id}/actions`, lus par `web/src/modules/records/actions.tsx`.
  - **Ce qu'une fiche a en plusieurs exemplaires** (adresses, e-mails, téléphones, contacts d'un compte, lignes d'une table liée) se déclare avec `Rows` (`crates/modules/schemas/src/rows.rs`), qui donne Ajouter, Modifier et Retirer. La ligne à changer est un paramètre (`line`, ou la fiche liée). Ajouter un contact à un compte rend la clé du contact ; le reste rend celle de la fiche.
  - **Ce que l'entreprise a posé sur une fiche** en fait partie : les étapes d'un workflow (`crates/modules/workflows/src/does.rs`), les widgets « Bouton », le « + » d'une liste et « Personnaliser la fiche » (`crates/modules/widgets/src/does.rs`). Leur clé dit ce qu'ils sont : `press_…`, `force_…`, `add_record_…`, `button_…`, `new_…`, `customize`, `reset_layout`.
  - **Un bouton parti entre la description et l'appel**, comme une étape déjà franchie, est refusé avec la raison que son module donne dans `deed_gone()`. `hold()` empêche deux appels d'agir en même temps sur la même fiche.
  - **Réservé aux administrateurs**, donc jamais à une clé d'API : anonymiser, déplacer un dossier vers une autre version, arrêter un automatisme.
  - **Une fiche fermée pour de bon**, comme une fiche anonymisée, n'a plus aucune action : son module le dit dans `is_closed()`.
  - **Refus** : toutes les erreurs des champs d'un coup (`errors`), avec l'action décrite de nouveau (`action`). Rien n'est enregistré.
  - **Ce qui n'est pas envoyé** garde sa valeur de départ.
  - **Le numéro `request`** : renvoyé après une coupure, il ne refait rien et rend la même fiche, pendant 30 jours. « Modifier » l'exige : si la fiche a changé depuis la description, l'appel est refusé avec ses valeurs actuelles.
- **La vue « Modules »** (`modules`, `crates/modules/views/src/modules.rs`) donne de quoi le CRM est fait, à qui a le droit « Créer des modules ». Elle est dernière dans la liste, et se lit comme les autres, en production aussi.
  - **Un module** s'ouvre avec ce dont il a besoin, ceux qui ont besoin de lui, puis une section par type d'élément (`object`, `linked_table`, `list`, `page`, `widget`, `workflow`…), même vide. Ce qui est commun à l'entreprise (guards, presets, normes, catégories de services) est marqué `shared`.
  - **Un élément** s'ouvre avec la même vue et sa propre clé. Un objet et une table liée donnent leurs champs, leurs liaisons et leurs règles de dédoublonnage, une liste ses valeurs.
  - **Ce qui est archivé** n'est donné que sur demande : `archived=true` pour les modules, `section=archived`, `archived_fields` ou `archived_values` pour le reste. Son nombre est toujours dit.
  - **Modifier les réglages d'une copie** (`batch.rs`) : la description de la vue dit dans `batch` si une modification est ouverte, par qui, depuis quand, et ce qui a changé. Le premier changement d'un programme l'ouvre, avec les mêmes droits ; `change_settings` l'ouvre sans rien changer. Il ne peut jamais la terminer ni l'abandonner : une personne le fait, à l'écran. En production, l'action n'existe pas (`only_in_copy`).
  - **Menus** (`crates/modules/schemas/src/menus.rs`) : le clic droit du schéma et les actions d'un programme sont la même liste. Une entrée ajoutée là est dans les deux. Tant qu'un programme ne sait pas la faire, `is_built()` la rend grisée (`only_on_screen`).
  - **Plusieurs lignes à la fois** (`list_building.rs`) : une liste se crée avec ses valeurs et se modifie en renvoyant le tout. Une ligne se reconnaît à sa clé. Une ligne absente est gardée : retirer est toujours une action à part. La réponse dit ce qui est ajouté, modifié et gardé (`parts`), ou tout ce qui est refusé d'un coup.
  - **Un objet ou une table liée avec ses champs** (`table_building.rs`, `field_lines.rs`) : même principe, les lignes sont les champs (`fields`), dans l'ordre voulu. Ceux que le CRM fournit n'y sont pas. Chaque réglage d'une ligne dit pour quels types il est (`detail`).
  - **Les données de référence d'un objet** (`reference_building.rs`) : section `reference` de l'objet. Plusieurs s'ajoutent en un appel (`records`), en tout ou rien. Leurs paramètres sont ceux d'une fiche (`name`, `extended.…`, `linked.…`), sans responsable. Retirer une donnée ne retire pas sa fiche en production : la réponse le dit dans `note`.
  - **Les pages d'un module** (`crates/modules/widgets/src/page_building.rs`) : « Ajouter une page » est une action du module. Une page ouverte donne son contenu dans l'ordre (sections, onglets, widgets) et ses réglages : menu, place, rôles (`roles.<id>`). Une nouvelle page n'est vue que par l'administrateur, et `note` le dit. La page d'une fiche ne se supprime pas : elle revient à son départ avec `reset_layout`.
  - **Composer une page** (`crates/modules/widgets/src/part_building.rs`) : chaque ligne du contenu d'une page s'ouvre, avec ses actions. Une section ou un onglet a « Ajouter dedans », dont `what` propose la même chose que le « + » de l'écran (`part_board.rs`) ; ce qui ne peut pas aller là y est aussi, avec la raison (`unavailable`). Le reste se règle (`part_settings.rs`), se déplace et se retire de la page. « Composer la page » (`arrange`) envoie tout en un appel : en tout ou rien, chaque élément reconnu par sa clé, et un élément absent reste à sa place. Ces réglages ne valent que pour cette page ; le contenu d'un widget se change sur le widget lui-même, donc partout. Annuler et rétablir restent à l'écran.
  - **Écrire une forme avec du code** (`crates/modules/widgets/src/forms/building.rs`) : « Ajouter une forme avec du code » (`add_form`) d'un module, puis modifier, retirer une place ou un fichier, supprimer. Seuls les fichiers et les places envoyés changent, les autres restent. L'aide de `files` dit tout ce que le code peut utiliser, avec un exemple. Une erreur donne le fichier (`files[0].content`), la ligne et la raison. `try` contrôle tout sans rien enregistrer, et rend dans `tried` les données que la forme recevrait. Le code est relu, jamais exécuté : la réponse le dit. Aucune action n'accepte un code : un administrateur le fait à l'écran, à la mise en production.
  - **Appeler un autre site** (`crates/modules/services/src/building.rs`) : « Ajouter un contrat externe » (`add_contract`) et « Ajouter un service » (`add_service`) d'un module. Le contrat se lit à son adresse ou se donne en entier, puis `find_methods` et `read_method` disent ce qu'on peut demander. Une erreur de script donne la ligne et la colonne. `try` montre ce qui part, la réponse et ce qui en est gardé ; un service qui envoie ou modifie ne part jamais d'un essai. Aucune action ne valide un site, ne demande ni ne rend une clé : la réponse dit à la personne où le faire. Ce qui attend un site se passe hors transaction (`build_ahead()`, puis `build()`).
  - **Un workflow** (`crates/modules/workflows/src/building.rs`) : « Créer le workflow » (`add_workflow`) d'un module l'envoie entier, avec ses départs, ses étapes, ce qui peut y arriver et leurs actions. Ce qu'il contient s'ouvre ensuite par sa clé, avec ses propres actions. « Modifier tout le workflow » (`arrange`) change plusieurs choses en un seul enregistrement, donc une seule version : une ligne absente est gardée. Tous les refus d'un workflow sont dits d'un coup, chacun avec sa ligne. Les fiches en cours finissent sur leur version, et la réponse dit combien. `try` d'une action montre ce que donne un texte sur une fiche.
  - **Un automatisme** (`crates/modules/workflows/src/automations/building.rs`) : « Créer l'automatisme » (`add_automation`) d'un module l'envoie entier : départs, cases (`boxes`), flèches (`arrows`) et valeurs. Une flèche se reconnaît à sa case et à son moment (`started`, `succeeded`, `failed`) ; si elle revient en arrière, elle dit combien de fois au plus (`max`) et la suite (`then`, une case ou `end`). Le reste est comme pour un workflow, dont il reprend la lecture des lignes (`automations/drafting.rs`). La réponse reprend les remarques « À vérifier » de l'écran, qui n'empêchent rien, et dit qui peut lancer un automatisme sans départ. Les cases se rangent toutes seules dans le schéma.
  - **Un évènement** (`crates/modules/schemas/src/event_building.rs`) : « Créer l'évènement » (`add_event`) d'un module l'envoie avec ses champs, en lignes comme ceux d'un objet. L'ouvrir rend ses champs, ce qui le déclenche (`sent_by`) et ce qui l'écoute (`heard_by`). Rendre un champ obligatoire alors que quelque chose ne le remplit pas est refusé avec la liste, sauf avec `confirmed`. Ceux du CRM se lisent sans se modifier.
  - **Une date qui déclenche un évènement** (`crates/modules/agenda/src/building.rs`) : « Ajouter une date » (`add_date`) d'un évènement. Décrite avec l'objet dans `given`, l'action dit ses dates, ses fuseaux, ses guards et d'où chaque champ peut venir. La réponse dit que la date vaut aussi pour les fiches qui existent déjà, et si rien n'écoute encore l'évènement. Supprimer demande `confirmed` : les prochains départs sont annulés.
  - **Un guard** (`crates/modules/guards/src/building.rs`) : « Créer le guard » (`add_guard`) depuis n'importe quel module, car il vaut pour toute l'entreprise. Ses conditions sont des lignes : `key` donne leur place (« 2.1 »), `in` le groupe ou l'objet relié qui les contient. `add_guard` décrit avec l'objet choisi donne les informations possibles et leurs comparaisons. Une condition absente est gardée, `removed` la retire. « Essayer » compte les fiches qui le remplissent, ou en regarde une, sans rien enregistrer. Changer les conditions d'un guard utilisé demande `confirmed`, après avoir dit où il sert, les fiches en cours concernées et les comptes avant et après.
  - **Un preset** (`crates/modules/presets/src/building.rs`) : `add_preset`, avec une ligne par champ : `value`, ou `source` pour une copie. Un champ donné seul n'est plus rempli. Changer ce qu'il remplit, ou le supprimer, alors que des profils le proposent ou que des imports l'utilisent, demande `confirmed`.
  - **Une norme** (`crates/modules/schemas/src/norm_building.rs`) : `add_norm`, puis « Essayer » sur une valeur. Changer la règle d'une norme utilisée demande `confirmed`, après avoir nommé les champs et compté les fiches qui ne la respecteraient plus. Celles du CRM se choisissent dans un champ, sans se modifier.
  - **Retirer et rétablir un module** (`crates/modules/schemas/src/whole_building.rs`) : `delete` d'un module dit ce qui part avec et ce qui change ailleurs, puis demande `confirmed`. Il ne le retire que de la copie. `bring_back` rétablit un module, un objet ou une table liée archivés, et demande `confirmed` si un autre module archivé revient avec. « Supprimer pour de bon » (`erase`) n'est jamais proposé à un programme : la production y perdrait ses données.
  - **Les widgets d'un module** (`crates/modules/widgets/src/widget_building.rs`) : « Ajouter un widget » est une action du module. Ses réglages viennent de sa forme (`widget_settings.rs`) : une forme ajoutée est proposée avec les siens, sans rien écrire dans l'API ni dans l'écran, qui lit la même liste (`GET /api/widgets/form`). Les colonnes sont la seule exception à « ce qui est absent est gardé » : elles se donnent en entier, et `parts.removed` dit ce qui part. Un changement qui touche plusieurs fiches, ou qui perd des réglages, n'est enregistré qu'avec `confirmed`.
  - **Un champ** (`field_building.rs`) : ses réglages dépendent de son type. Le serveur les dit tous, avec quand chacun est demandé (`when`) : la grille de l'écran les montre ou les cache, un programme ne reçoit que ceux du type donné. Une liaison vers un objet qui existe est un champ de type `link` ; des lignes propres à l'objet sont une table liée.
  - **Construire** (`crates/modules/views/src/building.rs`) : créer et modifier un module (`add_module`, `update_module`). Les paramètres sont les lignes de la grille de l'écran : les deux lisent `asked.rs`, dans `schemas`. Un programme n'envoie que ce qui change. Chaque module du programme donne ses actions dans `build_deeds()`, `build_form()` et `build()` (modèle : `crates/modules/schemas/src/building.rs`).
  - **Ajouter un type d'élément** : un `Kind` dans `crates/kernel/src/elements.rs`, puis `elements()` dans le module qui l'a, et `element()` pour ce qu'il contient.
- **Une seule définition** : chaque module dit ses colonnes, ses filtres, ses tris et le haut de ses fiches dans `listing()`. L'API et les écrans la lisent tous les deux (`GET /api/views/{objet}` pour les écrans, qui ne gardent que le dessin de chaque colonne). En ajouter une ici l'ajoute aux deux.
- **Seulement à l'écran** : les filtres `guard` et `off_rule`, où mènent des liens des réglages, et la colonne qui dit ce qui part en production.
- **Un widget écrit en TypeScript** donne ses données : les lignes et les valeurs que le CRM lui remet. Ce que son code calcule ou dessine n'y est pas.
- **Un bouton** n'est pas une section : il ne montre rien.
- **Ce qui n'existe pas** : une vue ou une fiche que la personne ne voit pas répond comme une inconnue (404). Un filtre, une valeur, un tri ou une section inconnus sont refusés, avec ceux qui existent.
- **Temps limité** : 10 secondes par appel, puis 503 (`too_slow`).
- **Changer une vue lue par l'API** : retirer une colonne ou la liste, sortir la page du menu, la supprimer, archiver l'objet ou le module prévient avant d'enregistrer, et n'empêche jamais. Ajouter, déplacer ou renommer ne prévient pas. Comptent les connexions de cet environnement qui ont lu la vue ces 30 derniers jours, sans celles qui sont coupées ou finies. Leurs noms demandent le droit « Gérer les connexions API ».
  - **Un seul endroit** (`view_reads.rs`, dans le noyau) : au moment d'enregistrer, `TenantTx::commit` compare les vues avant et après, et refuse une première fois (`views_read`). L'écran le demande partout de la même façon (`ViewReaders.tsx`), puis renvoie la même requête avec l'en-tête `X-Accept-Broken-Views`. Une page de réglages n'a rien à faire.
  - **En production**, l'aperçu d'une version le dit, avec les connexions de la production.
  - **Ce qui change dans une vue** est dit par `broken_views()` d'un module. La lecture est notée à part, au jour près (`kernel.connection_views`) : l'appel ne l'attend pas.
- **Le contrat** vient du code (`openapi.rs`). `crates/modules/views/contract/v1.json` garde ce qui est publié : un test échoue si un champ en disparaît ou change. Après un ajout, le mettre à jour :

```bash
PUBLISH_CONTRACT=1 cargo test -p crm-views
```

Pour vérifier qu'un outil du commerce le lit :

```bash
npx @redocly/cli lint crates/modules/views/contract/v1.json
```

#### Pour un agent, par MCP

Un agent, comme Claude, lit le CRM à l'adresse `/api/v1/mcp`, connecté par une personne (ci-dessous) ou avec une clé d'API (`Authorization: Bearer crmkey_…`). Il y trouve cinq outils, les mêmes appels que ci-dessus :

| Outil | Effet |
|---|---|
| `list_views` | Les vues. C'est par là qu'il commence |
| `describe_view` | Les colonnes, les filtres et les tris d'une vue (`view`) |
| `read_view` | Ses fiches : `view`, `filters` (`{"status": "customer"}`), `sort`, `limit`, `offset` |
| `open_record` | Une fiche : `view`, `key`, et `section`, `limit`, `offset` pour la suite d'une section |
| `call_action` | Une action : `view`, `key` pour une fiche, `action`. Sans `values`, la décrit et ne change rien. Avec `values`, même vides, la fait |

- **Aucune règle propre au MCP** : les deux passent par `crates/modules/views/src/calls.rs`, avec les mêmes droits. La vue est un paramètre : rien n'est à écrire pour un objet de plus. La bibliothèque est `rmcp`, celle du protocole.
- **Un refus** est un résultat (`isError`), avec ce qui existe : l'agent se corrige seul. Une clé absente, coupée ou finie reçoit 401.
- **Chaque demande est indépendante** : pas de session, et les droits sont relus à chaque fois.
- **Entreprise pleine** : le MCP envoie tout en `POST`, même pour lire. Le contrôle d'espace laisse donc passer cette adresse. Un outil qui change quelque chose doit le faire lui-même : `call_action` le fait (`check_change`).
- **Le contenu des fiches** ne va jamais dans la description des outils, où l'agent lit ce qu'il doit faire.

Pour l'essayer avec un client du commerce :

```bash
npx @modelcontextprotocol/inspector --cli http://127.0.0.1:3000/api/v1/mcp --transport http --header "Authorization: Bearer crmkey_…" --method tools/list
```

##### Connecter un agent sans copier de clé

On donne à l'agent l'adresse `{CRM_PUBLIC_URL}/api/v1/mcp`, la même pour toutes les entreprises : « Accès API » la montre à qui a le droit « Connecter un agent ». L'agent ouvre alors la page « Autoriser un agent » (`/autoriser`). La personne s'y connecte, choisit l'entreprise et un profil d'accès, et revient chez l'agent. C'est le standard OAuth 2.1, dans `auth/agents.rs` :

| Appel | Effet |
|---|---|
| `GET /.well-known/oauth-protected-resource`, `GET /.well-known/oauth-authorization-server` | Où et comment se connecter. Un refus 401 du MCP mène à la première. Absentes (404) sans `CRM_PUBLIC_URL` |
| `POST /api/oauth/register` | Un agent se présente : son nom et ses adresses de retour. Cela n'ouvre rien |
| `POST /api/oauth/token` | Il échange son code contre ses jetons, puis les renouvelle |

- **La connexion naît quand l'agent échange son code** : une demande refusée ou abandonnée ne laisse rien. Autoriser deux fois fait deux connexions. Elles se voient et se coupent comme les clés.
- **Un code** sert une fois, pendant 1 minute, avec le secret que seul l'agent connaît (PKCE, `S256`).
- **Deux jetons** : `crmagent_…` ouvre le MCP, et lui seul, pendant 1 heure. `crmrenew_…` en obtient de nouveaux, et change à chaque fois. Un ancien présenté plus d'une minute après son remplacement coupe la connexion : quelqu'un d'autre l'a. Seules les empreintes sont gardées, dans la base système (`system.agent_tokens`).
- **Droit retiré** : l'agent reçoit 403 (`missing_permission`), et reprend sans se reconnecter quand le droit revient. Connexion coupée : 401, et plus rien ne se renouvelle.
- **Une demande incorrecte** (agent ou adresse de retour inconnus) ne renvoie personne nulle part : le message s'affiche dans le CRM.

### Données pour les rapports

Un logiciel de rapports (Excel, Power BI ou un autre) lit les données du CRM par OData V4, un standard. Il ne peut rien modifier. Un administrateur choisit ce qui sort dans « Réglages », « Données pour les rapports ».

| Appel | Effet |
|---|---|
| `GET /api/v1/data` | Les tables que cette clé peut lire |
| `GET /api/v1/data/$metadata` | Leurs colonnes et leurs liens, en XML |
| `GET /api/v1/data/{table}` | Ses lignes, 5 000 par page au plus. `@odata.nextLink` mène à la suite. Options : `$select`, `$filter`, `$orderby`, `$top`, `$skip`, `$count`, `$expand` |
| `GET /api/v1/data/{table}({id})`, `GET /api/v1/data/{table}/$count` | Une ligne, et le nombre de lignes |
| `GET /api/v1/data/{table}({id})/{lien}`, et `…/{lien}/$count` | Ce qui est relié à cette ligne, avec les mêmes options qu'une table. Excel et Power BI l'appellent ligne par ligne quand on déplie une colonne liée : avec beaucoup de lignes, mieux vaut charger les deux tables, leur lien est déjà connu |
| `GET` et `PUT /api/feed/exposure` | Pour les administrateurs : ce qui est exposé |
| `GET` et `POST /api/feed/views`, `PUT` et `DELETE /api/feed/views/{id}` | Pour les administrateurs : les vues préparées |
| `GET /api/feed/views/preview` | Leurs premières lignes, et leur nombre de fiches, avant de publier |
| `GET`, `PUT` et `DELETE /api/feed/snowflake` | Pour les administrateurs : l'envoi vers Snowflake, et comment il se passe |
| `POST /api/feed/snowflake/try` et `/send` | Tester la connexion, et envoyer sans attendre la nuit |
| `GET /api/feed/copies/{objet}` | Les connexions qui lisent cet objet, pour le rappel affiché avant d'anonymiser |

- **Rien ne sort au départ.** Cocher un objet fait sortir ses lignes liées (adresses, e-mails…), ses tables liées et ses listes de valeurs. Une colonne « RGPD » reste décochée tant que personne ne l'a choisie. Une autre colonne ajoutée plus tard sort d'elle-même.
- **La clé d'API** demande le droit `feed.read` dans son profil d'accès, et dure un an au plus. Elle se donne en `Bearer`, ou comme mot de passe avec n'importe quel nom, ce que demandent Excel et Power BI. Elle ne lit que ce que son profil et la personne à qui elle est permettent.
- **Les noms techniques** (`account`, `m_ventes__deal`) viennent des clés, jamais des noms affichés : renommer un objet ou un champ ne casse aucun rapport.
- **Aucun objet n'est écrit dans ce module** : les tables viennent de ce que chaque module dit de ses fiches (`tables.rs`). Un objet, un champ ou une table liée de plus y est d'office.
- **Une vue préparée** (`views.rs`) est une table de plus : un objet, un guard, des colonnes, et celles d'une fiche liée quand elle est seule (`parent_id__name`). Elle sort même si son objet n'est pas exposé, mais demande le droit de le lire.
  - Les fiches archivées n'y sont pas.
  - Un guard qui contient « est moi » est refusé (`view_guard_about_me`) : le résultat changerait avec la clé. S'il le devient après coup, la vue ne sort plus et la page la montre « À corriger ».
  - Un guard ou un champ dont une vue a besoin ne se supprime pas : le refus dit laquelle.
- **L'envoi vers Snowflake** (`snowflake/`) remplit chaque nuit le compte Snowflake de l'entreprise avec ces mêmes tables et ces mêmes noms, en capitales. Il se règle en bas de la même page, seulement en production.
  - Le CRM fabrique une paire de clés : il n'y a aucun mot de passe. La clé secrète reste chiffrée dans la base système (`system.snowflake_keys`), l'autre est dans le script que l'administrateur de Snowflake exécute une fois. Rien ne part avant un essai réussi.
  - Tout est renvoyé à chaque fois, et remplace le précédent : ce qui a été supprimé ou anonymisé ici disparaît là-bas à l'envoi suivant. Une table qui n'est plus exposée y est supprimée. Ailleurs qu'en `~`, aucune table n'est jamais à moitié remplie.
  - Toutes les fiches partent, sans les droits de personne. Donner le rôle `CRM_SENDER_READER` à qui doit les lire.
  - Après un échec, le CRM réessaie chaque heure, et la page dit pourquoi. « Envoyer maintenant » n'attend pas la nuit.
  - Arrêter l'envoi oublie la clé. Les tables déjà dans Snowflake y restent.
  - Les tests utilisent un faux Snowflake (`tests/api/snowflake.rs`) : l'envoi n'a pas encore été essayé avec un vrai compte.
- **Les mêmes tables en SQL** (`sql_views.rs`) : chaque table est aussi une vue du schéma `report` de la base de l'entreprise, avec les mêmes noms, pour un outil qui parle SQL. Un nom de plus de 63 caractères y est raccourci.
  - Chaque personne a son propre compte PostgreSQL (`report_readers.rs`), créé au premier besoin. Il lit ces vues et rien d'autre, n'entre que dans la base de son entreprise, avec 5 requêtes à la fois et 5 secondes chacune par défaut.
  - Les vues sont les mêmes pour tous : elles demandent à chaque requête ce que la personne a le droit de voir. Un rôle changé ou une personne désactivée compte à la requête suivante. Sans le droit de lire un objet, sa vue est vide.
  - Elles se refont d'elles-mêmes à chaque changement de réglage. Changer un champ interrompt les rapports en train de lire, sans attendre.
  - Ces comptes demandent PostgreSQL 16 et le droit `CREATEROLE`. Sans eux, le CRM marche comme avant, sans ces comptes. L'installation donne ce droit d'elle-même : rien à faire. Seul un serveur de bases ajouté à la main demande qu'un administrateur de PostgreSQL le donne une fois, avec le nom du compte que le CRM y utilise :

    ```sql
    ALTER ROLE crm CREATEROLE;
    REVOKE ALL ON DATABASE postgres, template1 FROM PUBLIC;
    GRANT CONNECT ON DATABASE postgres TO crm;
    ```
- **Ce sont des réglages** : ils vont en production avec les autres. Une clé, elle, reste dans son environnement.
- **Limites** : 3 lectures à la fois par entreprise, 20 secondes chacune. Une page commence après la dernière ligne de la précédente : une fiche ajoutée entre-temps ne décale rien.

### Superset

Superset est l'outil où l'on crée des rapports dans le navigateur. Il tourne à côté du CRM, à une adresse à lui (`superset/`). Il est facultatif : sans lui, ou s'il est arrêté, le CRM marche comme avant.

- **Entrer** : qui a le droit « créer des rapports » (`reports.create`) a un bouton dans la page « Rapports ». Il arrive dans Superset déjà connecté, dans l'entreprise où il est. Superset n'a aucun mot de passe et aucun administrateur : sans passer par le CRM, il renvoie vers le CRM.
- **Sortir** : Superset redemande au CRM toutes les 5 secondes si la visite est encore permise (`auth/report_tool.rs`). Se déconnecter, être retiré de l'entreprise ou perdre le droit en fait sortir aussitôt.
- **Ce qu'on y voit** : les données cochées dans « Données pour les rapports », lues avec le compte PostgreSQL de chaque personne (ci-dessus). Chacun n'a donc que ses fiches, même avec une formule qu'il écrit lui-même. Rien de ce qui est lu n'est gardé.
- **Ce que l'entreprise y a** : une connexion, et un jeu de données par table, remis à jour à chaque entrée (`superset/crm.py`).
- **Un seul secret**, `CRM_REPORTS_SECRET`, est partagé entre le CRM et Superset. Le mot de passe de sa base et ceux des comptes en sont tirés. Le changer suffit à tous les changer : redémarrer les deux.
- **Sa base**, `crm_superset`, est créée par le CRM, qui la sauvegarde chaque nuit avec la base système et la remet avec elle.

| Variable du CRM | Rôle |
|---|---|
| `CRM_REPORTS_URL` | L'adresse publique de Superset. Vide : pas de Superset |
| `CRM_REPORTS_SECRET` | Le secret partagé, 32 caractères au moins |
| `CRM_REPORTS_INTERNAL_URL` | Où le CRM le trouve sur le réseau du serveur, `http://superset:8088` par défaut |

**Le mettre en route sur Komodo** :

1. Prévoir 1,5 Go de mémoire libre sur le serveur.
2. Dans Cloudflare, créer une adresse dans le même domaine que le CRM, vers le port 8531 du serveur (8541 pour uat).
3. Relancer l'Action `deploy-dev` en donnant cette adresse dans `CRM_REPORTS_URL`. Pousser sur `dev` livre le code, mais pas un réglage nouveau comme celui-là.

Pour s'en passer, enlever `reports` de `COMPOSE_PROFILES` et vider `REPORTS_URL` dans le `.toml`.

`superset/tests/live.py` essaie le parcours entier avec un vrai CRM et un vrai Superset. Les versions de `superset/requirements.txt` sont celles de cet essai : le rejouer avant d'en changer une.

### API des écrans

| Appel | Effet |
|---|---|
| `GET /health` | État du serveur (sans jeton) |
| `GET /api/modules` | Modules installés |
| `GET /api/structure` | Ce que montre l'écran « Modules » : modules, tables, champs du CRM et liens, avec leur nom dans chaque langue. Les champs ajoutés par l'entreprise sont dans `/api/schemas` |
| `GET /api/schemas/modules/{module}/actions` | Ce qu'on peut faire dans un module (`base` pour celui du CRM) : sur son diagramme (`module`), sur chaque table et chaque liste (`tables`), sur chaque champ ajouté (`fields`) et sur ceux du CRM (`supplied_field`). Une action a une clé, un nom dans chaque langue, et `off` : la raison quand elle n'est pas possible, la même que dans un refus |
| `GET /api/schemas/new-module/form`, `…/modules/{module}/form` | Ce que demande « Nouveau module », ou « Modifier » pour un module : `action`, les groupes et les champs de sa grille (`parameters`), chacun avec sa clé, son nom, son aide, s'il est obligatoire, et `off` : pourquoi il ne peut pas être choisi, comme un module qui ferait un cercle |
| `GET /api/schemas/modules/{module}/new-object/form`, `…/objects/{objet}/form`, `…/linked_tables/{objet}/{clé}/form`, `/api/schemas/tables/{objet}/new-linked-table/form`, `/api/schemas/new-list/form`, `/api/schemas/lists/{liste}/form` | La même chose pour un objet, une table liée et une liste de l'entreprise. `choices` : les modules où une nouvelle table peut être rangée |
| `GET /api/accounts` | Liste. Filtres : `search`, `status`, `assigned_user_id`, `industry` : la clé d'un secteur (avec ses sous-secteurs), `off_rule` : l'identifiant d'une propriété (seulement les comptes dont une valeur ne respecte pas sa norme ou ses limites), `guard`, `archived`, `limit`, `offset` |
| `POST /api/accounts` | Créer. Obligatoires : `name`, `status` (`prospect`, `customer`, `inactive`). `assigned_user_id` : le membre responsable. `industry` : la clé de son secteur. `parent_id` : le compte auquel il est rattaché, jamais lui-même ni un de ceux qui en dépendent. `country` : le code ISO2 de son pays, qui décide du [format de ses numéros](#pays-cultures-langues-et-devises) |
| `GET /api/accounts/{id}` | Fiche et adresses. Avec `?at=2026-12-27T14:00:00Z` : telles qu'elles étaient à cette date |
| `PUT /api/accounts/{id}` | Remplacer la fiche : `{ "version": 1, "account": { … } }`. Un champ absent est vidé. Refusé (409) si quelqu'un l'a modifiée depuis |
| `POST /api/accounts/{id}/archive`, `/restore` | Archiver, restaurer |
| `GET /api/accounts/{id}/history` | Derniers changements, avec chaque ligne de la fiche avant et après, sans celles des autres fiches changées en même temps. `limit` : 100 au plus. `before` : ceux qui précèdent cet événement |
| `POST /api/accounts/{id}/addresses` | Ajouter une adresse. `kind` est la clé d'un type d'adresse, `extended` les champs ajoutés par l'entreprise. `is_primary` en fait l'adresse principale, à la place de celle qui l'était. Un compte en a une au plus, et sans ce champ elle ne l'est pas. `is_verified`, avec `latitude` et `longitude` si on les a : elle est telle qu'un service l'a trouvée |
| `PUT`, `DELETE /api/accounts/{id}/addresses/{id}` | Modifier, retirer une adresse. Sans `is_verified`, elle reste vérifiée tant que la rue, le code postal, la ville et le pays ne changent pas |
| `GET /api/accounts/address-types` | Les types d'adresse de l'entreprise. Au départ : `billing`, `shipping`, `other` |
| `POST /api/accounts/address-types`, `PUT …/{id}`, `PUT …/order` | Ajouter (`labels`, et `key` pour choisir sa clé), renommer (`labels`), ranger (`values`). Réservé aux administrateurs, comme les deux suivants |
| `POST /api/accounts/address-types/{id}/archive`, `…/restore` | Retirer, remettre : les adresses qui ont ce type le gardent. Il en reste toujours un. Un type ne s'efface jamais |
| `GET /api/accounts/address-types/uses` | Les fiches qui ont chaque type, par identifiant : `table` (celle des fiches, comme `accounts.accounts`), `count`, et `with_parts` avec celles qui ont une valeur qu'il contient. Une fiche ne compte qu'une fois. Un type que rien n'utilise n'y est pas |
| `/api/accounts/legal-forms` | Les formes juridiques (SARL, SAS, GmbH…), avec les mêmes appels. Elles servent de mots à ignorer dans les règles de dédoublonnage |
| `GET /api/accounts/industries` | Les secteurs d'activité de l'entreprise. `parent_id` : celui qui le contient. `key` : sa clé, qui ne change plus. Aucun au départ |
| `POST /api/accounts/industries`, `PUT …/{id}` | Ajouter (avec `key` pour choisir sa clé), renommer (`labels`) ou déplacer (`parent_id`) un secteur, sur cinq niveaux au plus. Réservé aux administrateurs, comme les suivants |
| `PUT /api/accounts/industries/order` | Ranger ceux d'un même secteur : `parent_id`, `values` |
| `POST /api/accounts/industries/{id}/archive`, `…/restore` | Retirer, remettre : ses sous-secteurs partent et reviennent avec lui, sauf ceux retirés seuls avant. Les comptes qui les ont les gardent. Un secteur ne s'efface jamais |
| `GET /api/accounts/industries/uses` | Les fiches qui ont chaque secteur, comme pour les types d'adresse |

### Contacts

| Appel | Effet |
|---|---|
| `GET /api/contacts` | Liste, avec les comptes de chacun. Filtres : `search` (nom, e-mail ou numéro), `account_id`, `assigned_user_id`, `off_rule` (comme pour les comptes), `guard`, `archived`, `limit`, `offset` |
| `POST /api/contacts` | Créer : `{ "contact": { "last_name": … }, "emails": [{ "kind": "work", "value": … }], "phones": [{ "kind": "mobile", "value": … }], "account": { "account_id": …, "job_title": … } }`. Seul `contact` est obligatoire, avec `last_name`. Chacun peut avoir son `extended`, et une erreur dit lequel : `emails[0].extended.team`, `account.account_id`. Dans `contact`, `assigned_user_id` est le membre responsable. `account` est son premier compte |
| `GET`, `PUT /api/contacts/{id}`, `/archive`, `/restore`, `/history` | Comme pour les comptes |
| `POST /api/contacts/{id}/emails`, `…/phones` | Ajouter un e-mail, un téléphone : `kind` est la clé de son type, `value` l'adresse ou le numéro, `extended` les champs ajoutés |
| `PUT`, `DELETE /api/contacts/{id}/emails/{id}`, `…/phones/{id}` | Le modifier, le retirer |
| `/api/contacts/email-types`, `/api/contacts/phone-types` | Les types de l'entreprise, avec les mêmes appels que `/api/accounts/address-types`. Au départ : `work`, `personal`, `other` et `mobile`, `landline`, `other` |
| `POST /api/contacts/{id}/accounts` | Lier à un compte de plus : `account_id`, `job_title`, `extended` |
| `PUT`, `DELETE /api/contacts/{id}/accounts/{compte}` | Changer sa fonction (`job_title`) et les champs ajoutés au lien (`extended`), retirer le lien |

Les comptes d'un contact ne sont montrés qu'aux personnes qui ont aussi le droit de voir les comptes.

#### Anonymiser une personne

| Appel | Effet |
|---|---|
| `GET /api/contacts/{id}/anonymise` | Ce que ça viderait ailleurs, sans rien faire : `messages` (combien de messages reçus parlent d'elle) et `shared` (ceux qui parlent aussi d'un autre contact) |
| `POST /api/contacts/{id}/anonymise` | Anonymiser, pour toujours. Réservé aux administrateurs. Relancé, ne change rien |

On n'efface pas une personne : sa fiche reste, archivée, avec ses comptes, mais plus rien ne dit qui c'était. Tout se fait d'un coup ou pas du tout.

- **Ce qui est vidé** : le nom, les e-mails, les téléphones, les fonctions et les propriétés marquées « Donnée personnelle (RGPD) », dans la fiche et dans tout son historique. Un groupe est vidé en entier dès qu'un de ses champs est marqué. Une nouvelle propriété d'un contact est personnelle au départ (`personal` dans son schéma).
- **Les évènements** gardent leur date et leur fiche, sans les valeurs qui parlent d'elle.
- **Les messages reçus** sont trouvés par ce qu'ils ont créé ou modifié, et par ses e-mails et téléphones, même anciens. Jamais par son nom seul : d'autres portent le même. Dans ceux-là, partent les champs marqués RGPD, ceux que le contrat ne décrit pas, et toute valeur qui cite son e-mail, son téléphone, son nom ou son prénom. Ces messages ne sont plus traités ensuite.
- **L'historique ne se modifie pas**, sauf par les fonctions `kernel.empty_past` et `kernel.empty_event`, faites pour cela et qui ne savent que vider.
- **Les sauvegardes** contiennent encore la personne. La base système garde donc quelles fiches ont été anonymisées (`system.anonymised`, sans aucun nom), et l'anonymisation est refaite dès qu'une sauvegarde est remise.
- **Un programme** le fait avec l'action `anonymise` de la fiche, s'il agit pour un administrateur. Sa description donne la phrase de confirmation.
- **Un module qui garde quelque chose d'une personne** le vide dans `Module::forget`. Celui qui a la fiche refait l'anonymisation dans `Module::anonymise_again`.

#### Contacts sans activité

| Appel | Effet |
|---|---|
| `GET /api/contacts/retention` | La durée choisie (`years`) et les contacts bientôt anonymisés, avec la date de chacun. Avec `?years=2`, ceux qu'une autre durée ajouterait, sans rien faire |
| `PUT /api/contacts/retention` | Changer la durée : `years`, de 1 à 10. 3 au départ |
| `POST /api/contacts/{id}/keep` | Garder un contact : son compteur repart d'aujourd'hui |
| `POST /api/contacts/retention/keep` | La même chose pour tous ceux qui sont annoncés |

Réservé aux administrateurs. Un contact sans activité depuis la durée choisie est anonymisé comme ci-dessus. Les comptes ne sont jamais concernés.

- **Ce qui compte comme une activité** : sa fiche change, un élément est lié à elle, ou un message reçu a son e-mail ou son téléphone. Consulter la fiche ne compte pas, ni ce qu'une règle du CRM fait seule autour d'elle.
- **Annoncé 30 jours avant**, toujours : à la mise en service, après une durée raccourcie, et de nouveau après le retour à une sauvegarde.
- **Le CRM regarde chaque heure**, et dès son démarrage : ce qui devait se faire pendant un arrêt se fait alors. Juste avant d'anonymiser, il vérifie encore qu'il ne s'est rien passé.
- **Dans une copie**, rien n'est anonymisé : les contacts y sont déjà masqués.
- **Le même code** sert aux fiches des objets de l'entreprise : `crates/kernel/src/retention/leaving.rs`. Un module dit dans `Module::kept` quelles fiches partent, et fait partir chacune dans `Module::leave`.

#### Durée de conservation d'un objet

Chaque objet de l'entreprise peut avoir une durée, dans « Modules », groupe « Conservation ». Sans durée, tout est gardé, et un rappel s'affiche si l'objet a des champs « RGPD ».

| Appel | Effet |
|---|---|
| `GET /api/schemas/modules/{module}/objects/{objet}/retention?years=&from=` | Ce que ferait une durée, sans rien enregistrer : les fiches qu'elle ajoute (`added`), celles dont la date est vide (`undated`) |
| `GET /api/retention` | Chaque type de fiche, contacts compris : sa durée et combien de fiches partent bientôt |
| `GET /api/retention/{objet}` | Ces fiches, page par page (`limit`, `offset`) |
| `POST /api/retention/{objet}/{id}/keep`, `POST /api/retention/{objet}/keep` | En garder une, ou toutes celles qui sont annoncées : le compteur repart d'aujourd'hui |

- **Le réglage** est celui de l'objet : `retention_years` (de 1 à 10, ou aucune) et `retention_from` (la dernière activité, ou une date de la fiche comme `extended.ends_on`). Il se fait dans une copie et part avec son module. Le suivi est dans « Réglages », « Données personnelles », pour les administrateurs, en production.
- **À compter d'une date de la fiche** : tant qu'elle est vide, la fiche est gardée. Ce champ ne peut être ni supprimé, ni archivé, ni changé de type (`retention_date_missing`).
- **Ce qui compte comme une activité** : la même chose que pour un contact, et aussi une ligne de ses tables liées ou un formulaire public qui parle d'elle.
- **À la date** : les champs « RGPD » sont vidés partout (fiche, groupes, tables liées, historique, messages, évènements, imports, workflows, envois de formulaires), et la fiche est archivée. Les autres champs restent. Sans champ « RGPD », elle est seulement archivée. Une fiche anonymisée ne se restaure pas et ne se modifie plus.
- **Un e-mail ou un téléphone qu'une autre fiche a encore** ne sert pas à trouver les messages à vider : ils peuvent parler de l'autre.
- **Une fiche en échec** n'arrête pas les autres : elle est reprise une heure plus tard.
- **Un module archivé** : ses fiches suivent toujours leur durée. Les données de référence livrées par un module ne partent jamais.
- **Une durée raccourcie** dit combien de fiches elle ajoute : avant d'enregistrer, puis sur la page de mise en production avec les fiches de la production (`Module::sooner`).
- Le code : `crates/modules/schemas/src/retention.rs` pour le réglage, `crates/modules/records/src/anonymising.rs` pour ce qui arrive aux fiches.

### Propriétés personnalisées

Chaque entreprise ajoute ses propres champs aux tables du CRM, sans toucher au code : écran « Modules ». Elle y choisit un module puis un objet, voit ses tables et leurs liens, et change à droite ce qu'elle a choisi : un champ ajouté, une liste ou une de ses valeurs. Les listes créées par l'entreprise sont à gauche, avec leur module, même celles qu'aucun champ n'utilise. Les champs du CRM se consultent seulement. Dans la base de cette entreprise seulement, chaque propriété à une seule valeur devient une vraie colonne. Celle qui peut en avoir plusieurs, et chaque groupe de champs, a une vraie sous-table :

```
accounts.accounts          schemas.schemas (target = "accounts")
        ▲                          ▲
        │                          │
        ├── colonne x_effectif ◀── schemas.fields (column_name = "x_effectif")
        └── table x_sites ◀─────── schemas.fields (column_name = "x_sites")
```

- **Les tables liées aussi** : les adresses d'un compte, les e-mails et les téléphones d'un contact, et son lien avec chaque compte reçoivent des champs comme un objet, avec le même code et les mêmes droits que leur fiche. Leur schéma porte le nom complet de la table (`accounts.addresses`, `contacts.links`…). « Rempli sur » compte leurs lignes, mais une version des réglages compte les fiches à ouvrir.
- **Plusieurs valeurs** : une ligne par valeur, avec la fiche (`parent_id`), la place (`position`, à partir de 1) et la valeur (`value`), du même type que la colonne d'une seule valeur.
- **Une liste de valeurs** : la fiche garde la clé de la valeur, comme `salon`, jamais son nom. Une colonne de plus (`l_` puis la clé de la propriété, ou `value_list` dans la sous-table) dit la liste : la base refuse une clé qui n'y est pas, et deux fois la même valeur dans une fiche.
- **Un groupe** : une ligne par groupe, avec son `id`, la fiche, la place et une colonne par champ (`x_` puis sa clé). S'il ne se répète pas, la base n'accepte qu'une ligne par fiche (`one_row`).
- **Dans un groupe**, un autre groupe ou un champ à plusieurs valeurs a sa propre sous-table, comme `x_sites__contacts`, rattachée à la ligne du groupe.
- La base refuse une ligne sans fiche. Supprimer une fiche supprime ses lignes.
- **Ce rangement ne dépend que du réglage actuel**, jamais des anciens : `crates/modules/schemas/src/structure.rs` est seul à le connaître, pour une propriété modifiée à l'écran comme pour une version des réglages.

| Appel | Effet |
|---|---|
| `PUT /api/schemas/tables/{table}` | Obtenir le schéma d'une table, par exemple `accounts` ou `accounts.addresses`. Créé au premier appel |
| `GET /api/schemas/tables/{table}/counts` | Combien de fiches ont chaque propriété, par identifiant. Demande le droit de voir ces fiches |
| `GET /api/schemas/used` | Les identifiants des propriétés remplies dans au moins une fiche |
| `GET`, `POST /api/schemas` | Lister avec les propriétés (`archived`), créer une structure à imbriquer : `{ "name": "Site" }` |
| `POST /api/schemas/translation` | Proposer le nom de quelque chose de nouveau dans une autre langue : `name`, `from` et `to`. `name` est `null` si le CRM n'a pas de clé DeepL |
| `GET`, `PUT /api/schemas/{id}` | Schéma et ses propriétés, renommer |
| `POST /api/schemas/{id}/fields` | Ajouter une propriété : `key`, `labels`, `type`, `format` (pour un texte : `single_line`, par défaut, `multiline` ou `mermaid`), `multiple`, `required`, `list` ou `new_list`, `norm`, `minimum`, `maximum`, `nested_schema_id`, `position` |
| `PUT /api/schemas/{id}/fields/{id}` | Modifier `labels`, `format`, `multiple`, `required`, `norm`, `minimum`, `maximum`, `position`. Une norme ou une limite absente est retirée. Avec `type` (et `list`, `new_list` ou `target`) : changer de type. Sans lui, le type reste |
| `DELETE /api/schemas/{id}/fields/{id}` | Supprimer une propriété qu'aucune fiche n'utilise |
| `PUT /api/schemas/{id}/order` | Ranger les propriétés : la liste de leurs identifiants, dans l'ordre voulu |
| `POST …/archive`, `…/restore` | Archiver, restaurer un schéma ou une propriété |
| `GET /api/schemas/lists` | Toutes les listes de valeurs, celles du CRM comprises (`own` : créée par l'entreprise), avec leurs valeurs, retirées comprises, et celles effacées par une ancienne version du programme (`former`). Ouvert à chaque membre |
| `PUT /api/schemas/lists/{liste}` | Renommer ou traduire une liste créée par l'entreprise : `labels`. Demande le droit sur les propriétés, comme la supprimer |
| `DELETE /api/schemas/lists/{liste}` | La supprimer avec ses valeurs. Refusé (`list_used`) tant qu'une propriété l'utilise, même archivée ou dans un groupe |
| `/api/schemas/lists/{liste}/values` | Les valeurs d'une liste créée par l'entreprise, avec les mêmes appels que `/api/accounts/industries`. Les changer demande le droit sur les propriétés |
| `GET /api/schemas/norms` | Toutes les normes, celles du CRM comprises (`module` : celui qui l'apporte, vide pour celles de l'entreprise). Ouvert à chaque membre |
| `GET /api/schemas/norms/all-actions` | Ce qui peut être fait de chaque norme de l'entreprise, et pourquoi ce ne l'est pas pour l'instant |
| `POST /api/schemas/norms` | Créer une norme : `labels`, `pattern` (une regex pour toute la valeur), `example`, `messages` par langue, `key` facultative. Demande le droit sur les propriétés, comme les trois lignes suivantes |
| `PUT /api/schemas/norms/{norme}` | Modifier une norme de l'entreprise : `labels`, `pattern`, `example`, `messages` |
| `DELETE /api/schemas/norms/{norme}` | La supprimer. Refusé (`norm_used`) tant qu'une propriété l'utilise, même archivée ou dans un groupe |
| `GET /api/schemas/personal` | Quels champs sont des données personnelles (RGPD) : ceux du CRM (`supplied`, par table puis par clé, chacun avec son action `change`), et les identifiants des champs ajoutés qui le sont, par eux-mêmes ou par leur groupe (`added`). Ouvert à chaque membre |
| `PUT /api/schemas/personal/{table}/{champ}` | Marquer un champ du CRM, comme `accounts.accounts/industry`, ou retirer la marque : `{ "personal": true }`. Demande le droit sur les propriétés. Retirer une marque posée par le module est refusé (`personal_by_module`). Un champ ajouté se change avec le reste du champ (`personal`) |
| `GET /api/schemas/searchable` | Quels champs se cherchent dans la recherche globale, dit de la même façon : `supplied` et `added`. Un champ du CRM qui n'y est pas ne peut pas l'être, comme un oui ou non |
| `PUT /api/schemas/searchable/{table}/{champ}` | Rendre un champ du CRM trouvable, ou non : `{ "searchable": true }`. Demande le droit sur les propriétés. Un champ ajouté se change avec le reste du champ (`searchable`) |
| `POST /api/schemas/norms/try` | Essayer une valeur : `{ "norm": "schemas.siret", "value": "…" }`, ou `pattern` au lieu de `norm`. Répond `{ "accepted": true }` |
| `GET /api/schemas/tables/{table}/off_rule/{id}` | Combien de fiches non archivées ne respectent pas la norme ou les limites d'une propriété : `count`, et `partial` si le compte s'est arrêté avant la fin |
| `GET /api/schemas/duplicate_rules` | Toutes les règles de dédoublonnage. Ouvert à chaque membre |
| `GET`, `POST /api/schemas/tables/{table}/duplicate_rules` | Essayer une règle sans l'ajouter : `?fields=name,extended.size&loose=true` donne les doublons d'aujourd'hui. L'ajouter : `key`, `labels`, `fields`, `loose` (ignorer majuscules, accents et espaces). Refusé (`duplicates_exist`, avec les fiches) tant qu'il y a des doublons. `alike` dit, par champ, ceux qui se ressemblent seulement : `{"name": {"level": "normal", "ignored": "accounts.legal_forms"}}` |
| `PUT`, `DELETE /api/schemas/duplicate_rules/{id}` | La modifier (`labels`, `fields`, `loose`), la supprimer |
| `GET /api/schemas/copies/{objet}/{id}` | Ce qu'une nouvelle fiche peut reprendre d'une autre : `values`, `extended`, `parts` (le nombre de lignes de chaque table liée), `left_out` (les choix qui n'existent plus) |
| `GET /api/schemas/modules` | Les modules créés par l'entreprise : `key`, `labels`, `descriptions`, `needs`. Ouvert à chaque membre |
| `POST /api/schemas/modules` | En créer un, dans une copie. La clé vient du nom anglais et ne change plus. Demande « Créer des modules », comme la ligne suivante |
| `PUT /api/schemas/modules/{clé}` | Changer son nom, sa description et les modules dont il a besoin. Un cercle est refusé (`module_circle`) |
| `GET /api/schemas/objects` | Les objets créés par l'entreprise : `module`, `key`, `labels`, `plurals`. Ouvert à chaque membre |
| `POST /api/schemas/modules/{module}/objects` | En créer un dans un module de l'entreprise : `{ "key": "deal", "labels": { "fr": "Opportunité" }, "plurals": { "fr": "Opportunités" } }`. Mêmes conditions que pour un module. La clé ne change plus. Refus : `object_key_taken`, `object_key_reserved`, `object_exists` |
| `PUT /api/schemas/modules/{module}/objects/{clé}` | Changer ses noms. Ses champs s'ajoutent ensuite comme à un compte, avec la table `m_<module>.<clé>` |
| `GET` et `POST /api/schemas/modules/{module}/objects/{clé}/reference` | Les données de référence d'un objet : les fiches qui arrivent en production avec son module. Ajouter : `{ "name": "Formation", "extended": { "price": 450 } }`, dans une copie. Mêmes contrôles que pour une fiche. Jamais de responsable |
| `PUT` et `DELETE …/reference/{id}` | En changer une, ou la retirer du module. Sa fiche (`record_id`) suit aussitôt dans la copie ; une fois retirée, elle reste une fiche comme les autres |
| `GET /api/schemas/layouts` | Où les tables des diagrammes ont été déplacées, par objet. La même place pour toute l'entreprise. Ouvert à chaque membre |
| `PUT /api/schemas/layouts/{objet}` | Déplacer des tables : `{ "accounts.accounts": { "x": 40, "y": 0 } }`. Celles qui ne sont pas données ne bougent pas. Possible même quand les réglages sont verrouillés, et hors des versions : une copie démarre avec celle de sa source. Demande le droit sur les propriétés, comme tout remettre en place avec `DELETE` |

Types : `text`, `number`, `boolean`, `date`, `list` (une valeur d'une liste : `list` est la clé d'une liste existante, comme `accounts.industries` ; `new_list`, comme `{ "key": "sources", "labels": { "fr": "Origines" }, "tree": false }`, en crée une avec la propriété ; sans `key`, sa clé vient de son nom), `link` (une fiche d'un autre objet : `target` dit lequel, comme `accounts`) et `object` (un groupe de champs, décrit par un autre schéma, créé avec la propriété si `nested_schema_id` est absent). Avec `multiple`, la valeur est une liste.

Un compte donne ses valeurs dans `extended` :

```json
{ "name": "ACME", "status": "customer",
  "extended": { "effectif": 120, "sites": [{ "ville": "Lyon" }] } }
```

- Une valeur refusée est désignée par son chemin, par exemple `extended.sites[1].ville` dans `field`.
- **Les clés sont en anglais** : une entreprise dont la langue de référence n'est pas l'anglais donne aussi un nom anglais à chaque champ, liste ou valeur qu'elle crée dans « Modules ». La clé en vient, et l'écran la montre avant de créer. Ce nom sert de traduction si l'entreprise a ouvert l'anglais, sinon seulement à la clé. Le CRM ne vérifie pas que le mot est anglais, et l'API prend la clé qu'on lui donne.
- **Le pluriel d'un objet suit son nom**, langue par langue, tant que personne ne l'a corrigé : `pluralOf`, dans `web/src/modules/schemas/objects/plurals.ts`. L'anglais, le français et l'espagnol viennent de bibliothèques. L'allemand et l'italien n'ont que les règles les plus sûres : sans règle, rien n'est proposé.
- **Un champ s'ajoute et se renomme dans le schéma** : la ligne « + » d'une table, un double-clic ou F2. Le nom se tape dans la langue de référence. Si l'anglais ne peut pas être proposé, la suite se fait dans la grille, qui demande le nom dont vient la clé.
- **Une règle de dédoublonnage** refuse deux fiches identiques : mêmes valeurs dans un ou plusieurs champs d'une table, d'un objet ou d'une table liée. Un champ vide n'est jamais comparé, une fiche archivée non plus. C'est PostgreSQL qui refuse : ni l'API, ni un workflow, ni deux personnes au même moment ne passent à côté.
  - La fiche est refusée avec `duplicate`, qui nomme l'autre fiche à qui la voit. Par l'API des vues, c'est une erreur `wrong_values` dont une ligne a cette raison.
  - Une fiche archivée identique ne bloque rien. `POST` d'une fiche avec `?ask=true` répond `archived_twins` sans rien enregistrer, pour que l'écran propose de la restaurer ou de la copier (`?rows_of={id}` copie aussi ses lignes liées). Un programme et un workflow créent la fiche, et la réponse ou l'historique le dit (`archived_duplicates`).
  - **Retrouver une fiche** : ce qui en apporte de l'extérieur (formulaire public, message reçu, workflow) lit la fiche et ses lignes liées ensemble, puis applique les règles exactes de toutes ces tables. Un contact est ainsi retrouvé par un de ses e-mails. C'est écrit une seule fois, dans `crates/modules/transactions/src/same.rs`. Un e-mail vide ne retrouve personne. Si deux règles désignent deux fiches, rien n'est écrit.
  - Avec une règle sur l'e-mail, deux contacts ne peuvent plus partager une adresse comme `contact@entreprise.fr` : l'écran le dit.
  - Une règle qui part en production est vérifiée avec les fiches de la production. S'il y a des doublons, la page les montre et rien ne change.
  - Ajouter une table à comparer : rien à faire, toutes celles des modules le sont. Le code : `crates/modules/schemas/src/duplicates.rs`.
- **Une règle dont un champ est « Ressemblant »** ne refuse jamais : elle prévient. Trois niveaux : `strict` (une lettre), `normal` (aussi un petit mot), `flexible` (aussi l'ordre des mots et les pluriels). Majuscules, accents et ponctuation ne comptent jamais, ni les mots de la liste choisie (« Formes juridiques » est fournie). Un texte de deux lettres doit être identique.
  - Une personne est prévenue avant l'enregistrement : `409 similar_records`, avec cinq fiches au plus, les plus proches d'abord, et seulement celles qu'elle voit. L'écran renvoie la même demande avec l'en-tête `x-accept-similar: true` si elle confirme. Aucune page n'a rien à faire : c'est `WithSimilarWarning`.
  - Un programme et un workflow créent la fiche, et la réponse ou l'historique donne les ressemblances (`similar`). Un message entrant aussi : elles sont avec ses avertissements, dans le journal et dans l'essai d'une transaction. Dans un import, la personne tranche ligne par ligne ou pour toutes : voir « Importer un fichier Excel ou CSV ».
  - L'essai d'une règle regarde les 20 000 dernières fiches au plus. La règle, elle, vaut pour toutes.
  - C'est PostgreSQL qui cherche, avec un index : `crates/modules/schemas/migrations/0029_alike.sql` et `src/alike.rs`.
- **Le clic droit ouvre un menu dans le schéma**, comme Maj+F10 au clavier : sur le fond, ajouter une table, une table liée ou un référentiel (une liste de valeurs, `POST /schemas/lists`) ; sur une liste, ajouter des valeurs ; sur un objet, voir ses fiches, lui ajouter un champ, une table liée, une spécialisation ou une règle de dédoublonnage, ou le supprimer ; sur un champ, le supprimer. « ⋯ », en haut de la grille d'un objet ou d'une table, ouvre le même menu. Le menu dit pourquoi quand ce n'est pas possible. Supprimer demande toujours une confirmation, et un champ qui a des valeurs s'archive. Une liste qu'aucun champ n'a encore est montrée à côté des objets de son module.
- **Les noms dans les autres langues sont proposés** par DeepL pendant qu'on crée quelque chose, à commencer par celui en anglais, si l'administrateur général a donné une clé dans Administration › Traduction. Ils se corrigent, et un nom tapé à la main n'est jamais remplacé. Seuls ces noms partent chez DeepL, jamais le contenu des fiches. Sans clé, ou si DeepL ne répond pas, le nom se tape à la main : rien n'est bloqué. La clé est chiffrée avec `CRM_SECRET_KEY` et sert à toutes les entreprises. Pour les essais, `CRM_TRANSLATION_URL` remplace l'adresse de DeepL.
- **Les valeurs d'une liste s'ajoutent à la suite** : « Ajouter » enregistre et vide les champs pour la suivante, « Fermer » revient à la liste.
- La clé d'une propriété ne change plus après sa création.
- **Son type change tant qu'aucune fiche n'a de valeur**, et que ni un guard, ni un preset, ni un widget ne s'en sert. Sa liste, ou l'objet où mène un lien, suit la même règle. Sinon, c'est refusé (`type_in_use` s'il y a des valeurs) : archiver la propriété et en créer une autre. Un groupe reste un groupe, et rien n'en devient un. Si la production a déjà des valeurs, la mise en production dit combien seront perdues avant de les effacer.
- « Plusieurs » (`multiple`) change dans les deux sens, et les valeurs suivent. Revenir à une seule valeur est refusé tant que des fiches en ont plusieurs : la réponse dit combien (`several_values`).
- Une propriété « Liste de valeurs » donne et reçoit des clés : `"origine": "salon"`, ou `["salon", "site_web"]` avec `multiple`. La clé d'une valeur se choisit à sa création, puis ne change plus : la renommer ou la traduire ne touche aucune fiche. Plusieurs propriétés peuvent utiliser la même liste.
- Une liste a aussi une clé qui ne change jamais, et un nom qu'aucune autre liste ne porte, celles du CRM comprises. Supprimer la dernière propriété qui l'utilise ne supprime pas la liste.
- **Normes et limites** : une propriété « Texte » peut avoir une norme (`norm`), partagée entre plusieurs propriétés. Un nombre a un `minimum` et un `maximum`. Une date aussi : `2026-12-31`, ou `today` pour le jour de la saisie. Le serveur les vérifie avec le même code pour « Essayer », pour le compte et pour la saisie, valeur par valeur avec `multiple`. L'erreur donne le message de la norme et son exemple.
  - Celles du CRM (`schemas.email`, `schemas.website`, `schemas.siren`, `schemas.siret`, `schemas.iban`, `schemas.vat_number`) ne se modifient pas. Les espaces sont acceptés dans les quatre dernières, puis retirés. Le numéro de TVA est vérifié sur sa forme seulement.
  - Une norme de l'entreprise est une regex de 500 caractères au plus, sans retour arrière : ni « (?= », ni « \1 ». Elle ne peut donc pas bloquer le serveur. Une valeur soumise à une norme a 1 000 caractères au plus.
  - Une valeur déjà enregistrée qui ne respecte pas la règle reste, et sa fiche se modifie : seule une valeur changée est vérifiée. L'écran dit combien de fiches sont concernées et ouvre leur liste.
- **Donnée personnelle (RGPD)** (`personal.rs`) : n'importe quel champ peut porter cette marque. Elle dit seulement qu'un champ permet de reconnaître quelqu'un : ce qu'on en fait dépend de chaque usage.
  - Le code la pose sur les champs qu'il fournit, avec `.personal()` dans `structure()` : le prénom et le nom d'un contact, ses e-mails, ses téléphones. Le nom et l'e-mail d'un membre l'ont aussi. Personne ne la retire.
  - L'entreprise l'ajoute sur les autres, et peut la retirer. C'est un réglage : elle suit les versions et apparaît dans l'historique. Si le code marque plus tard le même champ, celle de l'entreprise reste derrière.
  - Un champ ajouté est à Non au départ, sauf sur un contact et dans un évènement, où il est à Oui. Un groupe marqué rend personnel tout ce qu'il contient.
  - Un module lit les marques avec `crm_schemas::Personal::read(tx)`, sans connaître les champs à l'avance.
- **Trouvable dans la recherche globale** (`searchable.rs`) : se choisit champ par champ, sur tous les objets et leurs tables liées. Aucun ne l'est au départ. C'est un réglage, qui suit les versions. Voir « Recherche globale ».
- Deux propriétés ne portent pas le même nom, ni celui d'un champ de la table, même avec d'autres majuscules ou accents.
- Archiver une propriété la masque sans perdre ses valeurs. Une propriété qu'aucune fiche n'utilise, même archivée, peut être supprimée : sa colonne ou sa sous-table disparaît.
- **Une valeur retirée d'une liste** (`archived_at`, `archived_by`) n'est jamais effacée, même inutilisée, et garde sa clé. Seule la suppression d'une liste entière emporte ses valeurs.
  - Elle n'est plus proposée, ni ce qu'elle contient. La mettre sur une fiche qui ne l'avait pas est refusé (`value_archived`).
  - Les fiches qui l'ont la gardent. Leur page dit « À changer » et permet d'en choisir une autre. Rien ne bloque : on peut changer autre chose et enregistrer, même si le champ est obligatoire.
  - Ajouter une valeur du même nom au même endroit, ou de la même clé, est refusé : `value_exists` donne dans `withdrawn` l'identifiant de celle à remettre.
  - Une nouvelle version des réglages ne la remet pas.
- Le nom de la colonne ou de la sous-table vient de la clé et ne change jamais. Une nouvelle propriété qui reprend la clé d'une propriété supprimée a un autre nom, comme `x_effectif_2` : l'historique ne les confond pas.
- Ajouter ou supprimer une propriété, ou changer « Plusieurs », demande un court instant sans autre travail sur la table. Si elle reste occupée 3 secondes, la demande est refusée (`table_busy`), sans rien changer.
- Si un schéma évolue, les valeurs déjà enregistrées restent acceptées tant qu'on ne les modifie pas. Une propriété devenue obligatoire est demandée à la prochaine modification de la fiche.

### Recherche globale

Ctrl+K ou Alt+K (⌘K sur Mac), ou « Rechercher » en haut du menu, ouvre la recherche depuis n'importe quel écran. Elle trouve les fiches (`crates/modules/search`) et les écrans (`web/src/core/search`).

| Appel | Effet |
|---|---|
| `GET /api/search?text=morel` | Les fiches qui ont tous les mots, dix à la fois : `skip`, `take` (10 au plus), et `object` pour un seul type. `types` compte celles de chaque type, `spots` dit où chaque mot a été trouvé. `is_set` est faux si aucun champ n'est choisi, `complete` tant que des fiches se préparent encore |
| `GET /api/search/preview/{objet}/{id}` | L'aperçu d'une fiche : son nom, ses premiers champs remplis, sa dernière modification |
| `GET /api/search/opened` | Les dix dernières fiches ouvertes par la personne connectée. Personne d'autre ne les voit |
| `POST /api/search/opened/{objet}/{id}` | Noter qu'on ouvre une fiche. Ce n'est ni une activité du contact, ni une ligne d'historique |

- **Ce qui se trouve** : une partie de mot suffit, dans n'importe quel ordre, sans accents ni majuscules. Un téléphone ou un numéro d'entreprise se trouve avec ou sans espaces. Les fiches archivées ne sortent pas.
- **Les droits** : chacun ne trouve et ne compte que les fiches et les champs qu'il voit. Une valeur masquée ne se trouve que tapée en entier, par qui peut la voir.
- **Ce qui est préparé** : les noms et les valeurs cherchées sont rangés dans deux tables (`names`, `entries`), découpés en morceaux de deux et trois lettres, avec un index de PostgreSQL. Aucun autre moteur de recherche.
  - Un changement y est dès qu'il est enregistré, dans la même transaction (`settle`). Une fiche anonymisée ou supprimée n'y laisse rien.
  - Quand un réglage change, `work` reprend les fiches par paquets. La recherche marche pendant ce temps et dit que des résultats peuvent manquer.
  - Ces tables se refont à partir des fiches : elles ne sont ni suivies, ni copiées.
- **Vitesse** : sur 200 000 fiches, une page arrive en moins d'une demi-seconde, même pour un mot qu'elles ont toutes.
- **Un nouveau module** n'a rien à écrire : ses champs viennent de `structure()`, ses fiches de `records()`, son aperçu de sa vue, et ses écrans de son menu.
- **Les écrans** viennent du menu de la personne et des onglets de « Réglages » (`web/src/core/settingsTabs.ts`) : un écran qu'elle ne peut pas ouvrir n'y est jamais.

### Guards

Un guard dit « seulement si… » : des conditions sur un type de fiche, sous un nom. C'est un réglage de l'entreprise, versionné et verrouillé comme les autres. Les modules le désignent par sa clé, et n'enregistrent jamais leurs propres conditions.

| Appel | Effet |
|---|---|
| `GET /api/guards`, `GET …/{id}` | Les guards, avec ce qui les utilise (`used_by`) et ce qui les empêche de servir (`problem`). Ouvert à chaque membre |
| `GET /api/guards/actions` | Ce qui peut être fait de chaque guard, et pourquoi ce ne l'est pas pour l'instant. `GET /api/presets/actions` : pareil pour les presets |
| `POST /api/guards` | Créer : `labels`, `object` (le type de fiche), `other` (le type de l'autre fiche, s'il compare), `definition`, et `key` pour choisir sa clé. Demande le droit `guards.write`, comme les deux suivants |
| `PUT /api/guards/{id}` | Modifier `labels` et `definition` |
| `DELETE /api/guards/{id}` | Le supprimer. Refusé (`setting_used`) tant que quelque chose l'utilise |
| `GET /api/guards/objects` | Ce sur quoi une condition peut porter : par type de fiche, ses informations avec leurs comparaisons, et ses relations, chacune avec les informations de ce qu'elle atteint |
| `GET /api/guards/count?object=&definition=` | Combien de fiches remplissent ces conditions, enregistrées ou non : `met`, `total` |
| `GET /api/guards/try?object=&definition=&record=` | Si une fiche les remplit, condition par condition. Pour des fiches reliées : combien il y en a (`found`) et combien les remplissent (`matching`) |
| `GET /api/guards/records?object=&search=` | Dix fiches au plus, pour en choisir une |
| `GET /api/accounts?guard=<clé>`, `/api/contacts?guard=<clé>` | La liste des fiches qui remplissent un guard |

```json
{ "matching": "all", "conditions": [
  { "type": "field", "field": "status", "is": "is", "value": "customer" },
  { "type": "group", "matching": "any", "conditions": [
    { "type": "field", "field": "industry", "is": "within", "value": "commerce" },
    { "type": "field", "field": "extended.headcount", "is": "above", "value": 50 } ] },
  { "type": "related", "relation": "contacts", "quantity": "some", "matching": "all",
    "conditions": [{ "type": "field", "field": "emails", "is": "filled" }] } ] }
```

- **Leur page** est commune à toute l'entreprise, comme celle des presets. À gauche, « Modules » reste sur le module où l'on était (`lastModule.ts`). De même pour « Tous les évènements », et le menu « Modules » rouvre ce module.
- **Une seule évaluation** : un guard devient toujours du SQL (`crates/modules/guards/src/query.rs`), pour une fiche enregistrée, une fiche en cours de saisie ou une longue liste. Rien d'autre n'évalue un guard, ni en Rust ni dans l'écran.
- **Textes** : sans tenir compte des majuscules, des accents ni des espaces en trop. Chaque condition peut demander que les majuscules comptent (`"case_sensitive": true`), que les accents comptent (`"accent_sensitive": true`), ou les deux.
- **Plusieurs valeurs** : une seule qui convient suffit. « N'est pas » demande qu'aucune ne soit égale.
- **Vide** : ne remplit aucune comparaison, sauf « est vide », et ne provoque jamais d'erreur.
- **L'une ou l'autre** : `one_of` compare avec plusieurs valeurs à la fois, pour un texte ou une liste. Une seule qui convient suffit.
- **Listes à plusieurs valeurs** : « contient », « ne contient pas », « contient au moins une de » et, pour un arbre, « est dans ». Quand une liste passe d'une à plusieurs valeurs, ou l'inverse, les guards qui la nomment continuent de fonctionner.
- **Tables liées** (adresses, e-mails, téléphones) : ce sont des relations, sous le nom de leur champ. Une relation qui passe par une table de lien donne aussi les colonnes de ce lien, sous la forme `link.<colonne>` : le rôle d'un contact dans un compte. Les champs que l'entreprise ajoute à ces tables et à ces liens servent aussi : `extended.<clé>` et `link.extended.<clé>`.
- **Fiches reliées** : ni celles que la personne n'a pas le droit de voir, ni les archivées ne comptent. Une condition ne suit qu'une relation.
- **Fiches de l'équipe ou les siennes** : quand un rôle limite les fiches vues, les autres n'existent pas pour un guard : ni dans les fiches reliées, ni dans les totaux, ni à l'essai, ni comme autre fiche à comparer. Un même guard peut donc répondre différemment selon la personne. `crm_guards::filter` ne donne que la condition du guard : la requête du module respecte elle-même `tx.owners_seen`.
- **Ce qu'un guard utilise** : une propriété s'archive, mais ne se supprime pas. Une valeur de liste se retire, et le guard la compte toujours.
- **Écrans** : dans « Modules » (`objets/guards`). Changer un guard utilisé demande d'abord une confirmation, avec le nombre de fiches qui le remplissaient et qui le rempliront.

### Refuser une action

Une règle refuse une action sur les fiches qui remplissent un guard : « on ne crée plus de commande pour un client bloqué ». Elle se règle dans « Modules », sur la page d'un objet, et part en production avec son module.

| Appel | Effet |
|---|---|
| `GET` et `POST /api/refusals/rules` | Les règles, et en ajouter une : `object`, `labels`, `action` (`create`, `edit`, `archive`, `restore` ou un bouton), `fields` (seulement pour `edit`, vide : tous), `guard`, `message`, `roles`. Demande `schemas.write` |
| `GET /api/refusals/rules/form?object=&action=&fields=&guard=` | Ce qu'il faut remplir, et dans `stuck` les champs que plus personne ne pourrait corriger. `GET …/{id}/form` pour une règle qui existe |
| `PUT` et `DELETE /api/refusals/rules/{id}` | La changer, la supprimer |

- **Une seule porte** : chaque module demande `crm_kernel::acts::check…` juste avant d'écrire. La règle vaut donc pour les écrans, l'API, les agents, les messages reçus et les workflows. Un nouveau module qui enregistre des fiches doit l'appeler aussi.
- **Ce que regarde le guard** : toutes les fiches, même celles que la personne ne voit pas. Le refus ne montre que le message de la règle. « Modifier » regarde la fiche avant le changement, « créer » ce qui est saisi.
- **Le refus** : 409 `refused_by_rules`, avec toutes les règles qui refusent. Rien n'est enregistré, et la saisie reste à l'écran. Un guard qui ne se lit plus refuse aussi, et la règle est signalée « à corriger » (`broken`).
- **Passer outre** : seuls les rôles de la règle le peuvent, pour une action à la fois et avec un motif. Sans rôle, personne, administrateurs compris. L'en-tête `x-override-reason` porte le motif, encodé comme une adresse ; l'API des programmes prend `override_reason`. L'historique de la fiche garde la règle, la personne et le motif. Un workflow ne passe jamais outre.
- **À l'écran** : rien à écrire dans un nouveau formulaire. `ErrorNote` dessine le refus, et `web/src/api/overrides.ts` redemande la même action avec le motif.
- **Ne sont pas concernés** : l'anonymisation, la durée de conservation, la reprise des fiches d'un membre qui part, les liaisons entre fiches, et les boutons des workflows, qui ont leur propre guard.

### Champs masqués

Un champ comme un IBAN peut ne montrer que ses derniers caractères : « •••• 0189 ». Cela se règle dans la grille du champ, groupe « Confidentialité » : `masked`, `visible_characters` (4 par défaut) et `seen_by`, les rôles qui peuvent voir la valeur entière. Un administrateur le peut toujours.

| Appel | Effet |
|---|---|
| `GET /api/schemas/masked/seen` | Les champs masqués dont la personne peut voir la valeur entière |
| `POST /api/schemas/masked/{object}/{id}/reveal` | La valeur entière : `{ "field": …, "row": … }`. `row` : la ligne d'une table liée. 404 pour qui n'y a pas droit |
| Action `reveal` de l'API des programmes | La même chose, dans `shown` |

- **Le masque est posé par le serveur** (`crm_kernel::masks`) : fiche, listes, widgets, historique, journal, exports, rapports et API ne reçoivent jamais la valeur entière. Les valeurs déjà saisies sont masquées aussitôt, l'historique passé aussi.
- **Voir est noté.** L'historique de la fiche dit qui a affiché quel champ, dans la même transaction. S'il ne peut pas le noter, la valeur n'est pas donnée.
- **Changer sans voir** : un masque renvoyé tel quel laisse la valeur en place. Un masque inventé est refusé (`mask_typed`). Une valeur aussi courte que ce qu'on montre ne donne que « •••• ».
- **Les règles regardent la valeur entière** : normes, doublons et guards (égal, différent, parmi, vide, rempli). Leur refus ne la montre pas. La recherche la trouve si on la tape en entier, et seulement pour qui peut la voir.
- **Ce qui sort du CRM** reçoit la valeur entière : une action de workflow qui appelle un service extérieur, ou un script qui nomme le champ. L'historique dit quel service. Ce qui reste dans le CRM (texte composé, preset, copie de fiche) n'a que le masque, ou rien.
- **Ne plus masquer** demande une confirmation (`unmasking`, puis `confirmed`).
- **Seulement** un champ texte à une valeur, ajouté à un objet, une table liée ou une spécialisation : ni les champs du CRM, ni ceux d'un groupe, d'un évènement ou des données de référence. La valeur n'est pas chiffrée dans la base.

### Champs « Fichier »

Un champ peut contenir des photos ou des documents. Dans sa grille : `accepts` (`images`, `documents` ou `any`), `multiple`, et `max_size` en Mo (10 par défaut, 100 au plus). Un champ contient 50 fichiers au plus. Sa valeur est l'identifiant du fichier, ou la liste des identifiants dans l'ordre choisi.

| Appel | Effet |
|---|---|
| `POST /api/schemas/files/fields/{champ}?name=…` | Envoie un fichier, tel quel dans le corps. Rend son identifiant, à mettre ensuite dans la fiche |
| `GET /api/schemas/files?ids=a,b` | Ce qu'on sait de chacun : nom, type, poids, qui l'a envoyé, et son état (`here`, `removed`, `erased`, `not_copied`) |
| `GET /api/schemas/files/{id}/content`, `…/small` | Ce qu'il contient, ou sa petite image |
| `GET /api/schemas/files/removed?row=…&field=…` | Ceux retirés d'une fiche, qu'on peut encore remettre |
| `DELETE /api/schemas/files/{id}` | Efface un envoi qu'aucune fiche n'a encore |
| `POST`, `GET /api/v1/files/{…}` | Pour les programmes : envoyer vers un champ, lire un fichier |

- **Un fichier ne s'ouvre que par le CRM**, avec les droits de sa fiche et de son champ. Tant qu'aucune fiche ne l'a, seule la personne qui l'a envoyé le voit.
- **Ce qu'il contient est vérifié**, pas seulement son nom. Programmes, scripts, pages web, SVG et documents avec macros sont toujours refusés.
- **Retirer un fichier** le garde 30 jours : il se remet depuis le formulaire. Ensuite il est effacé, et l'historique ne garde que son nom. Un envoi qu'aucune fiche ne prend est effacé après un jour.
- **Où ils sont** : dans le dossier `CRM_FILES` (`files` par défaut), un sous-dossier par entreprise, jamais dans la base. Les sauvegardes de la nuit les contiennent.
- **Dans une copie d'environnement**, les fichiers ne sont pas copiés : on lit « Fichier non copié ».
- **À l'écran** : la première image d'un champ « images seulement » sert d'image à la fiche. Une image ou un PDF s'ouvre sur place, le reste se télécharge (`web/src/modules/schemas/files/`).
- **Pas dans** un groupe de champs, ni dans un évènement.

### Champs calculés

Personne ne remplit un champ calculé : le CRM le fait, avec d'autres champs. Ce n'est pas un type à part : il reste un nombre, une date, un texte ou oui/non. Dans sa grille, « Se remplit » le rend calculé, et une fenêtre sert à composer le calcul avec des boutons. « Avec les fiches reliées » se règle dans la grille : voir plus bas.

`formula` est la liste des morceaux du calcul, dans l'ordre où on les lit (`crates/modules/schemas/src/formula.rs`). Sans ce champ dans une modification, le calcul reste ; `[]` rend le champ à la saisie, avec ses dernières valeurs.

| Appel | Effet |
|---|---|
| `GET /api/schemas/formulas/{table}` | Ce qu'un calcul peut lire là : champs, temps passé aux étapes, liens vers une fiche, guards |
| `POST /api/schemas/formulas/{table}/try` | L'essai sur de vraies fiches, sans rien enregistrer |
| `POST /api/schemas/formulas/{table}/results` | Les résultats pendant une saisie |

- **Le résultat est dans la colonne du champ** : il se lit, se filtre et s'exporte comme un autre, et sert dans un guard ou une règle de dédoublonnage. Il est le même pour tout le monde.
- **La base calcule** (`calculated.rs`), avec des nombres exacts. Une valeur qui manque donne un résultat vide, sauf « Vide vaut zéro ». Diviser par zéro donne vide.
- **Quand** : à l'enregistrement de la fiche. Ce qui dépend d'une autre fiche suit en arrière-plan, comme toutes les fiches quand le calcul change ou, avec « aujourd'hui », chaque nuit. Ce qui reste à faire attend dans `schemas.to_compute`.
- **Le temps passé aux étapes d'un workflow** se lit en jours, et « Trop longtemps à cette étape » par oui ou non, pour la fiche elle-même seulement. Le résultat suit quand la fiche change d'étape, puis chaque nuit : entre les deux, il peut avoir jusqu'à un jour de retard, alors qu'une liste ou un guard a toujours la durée du moment.
- **Personne ne l'écrit** (`calculated`) : ni l'API, ni un import, ni un preset, ni un workflow. Renvoyer la valeur lue est accepté.
- **Refusés** : un calcul qui dépend de lui-même (le refus montre le chemin), un guard qui dépend de la personne connectée, et supprimer un champ dont un calcul se sert.
- **Donnée personnelle** : un tel champ ne sert que dans les calculs de sa propre fiche. Un champ masqué peut servir, et l'écran prévient que le résultat peut le laisser deviner.
- **Limites** : une fiche ne lit pas les champs de ses spécialisations, mais l'inverse est possible. Pas dans un groupe de champs, ni dans un évènement.

#### Avec les fiches reliées

Un nombre ou une date peut venir des fiches dont un champ « Lien » mène à celle-ci (les commandes d'un compte) ou de ses propres lignes (les lignes d'une commande). Le calcul est alors un seul morceau, `related` : `from` (la table), `link` (le lien, ou `record` pour ses propres lignes), `guard` (« Seulement celles où »), `gathering` (`count`, `sum`, `average`, `smallest`, `largest`, `first`, `last`) et `of` (le champ lu).

- **Sans aucune fiche**, compter et additionner donnent zéro, le reste est vide. Une fiche archivée ne compte pas.
- **Toujours en arrière-plan** : créer, modifier, déplacer, archiver, restaurer, supprimer ou fusionner une fiche reliée fait refaire le calcul des deux côtés. En attendant, la fiche montre « Calcul en cours ».
- **À la chaîne** : la ligne change le total de la commande, qui change celui du compte. Cinq calculs au plus se suivent (`formula_chain`).
- **Le total est le même pour tout le monde**, même pour qui ne voit pas toutes ces fiches. « Les voir » ouvre leur liste, `?counted_by=<champ>:<fiche>`, limitée à celles que la personne voit.
- **Un résultat qui change** fait démarrer un workflow ou une automatisation comme une modification de la fiche (acteur `system:worked_out`). L'historique de la fiche ne le montre pas, et sa version ne change pas. Changer le réglage ne prévient personne.
- **Trier** : chaque champ calculé d'un objet, nombre, date ou texte non masqué, trie sa liste (`?sort=extended.<champ>`).

| Appel | Effet |
|---|---|
| `GET /api/schemas/formulas/records/{objet}/{fiche}` | Pour chaque champ calculé de la fiche : s'il attend un nouveau résultat, et combien de fiches il compte |

### Numéros automatiques

Dans la grille d'un champ texte, « Se remplit » peut donner un numéro automatique : le CRM l'écrit à la création de la fiche, et il ne change plus (`crates/modules/schemas/src/numbers.rs`). Partout pareil : un objet du CRM ou d'un module, une table liée, une spécialisation.

`numbered` marque le champ, et `numbering` le règle : `counter` (sa clé, fixe ensuite), `digits` (5), `start` (1) et `rule`. Ce qui manque prend la valeur habituelle : pour « Ticket », le compteur `ticket_number` et la règle `"T-" + autonum("ticket_number")`.

| Appel | Effet |
|---|---|
| `GET /api/schemas/counters` | Les compteurs de la société, avec leur prochain numéro ici |
| `POST /api/schemas/counters/{champ}/next` | Avance un compteur, même en production. Jamais en arrière |
| `POST /api/schemas/numbers/{table}/try` | Ce que donne une règle sur une vraie fiche, sans consommer de numéro |

- **La règle est un script JSLT** : elle reçoit les champs de la fiche par leur clé, et `year` et `month`. `autonum` n'existe que là. Deux appels au même compteur dans une règle donnent le même numéro. Un champ masqué n'y arrive jamais.
- **Un script ne tourne jamais dans une transaction** : ce qui crée une fiche sans numéro est annulé, le numéro est préparé à part, puis tout est refait (`crates/kernel/src/numbers.rs`). Une requête de l'API, un message, un évènement et une partie de fichier passent par là. Ce qui crée des fiches ailleurs doit être entouré de `numbers::again`, et n'enregistrer qu'une fois.
- **Un numéro déjà pris est sauté**, 100 fois au plus : ensuite, la fiche est refusée (`numbers_taken`). Un index unique l'assure, fiches archivées comprises. Une suite peut donc avoir des trous.
- **Une fiche peut arriver avec son numéro**, par l'API ou un fichier, à la création seulement. S'il est pris, le refus nomme la fiche qui le porte (`number_taken`).
- **Marquer un champ qui existe** donne un numéro aux fiches qui n'en ont pas, dans l'ordre de leur création et en arrière-plan. L'écran et la mise en production disent combien. Les valeurs déjà là restent ; deux fiches qui ont la même empêchent de marquer le champ.
- **Chaque environnement a ses compteurs** : une copie part de ceux de la production, et aucune version ne les ramène. Ce ne sont pas des réglages.
- **La recherche d'une liste** trouve une fiche par une partie de son numéro.

### Champs qui désignent des personnes

Un champ « Lien » peut mener à un membre de l'entreprise (`"target": "user"`) ou à une équipe (`"target": "team"`), avec une ou plusieurs réponses. Il a deux réglages : `among_team`, la seule équipe dont les personnes sont proposées, et `opens_record` : « Ces personnes voient la fiche ».

- **Voir** : avec `opens_record`, une personne désignée, ou dont l'équipe l'est, voit la fiche même si son rôle la limite. Modifier dépend toujours de son rôle. Retirée du champ, elle ne la voit plus. Ses collègues ne la voient pas pour autant.
- **Une seule condition pour tout le monde** : `crm_kernel::seen(table, responsable, alias, paramètre)`. Un module qui lit des fiches l'utilise à la place d'une comparaison avec `tx.owners_seen`. Elle appelle `<table>_open()`, que les schémas écrivent à nouveau quand un tel champ change.
- **Passer à « Oui »** quand des fiches désignent déjà quelqu'un demande une confirmation, avec leur nombre (`opens_records`, puis `confirmed`).
- **Choisir** : seules les personnes actives sont proposées, soi-même en premier. Une personne qui quitte l'équipe du champ reste sur les fiches où elle est.
- **Dans une liste** : `?extended.<champ>=me`, ou l'identifiant d'une personne ou d'une équipe. Dans un guard : « est moi », « est mon équipe ».
- **L'API et les imports** reconnaissent aussi une personne par son e-mail.
- **Départ** : on choisit qui la remplace dans chaque champ, ou personne. Rendre l'accès ne rend pas les fiches. Supprimer une équipe désignée demande laquelle la remplace.
- **Dans une copie**, ces champs sont vides, comme le responsable. Une donnée livrée avec un module n'en a pas.

### Un seul par fiche

Un champ oui ou non d'une table liée (les adresses, les e-mails, les liens d'un contact…) ou d'une
spécialisation de ses lignes peut n'être coché que sur une ligne de chaque fiche : l'adresse de
facturation d'un compte, par exemple. Cela se règle dans la grille du champ, groupe « Règles », ou par
l'API : `only_one`, et `always_one` pour « Toujours un ».

- **Cocher une ligne décoche l'autre**, dans le même enregistrement. L'historique montre les deux. La base de données refuse une seconde ligne cochée, même si deux personnes cochent au même moment.
- **« Toujours un »** : la première ligne est cochée d'office. On ne décoche pas, on coche une autre ligne (`always_one`). Retirer la ligne cochée demande laquelle la remplace : `DELETE …?replacement.<champ>=<id de la ligne>`, ou `replacement.<spécialisation>.<champ>`. Sans réponse, c'est refusé (`replacement_needed`). S'il n'en reste aucune, rien n'est demandé.
- **Un message reçu** qui retire la ligne cochée la donne à la plus ancienne des autres.
- **Sur un champ qui existe**, l'écran dit combien de fiches ont plusieurs lignes cochées (`several_ticked`) et attend une confirmation (`confirmed`) : la plus récente reste cochée. « Toujours un » coche la plus ancienne là où aucune ne l'est. La mise en production le redit, avec le nombre de la production (`adjusted`).
- **Widgets** : « Facturation – Ville » donne la ville de cette seule adresse (`addresses.extended.billing.city`). **Guards** et workflows : « a une adresse dont Facturation est oui et … ».

### Fusionner deux fiches

Deux fiches du même objet n'en font plus qu'une : « Fusionner avec… », dans le menu « ⋯ » d'une fiche, ou « Fusionner » dans la liste de doublons d'une règle. Il faut le droit `<objet>.merge`, et ceux de modifier et d'archiver. Le rôle « Membre » ne l'a pas.

| Appel | Effet |
|---|---|
| `GET /api/views/{object}/records/{id}/merge?given=` | Ce qui diffère, ce qui rejoint la fiche gardée, les questions sans réponse et ce qui empêche la fusion |
| `POST /api/views/{object}/records/{id}/merge` | Fusionner : `given` et `version`, celle de l'aperçu |
| `GET /api/views/{object}/records/{id}/merged` | La fiche gardée, quand, et par qui. `null` si la fiche n'a pas été fusionnée |
| Action `merge` de l'API des programmes | La même chose |

`given` contient `with` (l'autre fiche), `kept` (celle qui reste), `fields.<champ>` (`kept`, `other`, ou les valeurs à garder) et `answers.<question>`.

- **Personne n'envoie de valeur**, seulement de quelle fiche elle vient. Une valeur masquée passe donc d'une fiche à l'autre sans être montrée.
- **Tout ou rien.** L'aperçu fait la fusion puis l'annule : ce qu'il montre est ce qui arrivera. Si une des fiches a changé depuis, c'est refusé et l'écran montre de nouveau les différences.
- **L'autre fiche est archivée**, en lecture seule, et mène à la fiche gardée (`kernel.merged`). Elle ne se restaure pas et ne ressemble plus à rien.
- **Qui cherche l'ancienne fiche trouve la nouvelle** : recherche par numéro, API, message reçu, import.
- **Une règle peut refuser** une fusion : action `merge` de « Refuser une action ». Son guard regarde les deux fiches, dans les deux sens.
- **Dans un module** : `holdings()` dit, pour chaque colonne qui contient l'identifiant d'une fiche, si elle suit la fiche gardée ou reste, et `merge()` déplace ses lignes. Une colonne oubliée empêche le CRM de démarrer.

### Changements à valider

Un champ comme un IBAN peut ne changer qu'une fois accepté par une autre personne. Cela se règle dans la grille du champ, groupe « Changements » : `needs_approval` et `approvers`, les rôles qui peuvent valider. Un administrateur le peut toujours, sauf pour son propre changement.

| Appel | Effet |
|---|---|
| `GET /api/schemas/approvals` | Ce que la personne peut valider, sur les fiches qu'elle voit : page « À valider » et son compteur dans le menu |
| `GET /api/schemas/approvals/records/{object}/{id}` | Ce qui attend sur une fiche, et les refus reçus par la personne avec leur motif |
| `POST /api/schemas/approvals/{id}/accept`, `/refuse`, `/withdraw` | Accepter, refuser avec un motif (`reason`), retirer sa demande |
| `POST /api/schemas/approvals/{id}/reveal` | La valeur entière proposée pour un champ masqué |
| Actions `accept_change`, `refuse_change`, `withdraw_change` de l'API des programmes | La même chose |

- **En attendant, la fiche garde l'ancienne valeur** pour tout le monde : listes, guards, exports, API, évènements. Le reste de la fiche est enregistré tout de suite. Une fiche créée l'est sans la valeur.
- **Tout ce qui écrit une fiche passe par `Table::given`, puis `Table::save`** (`crates/modules/schemas/src/approvals.rs`) : écran, API, import, workflow et copie. Un nouveau module qui écrit des champs ajoutés fait pareil, et appelle `rows_removed` quand il supprime une ligne.
- **Un refus est immédiat.** Norme, liste et doublon sont vérifiés à la demande, puis de nouveau à la validation. L'évènement « modifiée » part à la validation.
- **Une seule demande par champ.** Changer de nouveau sa valeur remplace sa demande. Si quelqu'un d'autre la change, il en devient l'auteur et ne peut plus la valider. Une clé d'API compte pour la personne qui l'a créée.
- **Plusieurs champs d'une même demande** vont ensemble : il faut pouvoir valider chacun.
- **Seul dans l'entreprise**, l'auteur valide après confirmation, et l'historique le dit. L'exception cesse dès qu'une deuxième personne est active.
- **Ne plus faire valider** un champ demande quoi faire de ce qui attend (`changes_wait`, puis `waiting_changes` : `accept` ou `cancel`). Archiver la fiche ou le champ, supprimer la ligne ou anonymiser la personne annule les demandes.
- **Un import** compte une telle ligne comme mise à jour. L'annuler annule aussi ses demandes encore en attente.
- **Les valeurs proposées** sont dans `schemas.proposed_values`, hors historique et hors copies, et disparaissent une fois la réponse donnée.
- **Ne sont pas concernés** : les champs du CRM, les groupes de champs, les évènements, et les fiches livrées avec un module.

### Presets

Un preset donne des valeurs de départ à ce qu'on crée : un compte, un contact, une adresse, un e-mail, un téléphone ou le lien entre un contact et un compte. C'est un réglage de l'entreprise, versionné et verrouillé comme les autres. Un profil dit lesquels ses membres peuvent choisir, et lequel s'applique d'office, un au plus par objet.

| Appel | Effet |
|---|---|
| `GET /api/presets` | Les presets, avec les profils qui les ont (`profiles`) et les imports qui s'en servent (`used_by`, seulement ceux que la personne peut connaître). Ouvert à chaque membre |
| `POST /api/presets` | Créer : `target` (le nom de la table dans les schémas, comme `accounts.addresses`), `labels`, `fields` et `extended`. Ces deux-là peuvent être vides : on crée le preset, puis on ajoute ses champs. Demande le droit `presets.write`, comme les deux suivants |
| `PUT /api/presets/{id}` | Modifier `labels`, `fields` et `extended`. L'objet ne change jamais |
| `DELETE /api/presets/{id}` | Le supprimer. Les profils qui l'avaient ne l'ont plus, et un import qui s'en servait attend un autre choix |
| `GET /api/presets/objects` | Ce qu'un preset peut remplir, par objet : les colonnes (`fields`) et ce qui peut y être copié (`sources`). Les champs de l'entreprise s'y ajoutent, lus dans les schémas |
| `PUT /api/presets/profiles/{id}` | Les presets d'un profil : `[{ "preset_id": …, "is_default": true }]`. Remplace les précédents. Réservé aux administrateurs |
| `GET /api/presets/available` | Ceux que la personne peut choisir, d'après son profil. `?target=accounts.addresses&parent={id}` : ceux de cet objet, avec ce qu'ils copient de la fiche à laquelle la nouvelle ligne appartiendra. Aucun pour un jeton d'API |

- **Un preset remplit un formulaire, il n'impose rien.** Les modules ne connaissent pas les presets : ils vérifient ce qu'ils reçoivent comme d'habitude, et l'API n'en applique aucun. Seul un import en applique un, quand son réglage le dit (voir « Imports »).
- **Chaque champ dit comment il se remplit** : `{ "country": { "mode": "constant", "value": "FR" } }`. Deux modes : `constant`, et `copy`, qui reprend une source : `{ "mode": "copy", "source": "company.country" }`. La source est lue à l'ouverture du formulaire : si le pays de référence change, le preset suit. Une source convient à un champ de même type (et de même liste). `available` donne toujours des valeurs déjà calculées : les formulaires ne connaissent pas les modes.
- **Les sources** (`crates/modules/presets/src/source.rs`) : l'entreprise (`company.country`, `company.name`), la personne connectée (`user.name`, `user.email`, `user.team` : l'équipe de son profil ; `user.id` et `user.team_id` pour les champs qui désignent une personne ou une équipe), la fiche parente (`parent.fields.name`, `parent.extended.brand`) et celle au-dessus (`parent.parent.fields.name`, le groupe du compte). La fiche parente est l'`object` de la `Table`, celle au-dessus une `Relation` du module vers une seule fiche (`Way::Column`) : un nouvel objet n'a rien à ajouter, sauf donner `parent` à `WithPresets` dans son formulaire. Une fiche que la personne ne voit pas ne donne rien, ni une fiche parente créée en même temps.
- **Ce qui se remplit** vient de ce que chaque module déclare de ses tables (`crates/modules/presets/src/fillable.rs`). Ni une autre fiche, ni un champ de type objet. Une personne ou une équipe seulement par copie (« Moi ») : aucune n'existe dans tous les environnements.
- **Changer de preset garde ce qui est saisi** : seuls les champs restés à leur valeur de départ changent (`web/src/modules/presets/start.ts`). Un preset ne s'applique jamais à ce qui existe déjà.
- **Ce qu'un preset utilise** : un champ ajouté s'archive, mais ne se supprime pas. Une valeur retirée de sa liste n'est plus proposée par le preset, et y revient si on la remet.
- **Écrans** : dans « Modules » (`objets/presets`) pour les construire, dans « Réglages › Profils » pour les donner.

### Exporter vers un tableur

Le bouton « Exporter », à droite du titre d'une liste ou d'un widget « Liste » ou « Tableau », donne un fichier Excel : les mêmes lignes, colonnes, filtres et ordre que l'écran, mais toutes les pages. Un widget d'une fiche ne donne que les lignes de cette fiche. Tout est dans `crates/modules/views/src/exports.rs`, et l'écriture du fichier dans `sheets.rs`.

- **Un droit à part**, « Exporter vers un tableur » (`views.export`), pour tout le CRM. Seuls les administrateurs l'ont au départ. Il ne montre rien de plus que ce que la personne voit déjà.
- **Données personnelles** : les colonnes marquées « RGPD » sont citées avant l'export, et absentes du fichier tant qu'on ne les a pas cochées. « Responsable » en fait partie, parce qu'elle donne le nom d'un membre. Une colonne dit de quels champs elle est faite avec `Column::about()` : sans cela, sa marque n'est pas vue.
- **50 000 lignes au plus** : au-delà, le refus dit combien il y en a. Rien n'est coupé sans le dire.
- **Un fichier à la fois** par personne.
- **Une trace** pour chaque export (`views.exports`, évènement `export.done`) : qui, quand, quelle liste, combien de lignes, quelles colonnes RGPD. Le fichier et la recherche ne sont pas gardés.

| Route (sous `/api`) | Ce qu'elle fait |
| --- | --- |
| `GET /views/{objet}/export` | L'action `export` (grisée si la liste est vide), les colonnes RGPD, et s'il y a trop de lignes. Mêmes paramètres que la liste |
| `POST /views/{objet}/export` | Le fichier. `keep` : les colonnes RGPD à garder |
| `GET`, `POST /views/screens/{écran}/widgets/{clé}/export?record=` | Les mêmes, pour un widget |

### Importer un fichier Excel ou CSV

`crates/modules/imports`. Un **import** dit une fois où va chaque colonne, puis se relance avec chaque nouveau fichier. Il remplit les comptes, les contacts et les objets créés dans « Modules ».

- **Un droit à part**, « Importer un fichier Excel ou CSV » (`imports.run`), seul aux administrateurs au départ. Il n'ajoute rien aux autres : sans le droit de modifier l'objet, la personne ne voit pas ses imports. Un profil d'accès peut le donner à une connexion API.
- **Ni réglage, ni version, ni copie** : un import se règle directement en production, et chaque environnement a les siens.
- **Pas un second moteur** : une ligne est écrite par `crm_transactions::put`, comme un message reçu. Normes, listes, liens, évènements et historique sont donc ceux des écrans. Une transaction de base par ligne : elle entre en entier, ou pas du tout.
- **Un champ qui désigne des personnes** (`plan.rs`) se remplit par l'adresse e-mail d'un membre actif, ou par le nom d'une équipe. L'équipe du champ (`among_team`) est respectée, et une personne déjà sur la fiche y reste. Introuvable : la ligne est refusée (`unknown_member`, `unknown_team`, `not_in_team`). Un tel champ à plusieurs réponses n'est pas proposé, comme tout champ à plusieurs valeurs.
- **Les doublons** sont ceux des règles de l'objet. L'import choisit seulement entre mettre à jour la fiche trouvée et ne pas y toucher.
- **Une règle « Ressemblant » prévient, et ne refuse jamais** (`alike.rs`). Une règle sûre qui trouve une fiche passe d'abord : rien n'est alors demandé pour cette ligne.
  - À l'essai, les lignes qui ressemblent à une fiche sont à part (`alike`), avec cinq fiches au plus, seulement celles que la personne voit. Elle dit pour chacune, ou pour toutes : la créer quand même, mettre à jour une de ces fiches, ou ne pas l'importer. La ligne est essayée de nouveau aussitôt : le compte et l'aperçu restent justes, et le choix peut changer jusqu'à l'import.
  - Deux lignes du même fichier qui se ressemblent : la seconde est montrée avec le numéro de la première. `imports.looks` garde ce que les règles comparent, le temps du travail, avec le même index que les fiches.
  - Une ligne que personne n'a tranchée reste de côté à l'import, et se tranche après. L'écran le dit avant « Importer ».
  - Une fiche archivée est signalée, mais ne se choisit pas. Si la fiche choisie a changé (`changed_since_choice`) ou a été archivée depuis, la ligne est refusée. Si une nouvelle ressemblance est apparue depuis « Créer quand même », la ligne est de nouveau à trancher.
  - Un programme n'est pas interrogé (`runs.asks`) : la ligne est créée, `similar` compte ces lignes et `GET …/similar` donne leurs fiches.
  - Seuls des numéros de fiches sont gardés (`rows.alike`) : noms et valeurs sont lus au moment de les montrer, selon les droits de qui regarde.
- **Un compte ou un contact vient avec ce qu'il contient** (`slots.rs`, `beside.rs`) : une même ligne remplit l'adresse d'un compte, ou les e-mails, les téléphones et le compte d'un contact, avec sa fonction. Tout passe par les fonctions des écrans (`crm_transactions::Base`).
  - L'adresse : celle du même type est mise à jour. S'il y en a plusieurs, la première ligne de l'adresse les départage, sinon la ligne est refusée. Une adresse d'un autre type s'ajoute. Elle est entière ou absente, et prend le pays du compte si rien n'en donne un. La première d'un compte est la principale.
  - Un e-mail ou un téléphone s'ajoute, et les anciens restent. Le même, quel que soit son type, n'est pas ajouté deux fois. Une colonne par type.
  - Le compte d'un contact est retrouvé, jamais créé : aucun ou plusieurs, et la ligne est refusée.
  - `rows.parts` garde ce que la ligne a ajouté ou changé : annuler retire l'un et remet l'autre, et rien de plus.
- **Ce que le fichier ne dit pas** (`settings.fixed`) : le responsable, une valeur de liste ou un pays, choisis une fois pour toutes les fiches créées. Une colonne l'emporte, et une fiche qui existe déjà garde ses valeurs. Sans colonne ni choix, une fiche créée n'a pas de responsable. Ces valeurs comptent pour les règles de doublons : deux imports peuvent ainsi remplir des clients et des fournisseurs qui ont le même SIREN.
- **Un preset complète les fiches créées** (`settings.preset`, `presets.rs`) : il remplit les champs sans colonne ni valeur dans `fixed`. Une cellule vide d'une colonne réglée reste vide, et une fiche mise à jour n'en reçoit rien. Il vaut aussi pour une ligne corrigée ou tranchée plus tard, compte pour les règles de doublons et peut remplir un champ obligatoire.
  - Ses valeurs sont relues à chaque import. Ce qu'il copie est lu pour la personne qui importe : rien pour un jeton d'API qui ne représente personne.
  - On choisit parmi ceux de son profil (`preset_not_offered` sinon), et seulement ceux de l'objet importé, pas ceux de ses adresses ou e-mails. Celui qu'une autre personne a choisi reste, et vaut pour qui relance l'import.
  - Rien n'est ignoré en silence : supprimé (`preset_gone`), ou avec une valeur retirée de sa liste que rien d'autre ne remplit (`preset_value_gone`), il bloque l'essai et l'import jusqu'à un autre choix. Annuler un import reste possible.
  - `imports.preset` n'a pas de clé étrangère : une mise en production réécrit les presets.
- **Une personne anonymisée n'est jamais reconnue** : le CRM n'a rien gardé d'elle. L'écran le rappelle avant d'importer des contacts. L'anonymiser efface aussi ce que les imports gardaient d'elle.
- **Le fichier** (`file.rs`) est lu hors de toute transaction : 50 Mio, 100 000 lignes, et une taille décompressée bornée. Une formule n'est jamais calculée, sa dernière valeur est lue.
- **Le travail** (`work.rs`) se fait par petites parts, dans une file à lui (`Module::go_on`) : ni les autres entreprises ni les messages reçus ne l'attendent. Chaque ligne faite est marquée dans sa propre transaction : après un arrêt, il reprend sans rien doubler.
- **Annuler** (`Module::bringing`, l'origine écrite sur chaque évènement) archive ce que le dernier passage a créé et remet les anciennes valeurs, sauf si quelqu'un a modifié la fiche depuis.
- **Conservation** : le contenu d'une ligne acceptée est effacé aussitôt, celui d'un essai après 7 jours, celui d'une ligne refusée comme celui des messages reçus (`crm_webhooks::usual_days` : 90 jours, moins si l'entreprise l'a décidé), dans `keep_until`. Le numéro et la raison restent.
- **Une ligne refusée attend quelqu'un** (`refusals.rs` pour les lire, `settling.rs` pour les régler). Ce n'est pas une règle « Refuser une action » (`crates/modules/refusals`) : une telle règle est une raison de refus parmi d'autres, `refused_by_rules`, et un import ne passe jamais outre. Trois façons de la régler, et elle entre alors dans le même passage, qui s'annule avec elle :
  - la corriger seule : la réponse est immédiate et l'import ne retient rien ;
  - dire une fois à quoi correspond un mot : l'import le retient, et les lignes qui l'ont sont reprises ;
  - tout réessayer, après un réglage changé ailleurs, comme une valeur ajoutée à une liste.
- **Réessayer** relit les lignes avec le réglage actuel de l'import, au nom de la personne qui le demande. Le travail passe par la même file (`runs.retrying`), et l'état du passage ne change pas : un programme qui l'a suivi jusqu'au bout n'est pas dérangé. Un passage plus récent ne retire rien aux anciens refus, mais une fiche changée depuis leur fichier demande une confirmation (`confirm_changed`, ou `changed_since_file` sur chaque ligne).
- **Abandonner** une ligne est définitif. Elle reste visible. Annuler un passage abandonne aussi ses refus et les lignes à trancher.
- **Ce que la personne n'a pas le droit de voir** est masqué dans les refus, leur recherche et leur fichier : une colonne qui mène à un objet qu'elle ne lit pas, et toutes les colonnes si l'objet n'existe plus.
- **Un champ masqué** se remplit comme un autre, et seul le CRM compare la valeur entière. L'annulation la remet sans la montrer. Dans les refus, les exemples du réglage et l'aperçu, à l'écran, par l'API et en fichier, tout le monde n'a que « •••• 0189 », administrateurs compris : rien n'y noterait qui l'a vue. Corriger la ligne sans y toucher garde la valeur du fichier. Le fichier des refus a le masque aussi : renvoyé tel quel, la ligne est refusée (`mask_typed`) au lieu de perdre la valeur sans le dire. Si la colonne va ensuite vers un champ qui n'est pas masqué, seule la personne qui a envoyé le fichier peut régler les anciens refus (`masked_column_moved`).
- **L'aperçu d'un essai** (`preview.rs`) montre chaque fiche telle qu'elle sera : tous ses champs, avant et après, et ceux que le fichier ne remplit pas. C'est ce que l'essai a lu dans la base avant de reprendre la ligne (`rows.after`, `rows.before`), pas un second calcul. Les valeurs de départ et celles du preset de l'import y sont.
  - Il s'ouvre dès les premières lignes essayées, sans attendre la fin du fichier, et ne consulte que l'essai : une fois importé, il répond `already_imported`.
  - La fiche du moment compte : `changed_since` dit combien ont changé depuis l'essai (`rows.last_event`).
  - Un champ à valider par une autre personne montre la valeur actuelle et la valeur proposée, avec cette mention (`needs_approval`) : la fiche garde la première en attendant, ou rien si elle est nouvelle.
  - Un champ masqué dit s'il change, d'après les valeurs entières, qui ne sont pas gardées. Un lien vers une fiche que la personne ne voit pas est caché, comme tout le contenu d'une fiche qu'elle ne voit pas.
- **Revenir au réglage** garde le fichier, pour la personne qui l'a envoyé : ses lignes sont déjà dans la base. L'essai recommence alors sur place (`again`), avec le réglage actuel, et s'efface à la même date. Seule la feuille lue est gardée : pour en changer, il faut déposer le fichier de nouveau.

| Adresse | Rôle |
|---|---|
| `POST /api/v1/imports/{clé}?trial=true&file=nom` | Envoie le fichier, tel quel dans le corps. Rend son numéro de suivi. `trial=true` : rien n'est enregistré. Les écrans envoient leurs fichiers ici aussi |
| `GET /api/v1/imports/{clé}/runs/{numéro}` | Où il en est, puis le compte |
| `GET …/rows` | D'un essai : ce que chaque ligne ferait de sa fiche, par pages, champ par champ, avant et après |
| `GET …/refusals`, `GET …/refusals/file` | Les lignes refusées, par pages ou en fichier, avec leur raison et les fiches en cause |
| `GET …/similar` | Les lignes qui ressemblent à une fiche ou à une ligne d'avant, par pages, avec ces fiches |
| `GET`, `POST /api/imports/runs/{passage}/alike` | Pour l'écran : les lignes qui ressemblent à une fiche (`waiting`, `search`), ou le même choix pour toutes celles à trancher. `GET`, `PUT …/alike/rows/{ligne}` : une ligne avec ces fiches, et son choix (`create`, `update` avec `record`, `skip`) |
| `GET /api/imports/runs/{passage}/refusals?group=&search=&abandoned=` | Pour l'écran : les mêmes, par raison, par mot cherché, ou celles abandonnées. `…/refusals/groups` : les raisons, avec leur compte |
| `GET /api/imports/runs/{passage}/preview?state=&field=&search=` | Pour l'écran : les fiches d'un essai, par résultat, par champ qui change ou par mot. `…/preview/changes` : les champs qui changent, avec leur compte. `…/preview/rows/{ligne}` : toute la fiche |
| `GET /api/imports/runs/{passage}/file`, `POST …/again` | Le fichier d'un essai pour le réglage, sans le renvoyer, puis l'essayer de nouveau. Seulement pour qui l'a envoyé |
| `GET`, `PUT …/refusals/rows/{ligne}` | Toute la ligne, telle que dans le fichier. La corriger et l'importer : `cells` par titre, `confirmed` si la fiche a changé depuis |
| `POST …/refusals/rows/{ligne}/abandon`, `POST …/refusals/words`, `POST …/refusals/retry` | L'abandonner, dire à quoi un mot correspond, tout réessayer |

### Widgets et rangement des écrans

Un widget montre des données, et n'en modifie jamais. C'est un composant (Chiffre, Informations, Liste, Tableau, Barres, Chronologie, Étapes), un type de fiche et ce qui va dans chaque emplacement. Il ne sait pas où il est posé. Le rangement d'un écran dit quels widgets y sont, dans quelles sections, et par quelles relations passer depuis la fiche affichée. Ce sont deux réglages de l'entreprise, versionnés et verrouillés comme les autres.

| Appel | Effet |
|---|---|
| `GET /api/widgets`, `GET …/{id}` | Les widgets, avec ce qui les utilise (`used_by`). Ouvert à chaque membre |
| `POST /api/widgets`, `PUT …/{id}` | Créer, modifier : `labels`, `component`, `object`, `definition`, et `key` à la création pour choisir sa clé. `PUT …?version=` refuse (`widget_changed`) si quelqu'un l'a changé depuis. Demande le droit `schemas.write`, comme toutes les écritures. Pour un widget d'un module de l'entreprise, créer, modifier et supprimer demandent aussi `schemas.create_modules` |
| `DELETE /api/widgets/{id}` | Le supprimer. Refusé (`setting_used`) tant qu'un écran l'utilise |
| `GET /api/widgets/{id}/delivered` | Dans un lot : ce qu'était ce widget d'un module au départ du lot, s'il a changé. Sinon `null` |
| `POST /api/widgets/{id}/delivered?version=` | Reprendre cette version du module |
| `GET /api/widgets/components` | Les composants, avec leurs emplacements et ce que chacun accepte |
| `GET /api/widgets/objects` | Par type de fiche que la personne peut voir : ses informations et ses relations |
| `GET /api/widgets/preview?from=&record=&draft=` | Ce que montrerait un widget pas encore enregistré, depuis une fiche (`from` : son type), sans écran. Demande `schemas.write` |
| `GET /api/widgets/screens` | Les écrans que l'entreprise peut ranger, avec les widgets fournis par les modules et `layout`, l'identifiant de leur rangement s'il est enregistré |
| `GET …/screens/{screen}/layout` | Le rangement. `version` est vide si personne n'a rien rangé : les sections sont alors celles d'origine. `changed` dit quand il a été changé, et par qui (`at`, `by`) ; vide si personne ne l'a rangé ici |
| `PUT …/screens/{screen}/layout` | L'enregistrer : `version` (celle qui a été lue) et `sections`. En plus, si besoin : `removed` (les widgets fournis à ne pas montrer) et `widgets` (ceux à créer ou à modifier dans la même transaction). Refusé (`layout_changed`, `widget_changed`) si quelqu'un a changé l'un d'eux depuis |
| `DELETE …/screens/{screen}/layout?version=` | Revenir au rangement d'origine |
| `GET /api/widgets/pages` | Les pages des modules de l'entreprise que la personne peut voir, avec leur écran (`screen`), leur droit (`read`), leur place dans le menu et leurs rôles. Ceux qui créent des modules les voient toutes |
| `POST /api/widgets/pages/{module}` | Créer une page dans un module, dans une copie : `key`, `labels`, et `in_menu` pour la mettre dans le menu (non, sinon). Il n'y a qu'un type de page. `kind: "title"` crée à la place un titre du menu, qui ne s'ouvre pas, et cela ne change plus. Demande « Créer des modules », comme les deux lignes suivantes. Refus : `page_key_taken`, `page_exists` |
| `PUT …/pages/{module}/{clé}` | Tout enregistrer d'un coup : `labels`, `in_menu`, `under` (l'entrée du premier niveau ou le titre sous lequel elle se place ; refusé, `menu_one_level`, s'il y aurait plus d'un niveau dessous), `follows` (l'entrée du menu qui la précède), `roles`, `layout` (sauf pour un titre), et la `version` lue. Refusé (`layout_changed`) si quelqu'un l'a changée depuis, et (`widget_out_of_reach`) si un widget utilise un module qui n'est pas dans « A besoin de » |
| `DELETE …/pages/{module}/{clé}` | La supprimer, avec son rangement et le droit de la voir. Ses widgets restent dans le module, et ce qui était placé dessous revient au premier niveau du menu. Refusé (`setting_used`) si un écran a un lien vers elle |
| `GET …/screens/{screen}/page?record=` | Ce que cette personne voit pour cette fiche, sans les données. Une page d'un module n'a pas de `record`. `past=true` : la fiche est montrée à une date passée |
| `GET …/screens/{screen}/data/{clé}?record=&sort=&limit=&offset=` | Les données d'un widget posé. Pour un tableau : `sort` (une de ses colonnes, `-` devant pour l'ordre inverse) trie toutes les fiches, et `limit` (200 au plus) et `offset` donnent une page |
| `GET …/screens/{screen}/preview?record=&draft=` | Ce que montrerait un widget pas encore enregistré (`draft`, en JSON). Mêmes contrôles de droits qu'une lecture normale |

```json
{ "key": "top", "width": "two_thirds", "arrangement": "top", "content": [
  { "type": "widget", "key": "contacts", "widget": "contacts", "path": ["contacts"], "size": "large" },
  { "type": "supplied", "key": "accounts.addresses" } ] }
```

- **Sections** : quatre niveaux au plus, l'un dans l'autre. Une section range son contenu à gauche, en haut ou en onglets. Ce qui est caché ne laisse pas de trou, et une section dont tout est caché disparaît.
- **Nom d'une section** : il se voit en titre au-dessus d'elle, dans la langue de chacun (`labels`, facultatif). Sans nom, rien ne se voit.
- **Composer sur place** : dans l'éditeur, le nom d'une section se change d'un double-clic, sa largeur avec le crayon, et « + » propose d'y ajouter une section, un widget ou un lien. Chaque type de widget y a son icône (`web/src/modules/widgets/icons.ts`). Un composant ou une section se tire par toute sa surface, et se supprime d'un clic droit ; « ⋯ », en haut de sa grille, fait la même chose sans souris. Ctrl+Z annule et Ctrl+R rétablit (Cmd sur Mac), tant que rien n'est enregistré. Les workflows et les automatismes font pareil (`web/src/ui/useUndoing.ts`) ; l'écran appelle `remember()` avant chaque changement. Avec Maj, Ctrl+R et Cmd+R rechargent toujours la page.
- **Régler un widget sur son aperçu**, dans « Modules » : un clic droit le renomme ou le supprime, un double-clic change son titre, « + » coche ses colonnes et elles se glissent par leur titre (`web/src/modules/widgets/Arranging.tsx`). Ailleurs, un aperçu se regarde seulement.
- **Enregistrer dans « Modules »** : le bouton est toujours en haut à droite, dans le bandeau d'une copie ou dans une barre sans elle, et Ctrl+S ou Cmd+S font pareil. Un écran écrit `SaveButton` ou `SavingButton` là où il veut : `web/src/ui/Saving.tsx` l'y amène. Sur un téléphone, il reste en bas.
- **Chemin** : trois relations au plus, depuis la fiche de l'écran. Une fiche atteinte par deux chemins ne compte qu'une fois.
- **Relations d'une entreprise** : un champ de type lien fait une relation dans les deux sens, `extended.<champ>` depuis l'objet qui l'a, et `<objet>.<champ>` (`m_sales:deal.account`) depuis celui où il mène. Seuls les chemins des widgets les suivent, pas les guards. Les liens d'une table liée ou d'un groupe n'en font pas. Un champ archivé n'est plus proposé, mais ce qui passe déjà par lui reste.
- **Droits** : une fiche que la personne ne peut pas voir ne compte nulle part, à aucune étape d'un chemin, guard compris. Sans le droit de voir un type de fiche, tout widget qui passe par lui disparaît.
- **Guard d'un onglet ou d'un widget** : il range l'écran et ne protège rien. Ce sont les droits qui protègent.
- **Ce que dit un lien** : la fonction d'un contact est sur son lien avec un compte (`accounts.link.job_title`). Un widget montre celle du lien par lequel il est passé, et rien s'il n'en a pas suivi.
- **Étapes** (`rail`) : elles viennent de guards ou des valeurs d'une liste. Cliquer sur une étape ouvre un onglet, et ne change rien.
- **Temps par étape** (`step_times`) : pour un workflow, la durée moyenne et la plus longue à chaque étape, parmi les fiches que la personne voit.
- **Widgets fournis** par un module (adresses, historique, contacts…) : ils se placent comme les autres. Ceux qui ne sont ni placés, ni retirés restent à la fin de la page.
- **Construire** : dans « Modules » (`objets/widgets`), sous les objets du module. Un widget est rangé dans le module de son objet. On y règle son nom, sa forme, son objet et ce qu'il montre, avec un aperçu sur une vraie fiche. Dès le choix de la forme, un exemple avec des données inventées montre à quoi elle ressemble. Un widget placé garde son objet. Un widget placé sur plusieurs fiches demande confirmation avant de changer.
- **Personnaliser** : `personnaliser/{écran}/{fiche}` dans les écrans, avec le droit `schemas.write`. La page ne sait rien des comptes ni des contacts : elle sert pour tout écran de `screens()`. Deux chemins y mènent : « Personnaliser la fiche », qui ramène à la fiche après « Enregistrer », et « Pages » dans « Modules », sans fiche dans l'adresse, où l'on reste. Quand les réglages sont verrouillés, elle se lit et dit où la changer. Rien ne change pour les autres avant « Enregistrer », sauf « Revenir à la fiche de départ », qui s'applique tout de suite. On y place les widgets, avec leur chemin, leur taille et quand ils se voient. Ce qu'un widget montre s'y règle aussi, dans la même grille : c'est le même widget partout, et la grille dit sur quelles autres fiches il sert. Rien n'est enregistré avant la page, qui part avec ses widgets en une seule fois. Un bloc fourni par le CRM a un titre, une condition et, s'il montre des champs ajoutés, le choix de ces champs, pour cette page seulement (`SuppliedBlock`, `core/block.ts`). « Nouveau widget » mène à « Modules » puis ramène à la page (`modules/widgets/roundTrip.ts`) : ce qui n'est pas enregistré est gardé dans l'onglet du navigateur. Un widget qui ne va pas sur la page est montré en gris, avec la raison (`arrange/ways.ts`).
- **Fiches du CRM** : « Fiche d'un compte » et « Fiche d'un contact » sont sous « Pages » du module de base. Elles se composent et ne se suppriment pas. Une nouvelle page se crée toujours dans un module de l'entreprise.
- **Page d'un module** : elle ne part d'aucune fiche, et un widget y montre toutes celles que la personne peut voir. Un widget qui a besoin d'une seule fiche n'y est pas proposé. Elle se crée sous « Pages », dans « Modules » (`objets/nos-modules/{module}/pages/{page}`), n'entre dans le menu que si on le demande, et se lit à l'adresse `pages/{module}/{page}`. Son écran est `m_<module>:page:<clé>`, et le droit de la voir est le même nom suivi de `.read`. Ce droit n'ouvre aucune donnée. Au départ, seul l'administrateur l'a. La page est versionnée dans le dossier de son module, et part en production avec lui.
- **Liste des fiches d'un objet** : elle se pose sur une page, comme un widget (`"type": "list"` dans `sections`, avec `object`), à côté d'autres widgets si besoin. Le « + » d'une section la propose d'office pour chaque objet créé par l'entreprise dans ce module et dans ceux dont il a besoin. Elle garde sa recherche, son tri, ses filtres et « Nouvelle fiche », et ne donne aucun droit sur ces fiches. Elle part et revient avec son objet ; la page reste.
- **Menu** : une page se place au premier niveau, sous une entrée, ou sous un titre. Si cette entrée n'est pas visible pour quelqu'un, la page y est au premier niveau : on peut toujours l'atteindre. Un titre ne se voit que s'il a quelque chose dessous (`branches`, dans `web/src/core/menu.ts`).
- **Lien vers une page** : il se pose sur une page ou une fiche, à côté des widgets (`"type": "link"` dans `sections`). Il porte le nom de la page, ou un texte à lui. Qui n'a pas le droit de voir la page ne voit pas le lien. La page ouverte propose « Retour ».
- **Bouton d'ajout** (`adds` dans `definition`, avec son texte) : un widget qui montre plusieurs fiches d'un objet de l'entreprise peut en créer une. Sur la fiche d'un autre objet, la nouvelle y est reliée : le bouton ne se voit que si le chemin est un seul champ de type lien, et pour qui a le droit de créer. Le formulaire s'ouvre avec le lien rempli, quel que soit le preset, puis ramène à l'écran (`web/src/modules/records/linked.ts`).
- **Livré par un module** : un widget ne se place jamais seul sur l'écran d'un autre objet. Il est proposé dans « Ajouter un widget », sous le nom de son module, et l'écran de mise en production dit lesquels sont placés et lesquels restent à placer (`widgets` de l'aperçu). L'écran d'un objet du module arrive avec sa disposition. Comme une page, il ne montre que ce qui vient des modules de « A besoin de » (`widget_out_of_reach`).
- **Date passée** : les widgets réglés par l'entreprise sont cachés, car ils ne montrent que le présent.
- **Ce qu'un widget ou un rangement utilise** (propriété, valeur, guard, relation, widget) ne se supprime pas.

### Rapports

La page « Rapports » montre un tableau de fiches à la fois, page par page, avec la liste des rapports à gauche. Un rapport n'est pas un nouvel objet : c'est un widget « Tableau » posé sur l'écran `reports` (`crates/modules/widgets/src/reports.rs`). Son guard dit quelles fiches y sont, et ses colonnes ce qu'on en voit.

- **Les créer et les ranger** : « Personnaliser », comme pour tout écran, donc avec le droit `schemas.write`. Les sections regroupent les rapports dans la liste. Seul un tableau y va (`report_is_table`), et il ne peut pas être caché quand il est vide.
- **Qui voit quoi** : chacun voit ses fiches, et leur nombre. Un rapport dont on ne peut pas voir l'objet n'est pas proposé.
- **Trier** : un clic sur le titre d'une colonne trie toutes les fiches, pas seulement la page. Une colonne qui peut avoir plusieurs valeurs, comme la ville des adresses, ne se trie pas. Le rapport, le tri et la page sont dans l'adresse.
- **« Au plus »** ne compte pas ici : un rapport a toutes ses fiches.
- **Une vue de l'API** : chaque rapport en est une, `reports.<clé>`. L'export vers un tableur marche aussi.

### Formes écrites par une entreprise

Une forme est le dessin d'un widget. Une entreprise peut écrire les siennes, en TypeScript, dans un de ses modules : « Modules », puis « Formes avec du code ». Une forme a des places (texte, nombre, date, oui ou non), et un widget y met les informations d'une fiche, comme dans une forme du CRM.

```ts
import { bar, widget } from "crm";

widget(({ rows, theme, open }) => {
  for (const row of rows) {
    bar(row.label, row.value, theme.primary).onClick(() => open(row));
  }
});
```

Le fichier principal porte la clé de la forme (`funnel.ts`). Il donne une fois son dessin à `widget`, qui le relance quand les données changent. `"crm"` fournit :

| Nom | Effet |
|---|---|
| `widget(dessin)` | Le dessin reçoit `rows`, `total`, `theme` (les couleurs du CRM), `language`, et ce qui suit |
| `rows[i].label` | La valeur de la place `label` : un texte comme il s'affiche dans le CRM, un nombre, `true`, une date `AAAA-MM-JJ`, ou `null` |
| `text(row, "label")` | La même, toujours en texte, écrite pour la lecture : « 12 000 » |
| `open(row)`, `create()`, `position()` | Ouvrir une fiche, en créer une, lire la position de l'appareil. Chacune donne une promesse, et `null` si c'est refusé |
| `call("m_module:service", { texte })` | Faire appeler par le CRM un service coché pour la forme. Une promesse des résultats, ou `null` |
| `bar(nom, valeur, couleur?)`, `line(nom, valeur)` | Une barre, une ligne. `.onClick(…)` en fait un bouton, qui marche au clavier |
| `root` | L'élément à remplir pour tout autre dessin |

D'autres fichiers se déposent à côté et s'importent par leur nom (`import … from "./scale"`). C'est la seule façon d'utiliser une bibliothèque : un seul fichier `.js` ou `.mjs`, sans aucun autre import. 20 fichiers et 1 Mio au plus par forme.

- **À portée de son module** : un widget est au module de son objet. Il ne prend que les formes de ce module, et celles des modules cochés dans son « A besoin de ». Sur un objet du CRM (compte, contact…), c'est le module de la forme qui doit avoir coché le module de base. Sinon : `form_out_of_reach`, qui nomme le module à régler (`by`) et celui qui lui manque (`module`). L'écran ne propose que les formes permises, et décocher un module dont une forme sert est refusé (`module_in_use`).
- **Sur la page d'un module** : pour un widget sur un objet du CRM, cette page a aussi besoin du module de la forme (`widget_out_of_reach`).

| Appel | Effet |
|---|---|
| `GET /api/widgets/forms`, `GET …/{id}` | Les formes, puis une seule avec ses fichiers, les widgets qui l'utilisent et ses actions. Demande `schemas.write` |
| `GET /api/widgets/forms/new` | L'action qui ajoute une forme |
| `POST /api/widgets/forms`, `PUT …/{id}?version=`, `DELETE …/{id}` | Écrire une forme, dans une copie. Demande aussi `schemas.create_modules`. `places_used` donne les widgets touchés par un changement de places : `confirmed` l'accepte |
| `POST /api/widgets/forms/preview` | Le code transformé et des données, sans rien enregistrer |
| `GET /api/widgets/forms/{id}/code` | Le code transformé d'une forme. Ouvert à chaque membre. `code_stopped` si personne ne l'a accepté |
| `POST /api/widgets/forms/{id}/action` | Demander si la forme, puis la personne, ont le droit de faire cette action |
| `POST /api/widgets/forms/{id}/call` | Appeler un service coché pour la forme : `service`, `inputs`. Pour qui peut lire un objet d'un widget qui a cette forme |

- **Le serveur n'exécute jamais ce code.** Il le relit et le transforme en JavaScript avec [oxc](https://oxc.rs), et refuse de l'enregistrer s'il a une erreur, avec sa ligne. Il ne vérifie pas les types.
- **Dans le navigateur, le code tourne à part** : `web/public/form.html`, dans un cadre sans origine (`sandbox="allow-scripts"`). Il n'atteint ni la session, ni la page, ni internet : `crates/app/src/web.rs` donne à ce cadre des règles qui ferment tout. En développement, `npm run dev` ne donne pas ces règles : seul le vrai programme les applique.
- **Ce qu'il reçoit** : les places de son widget, déjà filtrées par les droits de la personne, sans l'identifiant des fiches.
- **Ce qu'il demande** passe par la page, puis par le serveur, qui contrôle ce qui a été coché pour la forme et les droits de la personne. Ouvrir ou créer une fiche demande en plus que la personne soit dans le widget.
- **S'il échoue ou ne répond plus**, son cadre le dit et propose de réessayer. Une boucle sans fin s'arrête après 2 secondes. Un code malveillant peut encore ralentir l'onglet : c'est pourquoi quelqu'un le lit avant la production.
- **En production, seul le code accepté tourne.** À la mise en production, un administrateur lit chaque code nouveau ou changé et l'accepte : `code` dans `GET /api/environments/{id}/update`, `accepted` (l'empreinte de chaque forme) dans le `POST`. Sans cela, le serveur refuse (`code_not_accepted`). L'accord est gardé avec la personne, la date et la version. Si le code de la base n'a plus l'empreinte acceptée, il ne part plus vers le navigateur.
- **Un module du CRM** peut faire accepter autre chose de la même façon : `Module::code` le donne. Les services extérieurs le font pour ce qui sort (`sends`).

### Services

Tout service a la même base, qu'il soit proposé par le CRM ou par un module de l'entreprise : un nom, le contexte qu'il attend, les champs à remplir, une exécution, et s'il peut être défait avec le reste. Ce qui appelle un service ne connaît que cette base (`crates/modules/services/src/base.rs`).

1. `crm_services::find(tx, nom)` donne le service, `offers(tx, module)` tous ceux qu'un module peut appeler.
2. `offer.fields(tx, contexte)` donne les champs : clé, noms, type, obligatoire, norme. Un service sans contexte répond toujours les mêmes.
3. `offer.prepare(tx, contexte, valeurs)` contrôle tout avant d'agir. Un refus nomme `context.object`, `context.field`, `context.event` ou `inputs.{clé}`.
4. `call.run(tx)` exécute un service du CRM dans la transaction reçue : s'il échoue, rien de lui n'y reste. `call.send(db, caller, ctx)` appelle un site, sans transaction ouverte. `call.undoable()` dit lequel des deux. `call.by(module)` dit au nom de quel module un évènement part : il doit avoir besoin de celui de l'évènement.

| Service du CRM | Contexte | Champs |
|---|---|---|
| `crm:create_record` « Créer une fiche » | `object` : `account`, `m_support:ticket`… | Ceux de l'objet, lus au moment où on les demande : `name`, `extended.priority`… |
| `crm:fill_field` « Remplir un champ » | `object` et `field` | `record`, `value` |
| `crm:assign_owner` « Désigner un responsable » | `object` | `record`, `user` |
| `crm:wait` « Attendre » | rien | `amount`, un nombre entier, et `unit` : `minutes`, `hours` ou `days`. Un an au plus. Seulement dans un automatisme |
| `crm:start_automation` « Lancer un automatisme » | `automation` : `m_support.automation:welcome` | `record`, une fiche du type sur lequel il porte |
| `crm:find_address` « Base Adresse Nationale » | rien | `text`, l'adresse cherchée. Il sort du CRM (`call.send`), comme ceux des modules |
| `crm:send_event` « Déclencher un évènement » | `object` et `event` : `m_installation.event:installation_done` | `record`, d'où il part, puis ceux de l'évènement : `extended.wished_date`… |

Un service du CRM ne contrôle pas les droits de la personne : `call.needs()` dit la permission qu'il faudrait pour le faire à la main, et celui qui appelle décide. Pour écrire, il demande au module de l'objet (`Module::write_record`), qui applique ses propres règles.

`GET /api/services/offers?module=` liste les services et qui les propose, `GET /api/services/offers/{nom}/fields?object=…&field=…&event=…` leurs champs. Les deux demandent `schemas.write`.

### Validation d'adresse (RNVP)

Le CRM propose un service qui redresse une adresse, vérifie qu'elle existe et donne sa position : `crm:find_address`, rangé dans « Validation d'adresse (RNVP) » (`crates/modules/services/src/addresses.rs`). Il interroge la Base Adresse Nationale, par le service public de la Géoplateforme (IGN), sans clé et pour la France seulement.

- **Il fait partie du module de base**, où « Services » le montre avec ceux du CRM. Un clic mène à son réglage.
- **Il remplit les adresses dès le départ.** Dans « Modules », sur la table « Adresses », le groupe « Remplir avec un service » permet de le garder, de n'en prendre aucun ou d'en choisir un autre, réglé d'après un contrat externe. C'est un réglage comme un autre : il se copie et se met en production.
- **À la saisie**, l'écran propose des adresses sous la rue. Un clic remplit la rue, le code postal et la ville. « Valider l'adresse » contrôle une adresse tapée à la main. Rien ne change sans un clic, et rien n'empêche d'enregistrer.
- **« Non vérifiée »** s'affiche sur une adresse que le service n'a pas reconnue, dans un pays qu'il connaît. « Vérifier » ouvre l'adresse pour la contrôler. Les adresses d'avant, celles des imports et celles reçues par l'API commencent ainsi. Un autre service, qui ne dit pas les pays qu'il connaît, vaut pour tous.
- **Une rue sans le numéro tapé** est proposée, mais reste « Non vérifiée », sans position.
- **Seule l'adresse part** : ni le nom du client, ni celui de l'entreprise, ni celui de la personne.
- **La position** (`latitude`, `longitude`) est gardée avec l'adresse. Elle s'efface dès que l'adresse change, sauf si quelqu'un l'a donnée à la main (voir « Territoire et cases »).
- `CRM_ADDRESS_URL` remplace l'adresse du service public, pour une installation qui a le sien. Il doit répondre comme lui à `/search?q=…&limit=…`.

### Contrats externes

Un contrat externe dit, au format OpenAPI (3.0 ou 3.1, en JSON ou en YAML), ce qu'on peut demander à un autre logiciel. Il se range dans un module, sous « Automatismes ». Toutes ses méthodes sont disponibles pour les services.

| Appel | Effet |
|---|---|
| `GET /api/services/contracts`, `GET …/{id}` | Les contrats, puis un seul avec ses méthodes. Demande `schemas.write` |
| `GET /api/services/contracts/{id}/method?key=POST /messages` | Ce qu'une méthode demande et répond, champ par champ |
| `POST /api/services/contracts/read` | Lire un contrat, d'une adresse (`url`) ou d'un fichier (`text`). N'enregistre rien. Demande aussi `schemas.create_modules`, dans une copie, comme les suivants |
| `POST /api/services/contracts` | Ajouter celui qui vient d'être lu : `module`, `name`, `category`, `site`, `files` |
| `POST /api/services/contracts/{id}/read` | Le relire : `same`, ou ce qui a changé (`changes`). N'enregistre rien |
| `PUT /api/services/contracts/{id}`, `DELETE …` | Changer son nom, son site, sa catégorie ou ses fichiers ; le supprimer si rien ne l'utilise |
| `POST /api/services/contracts/{id}/approval`, `DELETE …` | Valider les sites d'un contrat ajouté par un agent (`sites`, ceux que la personne a lus), ou retirer la validation. Pour une personne qui a `schemas.create_modules`, dans une copie, sans passer par un lot |
| `GET /api/services/categories`, `POST …` | Les catégories de services, avec les contrats de chacune ; en ajouter une. Demande `schemas.write` |
| `PUT /api/services/categories/{id}`, `DELETE …` | La renommer ; la supprimer si aucun contrat n'est dedans |

- **Le CRM garde sa propre copie** du contrat. Un changement chez l'autre logiciel ne change rien ici tant que personne ne relit le contrat et ne l'accepte.
- **Une catégorie dit à quoi sert un contrat**, comme « Service de SMS ». Elle est facultative, et la liste est commune à toute l'entreprise. Sa clé, comme `sms_service`, vient de son nom en anglais et ne change jamais : un module venu d'une autre entreprise retrouve ainsi la même.
- **Un seul site est appelé**, choisi en ajoutant le contrat, le même dans tous les environnements. Un fichier doit donner l'adresse complète de son site.
- **Aucune clé** n'est dans un contrat : elle se donne dans chaque service.
- **3 Mo au maximum**, avec les fichiers vers lesquels il renvoie.
- **Un contrat ajouté par un agent attend une personne.** Tant qu'elle n'a pas validé ses sites, rien ne part : ni essai, ni forme, ni workflow, ni automatisme (`service_site_to_approve`, avec le site et le contrat). La validation vaut pour ce contrat et ce site, dans cette copie (`system.approved_sites`) : les services suivants sur le même site n'attendent plus. Si un agent fait appeler un autre site à un contrat, même ajouté par une personne, il est de nouveau à valider. En production, c'est l'accord de l'administrateur sur chaque service qui compte.

### Services extérieurs

Un service extérieur est un appel à un autre site (chercher une adresse, envoyer un SMS), réglé dans un module de l'entreprise : « Modules », puis « Services ». Il appelle **une seule méthode d'un contrat externe**, de son module ou d'un module de son « A besoin de ». Il travaille sur la fiche d'un objet, sur des informations à fournir (texte, nombre, date, oui ou non, obligatoire ou pas, avec une norme pour un texte), sur les deux, ou sur rien.

Trois scripts JSLT au plus disent ce qu'il fait. Un script n'est demandé que si la méthode en a besoin :

| Script | Ce qu'il donne |
|---|---|
| `parameters` | Les paramètres de la méthode (adresse, en-têtes), par leur nom : `{ "q": $.text }` |
| `body` | Le corps envoyé |
| `keep` | Ce qu'on garde de la réponse : un objet pour un résultat, une liste pour plusieurs. Facultatif si le service « envoie ou modifie » |

Les deux premiers lisent les champs de la fiche et les informations à fournir au même niveau (`$.name`, `$.text`). Une fiche liée se demande par sa clé : `record("account", $.account)`, d'abord dans une variable. Ce qu'ils donnent est comparé au contrat **avant chaque appel** : un champ obligatoire absent, inconnu ou du mauvais type, et rien ne part (`service_unfit`).

Il sert à trois choses : remplir ce qu'on saisit dans une table (groupe « Remplir avec un service » de la table, dans « Modules »), être appelé par une forme avec du code qui l'a coché, et être appelé par une étape d'un workflow ou une case d'un automatisme.

| Appel | Effet |
|---|---|
| `GET /api/services`, `GET …/{id}` | Les services (`services`, avec les actions `add` et `try_out`), puis un seul avec ce qui l'utilise, son dernier échec et si sa clé est là (`has_key`), jamais la clé. Demande `schemas.write` |
| `POST /api/services`, `PUT …/{id}?version=`, `DELETE …/{id}` | Écrire un service, dans une copie. Demande aussi `schemas.create_modules`. `service_in_use` dit où il sert : `confirmed` l'accepte |
| `POST /api/services/try`, `POST …/{id}/try` | L'essayer, avant de l'enregistrer ou après : `inputs`, et `call` pour appeler vraiment. Sans `call`, rien ne part : on voit la demande qui partirait et la réponse annoncée par le contrat, ou ce que `keep` garde de `answer` |
| `PUT /api/services/{id}/key`, `PUT …/{id}/live` | Pour cet environnement : sa clé d'accès, et s'il est vraiment appelé depuis un test. En production, la clé est donnée par un administrateur |
| `GET /api/services/fills` | Les tables remplies par un service. Ouvert à chaque membre |
| `PUT /api/services/fills/{table}`, `DELETE …` | Choisir le service d'une table, et quel champ reçoit quoi |
| `POST /api/services/fills/{table}/search` | Ce que le service trouve pour `text`. Demande le droit de modifier l'objet de la table |

- **Le serveur appelle, jamais le navigateur.** En `https` seulement, vers une adresse publique, contrôlée à chaque appel sur l'adresse réellement contactée. Une redirection est un refus. 5 secondes et 512 Kio au plus. Pour les essais, `CRM_OIDC_ALLOW_PRIVATE_NETWORK=true` ouvre aussi le réseau interne, comme pour les services de connexion.
- **Aucune transaction n'est ouverte** pendant qu'un site répond. Un module appelle par `crm_kernel::services::Caller`, seule sortie possible.
- **Pas trop souvent** : 120 appels par minute et par personne, 600 par entreprise, 10 en même temps. Ces comptes sont en mémoire : ils repartent de zéro au redémarrage, et chaque programme a les siens.
- **Chaque valeur est écrite pour sa place** : adresse, en-tête, JSON ou formulaire. Elle ne peut pas en sortir.
- **Un contrat qui change** signale les services touchés. Si la méthode d'un service n'existe plus, il n'envoie plus rien (`service_method_gone`) et ses réglages le disent.
- **La clé d'accès** est chiffrée avec `CRM_SECRET_KEY`, dans la base système. Elle n'est ni dans git, ni dans une copie, ni dans l'historique ou le journal, ni dans une réponse. Elle ne part que vers le site pour lequel elle a été donnée : si l'adresse change de site, il en faut une autre.
- **Depuis un environnement de test**, un service qui « envoie ou modifie » rend la réponse annoncée par le contrat, sauf si quelqu'un coche « Appeler le vrai service depuis ce test ». Cette case ne se copie pas.
- **En production, seul ce qui a été accepté part.** L'administrateur voit le site, les informations à fournir et les scripts, et accepte, par le même mécanisme que le code des formes. Tout changement de la méthode, du site, de l'objet, des informations ou d'un script le redemande ; les noms, ce qui est obligatoire et les normes, non. Sans clé d'accès, le service attend : ses réglages le disent.
- **Pour remplir une table**, un service « lit seulement », n'a pas d'objet et reçoit un seul texte. Ce qu'il trouve n'est que proposé : la personne corrige, puis enregistre avec ses droits et les normes des champs. S'il échoue, elle saisit à la main, et qui règle le service voit pourquoi et depuis quand.
- **`Idempotency-Key`** : un appel que le CRM peut refaire de lui-même (celui d'un workflow) porte cet en-tête, le même à chaque essai, sauf si le service règle déjà le sien. Un site qui le respecte ne fait pas deux fois la même chose.
- **À portée de son module**, comme les formes : une table, une forme ou un workflow prend les services de son module et de ceux de son « A besoin de ». Un service part, s'archive et revient avec son module.

### Services en Rust

Un service en Rust est un calcul écrit par un développeur avec [`sdk`](sdk/GUIDE.md), publié dans un registre, puis ajouté à un module : « Modules », « Services », puis « Service en Rust ». Les registres permis se règlent dans « Administration ». Son nom est `m_support.rust:price`, et workflows et automatismes l'appellent comme les autres (`crates/modules/services/src/rust/`).

Un module peut donc contenir du code que le serveur exécute, mais seulement ainsi : un fichier WebAssembly, dans une boîte fermée (`crates/sandbox`).

| Appel | Effet |
|---|---|
| `GET /api/services/rust`, `GET …/{id}` | Ceux des modules, avec les registres permis et l'action `add`, puis un seul. Demande `schemas.write` |
| `GET /api/services/rust/versions?registry=&package=` | Les versions d'un paquet, la plus récente d'abord. Demande aussi `schemas.create_modules`, comme les suivants |
| `GET /api/services/rust/content?registry=&package=&version=` | Ce que le fichier dit de lui-même : ses services, ce qu'ils reçoivent et ce qu'ils rendent |
| `POST /api/services/rust` | L'ajouter, dans une copie : `module`, `registry`, `package`, `version`, et `service` si le paquet en a plusieurs |
| `GET /api/services/rust/{id}/newest`, `GET …/changes?version=` | La version sortie depuis, puis ce qu'une autre version change et qui s'en sert |
| `PUT /api/services/rust/{id}`, `DELETE …` | Changer de version (`version`, et `from`, l'empreinte du fichier actuel), ou le supprimer si rien ne l'utilise |
| `POST /api/services/rust/{id}/try` | L'essayer avec des valeurs (`inputs`) : le résultat et le temps |

- **Rien ne se saisit** : le nom, ce qu'il reçoit et ce qu'il rend viennent du fichier.
- **Le CRM garde le fichier** (`system.service_files`), une seule fois pour toutes les entreprises. Une version publiée de nouveau, un registre fermé ou un paquet effacé n'y changent rien. Production, copies et sauvegardes appellent le même fichier, à l'octet près.
- **Il ne voit que ce qu'on lui donne** : ni réseau, ni fichiers, ni base, ni heure, ni reste d'un autre appel. Avec les mêmes valeurs, il rend la même chose.
- **Ses limites** : 5 secondes, 64 Mio de mémoire, 20 Mio pour le fichier. S'il les dépasse, s'arrête ou rend autre chose que ce qu'il annonce, l'action échoue avec sa raison, rien n'est enregistré et le CRM continue.
- **Un refus prévu**, comme « Remise trop grande », s'affiche tel quel sur la fiche.
- **Il est fait à sa place dans l'étape**, pas à la fin comme un service extérieur. Les actions suivantes de l'étape se servent de ce qu'il rend : `result.{clé de l'action}.fields.{champ}`. L'historique dit le service et sa version.
- **Une version qui retire ce qu'un workflow ou un automatisme utilise est refusée** (`rust_change_used`), tant qu'il l'utilise.
- **Un service part, s'archive et revient avec son module.**

### Workflows

Un workflow est réglé dans un module, sous « Workflows ». Il démarre sur un évènement d'une fiche, puis un autre évènement, ou l'expiration de l'étape, la fait passer d'une étape à la suivante, avec un guard si on veut.

**Un bouton n'est pas l'affaire du workflow.** C'est un widget « Bouton », placé et réglé sur une page, qui déclenche un évènement (voir « Boutons »). Les boutons réglés dans des étapes avant ce choix marchent encore et se modifient ; l'écran et les programmes n'en ajoutent plus (`button_of_page`). On les refait à la main, sans conversion.

| Appel | Effet |
|---|---|
| `GET /api/workflows` | Tous les workflows, avec les fiches en cours par version (`in_progress`), parmi celles que la personne voit. Ouvert à chaque membre |
| `GET /api/workflows/actions` | Ce qu'on peut faire d'un workflow : créer, modifier, supprimer, et pourquoi pas maintenant |
| `GET /api/workflows/events` | Les évènements qu'un workflow peut attendre, avec les types de fiches que chacun concerne (`about`) et, pour ceux de la société, leurs champs (`fields`) |
| `POST /api/workflows/{module}` | Créer : `key`, `labels`, `object`, `definition` (`multiple`, `starts`, `steps`), et `places` si des étapes ont été rangées à la main dans le schéma. Demande le droit `schemas.create_modules`, comme les deux suivants |
| `PUT /api/workflows/{module}/{key}` | Modifier : `version`, `labels`, `definition`, `places` (sans lui, les étapes restent où elles sont). Refusé (`workflow_changed`) si quelqu'un l'a changé depuis. Chaque changement est une nouvelle version : les fiches en cours finissent sur la leur. Déplacer une étape dans le schéma n'en crée pas |
| `DELETE /api/workflows/{module}/{key}` | Le supprimer. Les fiches en cours le finissent |
| `GET /api/workflows/with_guard/{key}` | Les workflows dont des fiches en cours regardent ce guard |
| `GET /api/workflows/records/{object}/{id}` | Ce que suit une fiche : ses étapes, et les boutons que la personne peut utiliser |
| `POST /api/workflows/instances/{id}/press` | Cliquer sur un bouton : `transition`, avec `step` et `entered_at` tels qu'ils ont été montrés, et `values` si le bouton demande des champs. Refusé (`step_changed`) si la fiche a avancé depuis |
| `POST /api/workflows/instances/{id}/records` | Ajouter une fiche (`object`, `id`) à celles du workflow. Demande le droit de modifier la fiche suivie et de voir l'autre. Refusé (`record_not_counted`) si aucun passage n'attend de fiche de cet objet |
| `POST /api/workflows/instances/{id}/force` | Faire avancer la fiche sans la condition : `transition`, `step`, `entered_at` et `reason`. Demande le droit `workflows.force`. Refusé (`nothing_to_force`) si c'est déjà là que la fiche irait. `lead`, le même pour tous les cas d'un évènement, dit lesquels vont ensemble |
| `GET /api/workflows/instances/{id}/move` | Les étapes où déplacer la fiche dans la version d'aujourd'hui, et celle qui est proposée. Administrateur seulement, comme le suivant |
| `POST /api/workflows/instances/{id}/move` | La déplacer : `version` montrée, `to` (clé de l'étape), `step`, `entered_at` et `reason`. Refusé (`newer_version`) si une autre version est sortie depuis |
| `GET /api/workflows/versions/of/{id}` | Les versions d'un workflow que des fiches suivent, et combien : le même nombre pour tous, avec celles que la personne ne voit pas (`hidden`) |
| `GET /api/workflows/versions/{id}/records` | Ces fiches, 50 à la fois (`after`) : seulement celles que la personne voit |
| `GET /api/workflows/relations/{object}` | Les fiches reliées à celle qui suit un workflow, dont une action peut se servir |
| `GET /api/workflows/person` | Ce qu'une action peut prendre de la personne qui fait le passage |
| `GET /api/workflows/single/{object}` | Les champs qui ne peuvent pas être identiques sur deux fiches, pour en trouver une par une valeur |
| `POST /api/workflows/failures/{id}/retry` | Réessayer ce qu'un évènement n'a pas pu faire. Demande le droit de modifier la fiche |
| `POST /api/workflows/calls/{id}/retry` | Appeler tout de suite un service extérieur qui n'a pas répondu. Demande le droit de modifier la fiche |
| `POST /api/workflows/compose/{object}/{id}` | Essayer un texte sur une fiche : `fill`, `step` (nom de l'étape), `into` (le champ à remplir). Ne change rien. Répond avec les droits de la personne : ce qu'elle ne peut pas lire est signalé (`hidden`), jamais montré. `unsure` donne les cas dont le guard porte sur l'évènement ou la fiche d'origine : une fiche d'exemple n'en dit rien, et le texte rendu est celui qui vaut s'ils ne s'appliquent pas |

- **Une étape a deux listes d'actions** : `actions`, faites en y entrant, et `exit_actions`, faites en en sortant, avant celles de l'étape suivante. Une action appelle un service (`service`, `context`, `values`), avec un `guard` si on veut : s'il n'est pas rempli, elle est passée et les suivantes se font.
- **Une valeur** est fixe, copiée, vide, une date calculée, un lien ou un texte composé. Une source est la fiche suivie (`record`), une fiche reliée (`record.<relation>`), une fiche faite par une action placée avant (`made.<action>`) ou celle de l'évènement (`event.<objet>`). Après un départ sur un évènement de la société, aussi la fiche qui l'a envoyé (`origin.<objet>`) et ses champs (`started.<clé>`). Quand un évènement de la société fait avancer la fiche, ce qu'il dit est lu sous `arrived.<clé>` par les actions de sortie et d'entrée de ce passage : le motif tapé au clic s'écrit ainsi sur la fiche. La personne qui fait le passage est une source aussi (`person`). Une date peut se compter depuis une autre (`days_after`). Jamais une fiche ni une personne précise.
- **La personne qui fait le passage** (`person.fields.id`, `.name`, `.email`, `.team`, `.team_id`) est celle qui clique, ou celle qui a fait l'évènement. Une action programmée prend celle qui a fait entrer la fiche dans l'étape, et un automatisme celle qui l'a fait démarrer. Un agent compte pour la personne pour qui il agit. Une expiration, une clé d'API ou quelqu'un qui n'a plus accès : il n'y a personne. Le champ garde alors sa valeur et l'historique le dit (`kept`) ; s'il est obligatoire et vide, l'action échoue (`nobody_there`). Le réglage prévient quand l'étape peut être atteinte sans personne.
- **Un texte composé** (`text`) est une suite de morceaux : `{"text": "Livrer chez "}` ou `{"hole": {"source", "look", "otherwise"}}`. Un trou lit les mêmes sources qu'une copie, ou l'étape (`step.name`, `step.entered`, `step.left`). `look` dit comment l'écrire (`as_is`, `uppercase`, `short_date`, `long_date`, `amount`) et `otherwise` quoi écrire s'il est vide. Des accolades tapées par quelqu'un restent des accolades : rien n'est cherché dans un texte.
- **Un texte selon le cas** (`cases`) prend le texte du premier guard rempli, sinon `otherwise`.
- **Le résultat** est écrit dans la langue de référence de l'entreprise, libellés et dates compris. S'il est trop long pour le champ, l'action échoue et le dit : rien n'est coupé.
- **Tout ou rien** : si une action échoue, rien n'est enregistré et la fiche reste à son étape. Après un clic, la personne lit pourquoi. Après un évènement, l'échec est gardé sur la fiche, où on peut réessayer.
- **Un service extérieur est appelé en dernier**, quel que soit son rang, une fois le passage enregistré : rien ne pourrait l'annuler. Si une autre action échoue, il n'est pas appelé. Le module du workflow doit déclarer qu'il a besoin du module du service.
- **S'il ne répond pas**, la fiche reste à sa nouvelle étape et l'échec s'affiche sur elle, avec sa raison. Le CRM le rappelle comme il refait un évènement : après 10 secondes, 1 minute, 5 minutes, 30 minutes, puis 2 heures. Ensuite, il attend « Réessayer ». Un service qui échoue n'empêche pas les suivants.
- **Un passage n'appelle un service qu'une fois avec succès**, même après un redémarrage ou avec deux programmes en marche. Une seule limite : si le programme s'arrête entre la réponse du site et son enregistrement, ou si le site répond trop tard, l'appel repart avec la même `Idempotency-Key`. Seul un site qui la respecte évite alors le doublon.
- **L'historique de la fiche** dit quel service a été appelé, pas ce qui lui a été envoyé. Ce qui attend (`workflows.waiting_calls`) est effacé après l'appel, et ne se copie pas dans un autre environnement. Rien n'est appelé pendant qu'une version des réglages est appliquée.
- **Les actions ne dépendent pas des droits de la personne.** L'historique d'une fiche créée dit de quel workflow elle vient.
- **Une étape se règle par ce qui peut y arriver** : un évènement, ses guards, puis l'étape d'arrivée. Dans `transitions`, les passages d'une étape sur le même `event` sont les cas de cet évènement ; ceux d'un bouton partagent la même `button.key`. Ils sont essayés dans l'ordre, et le premier rempli donne l'étape. Un cas sans condition vaut « sinon » : il doit être le dernier (`condition_missing` sinon). Aucun cas rempli : la fiche reste à son étape (`condition_unmet` pour un bouton). Le guard est regardé au moment du clic.
- **Un bouton peut demander des champs de la fiche** (`button.asks`) : `field`, `required`, et `filled` (ouvrir avec la valeur de la fiche, sinon vide). Une fenêtre les demande, puis la réponse et le passage sont enregistrés ensemble, en une seule ligne d'historique. Les guards du bouton regardent la fiche avec les réponses ; s'ils refusent, rien n'est gardé et la fenêtre reste ouverte.
  - Qui peut cliquer peut répondre, même sans le droit de modifier la fiche. Un champ toujours obligatoire sur la fiche l'est aussi ici.
  - Un champ ouvert vide et laissé vide ne change rien ; un champ ouvert avec sa valeur puis vidé est effacé.
  - On peut demander tous les champs d'une fiche, sauf ce que seules certaines fiches ont, et les liens du CRM vers une autre fiche (le compte principal d'un contact).
- **« Retrouver ou créer »** (`find_first` d'une action « Créer une fiche », aussi dans un automatisme) : les règles de doublon de l'objet disent si la fiche existe déjà (`workflows/src/finding.rs`).
  - Même fiche, pour une règle exacte : elle est utilisée sans question, et la suite du workflow travaille sur elle. Seuls ses champs vides sont remplis ; un lien à plusieurs réponses en reçoit une de plus.
  - L'action remplit aussi une ligne de chaque table liée (`emails.value`, `visits.extended.city`), et les règles de ces tables comptent : un contact est retrouvé par son e-mail. Une ligne qui manque est ajoutée, jamais deux fois. Si deux règles désignent deux fiches, l'action est refusée (`several_records`).
  - Fiche qui ressemble seulement, ou fiche archivée : la personne qui clique choisit. L'écran envoie `ask: true` ; le serveur répond `records_to_settle` sans rien enregistrer, puis reçoit `settled` (par clé d'action : `create` ou `use`). Sans personne (évènement, échéance, API), une nouvelle fiche est créée et signale celles qui lui ressemblent.
  - Une fiche que la personne ne voit pas est annoncée sans son nom si elle est la même, et n'est pas annoncée si elle ressemble seulement.
  - La fiche est toujours créée d'abord, puis annulée si elle existait : les règles comparent ainsi ce qui est vraiment enregistré, même quand deux passages arrivent en même temps.
  - L'historique dit « trouvée » ou « créée », et les champs remplis.
- **« Quelqu'un dans une équipe »** (`{"mode": "team", "team", "way", "guard", "most", "otherwise"}`) remplit un champ qui désigne une personne, dans un workflow comme dans un automatisme (`workflows/src/turns.rs`).
  - `way` : `turn`, la personne dont la dernière fiche reçue est la plus ancienne ; `least`, celle qui a le moins de fiches en cours remplissant `guard` (à égalité, le tour décide). `most` : une personne qui en a déjà autant est passée, dans les deux façons.
  - Sont passées aussi les personnes absentes, sans accès, ou dont le rôle ne voit pas ces fiches. Si personne n'est libre : `otherwise`, sinon le champ reste comme il est, et l'historique dit pourquoi. Un champ obligatoire refuse alors le passage (`nobody_free`).
  - Il y a un seul tour par équipe, tous objets et workflows confondus. Un nouveau venu passe en premier, une fois. Deux passages simultanés se suivent, et un passage refusé ne compte pas.
  - Pour garder la personne déjà là, mettre un guard « Responsable est vide » sur l'action. Une copie repart sans aucun tour.
  - `GET /api/workflows/turns/{team}` montre où en est chacun, pour l'écran de réglage.
  - Un champ demandé ne se supprime pas (`setting_used`). L'étape suivante n'entend pas les réponses comme une modification de la fiche.
  - L'API et les agents reçoivent ces champs comme paramètres de l'action.
- **Un évènement venu d'ailleurs** fait avancer la fiche à laquelle il mène. Par un lien : `follows`, par type de fiche d'où il vient, comme pour un départ (`{"contact": "record.extended.main_account"}`). Par une valeur, pour un évènement de la société : `matches`, un champ de l'évènement (`field`) égal à un champ de la fiche (`to`), qui ne peut pas être le même sur deux fiches (`not_single` sinon). Aujourd'hui, seul un index unique de la base le garantit. Un évènement qui nomme directement la fiche n'a rien à régler. Le guard d'un cas peut porter sur la fiche suivie, sur celle d'où vient l'évènement, ou sur ce qu'il dit : on ne sait alors qu'à son arrivée s'il est rempli.
- **S'il ne mène à aucune fiche** (lien vide, aucune fiche avec cette valeur, fiche archivée), rien n'avance, et l'historique de la fiche d'où il vient dit pourquoi, ou celui du workflow s'il ne vient d'aucune. Une fiche qui est à une étape sans passage pour cet évènement y reste, sans rien dire.
- **Le schéma** (`Schema.tsx`) montre les étapes en cases et chaque cas en flèche ; la liste (`Diagram.tsx`) montre la même chose. Les deux ouvrent le même panneau. Tirer une flèche demande un évènement (arbre de `eventTree.ts`, dans une liste qui se déplie, `ui/TreeSelect.tsx`) ou l'expiration. Une deuxième flèche pour le même évènement demande un guard sur l'une des deux : elle est essayée avant celle qui n'en a pas, qui reste la dernière (`withGuardedWay`). Une flèche choisie se supprime avec sa croix ou la touche Suppr ; un évènement part avec sa dernière flèche. Le clic droit (ou Maj+F10) ouvre le même menu que dans le schéma des objets (`ui/Menu.tsx`) : sur le fond, ajouter une étape, dont la case arrive à cet endroit ; sur une étape, la supprimer. Suppr ou Retour arrière supprime l'étape choisie. Supprimer une étape demande toujours une confirmation, et la première reste. Les étapes que personne n'a déplacées se rangent toutes seules. Le cadre (zoom, glisser, clavier) est celui des automatismes (`Canvas.tsx`).
- **Un passage peut ramener à la même étape**, pour refaire ce qu'elle fait en entrant. Pas s'il se fait tout seul : ni l'expiration, ni l'attente de fiches.
- **Une étape peut expirer** : `expiration` donne la durée (`after` : `amount` et `unit`, `minute`, `hour` ou `day`) et l'étape où aller (`to`). Le temps compte depuis l'entrée dans l'étape. Des jours sont ceux du calendrier de l'entreprise : ils tombent à la même heure, même si l'heure change entre-temps. À l'échéance, la fiche avance comme après un évènement, avec ses actions, et un échec se réessaie depuis la fiche. Si elle quitte l'étape avant, rien ne se passe. Archivée, elle ne bouge pas ; restaurée après l'échéance, elle avance aussitôt. Ce qui attend (`workflows.timers`) ne se copie pas dans un autre environnement.
- **Une étape peut faire des actions pendant que la fiche y est** : `timed_actions`, chacune avec son délai (`after`, comme pour l'expiration), compté depuis l'entrée. Elles se font dans l'ordre du temps, puis dans celui de la liste, et toujours avant l'expiration. La condition est regardée à ce moment-là. Une action qui échoue n'arrête ni les suivantes ni l'expiration : elle se réessaie depuis la fiche tant que celle-ci est à l'étape. Sortir de l'étape supprime celles qui restent, et l'historique dit combien ; y revenir les reprogramme toutes. Rien ne se fait sur une fiche archivée : une fois restaurée, ce qui est tombé entre-temps ne se fait pas.
- **Une étape peut avoir une durée normale** (`normal` : `amount` et `unit`, comme pour l'expiration). Au-delà, la fiche est « trop longtemps à cette étape » et l'évènement `workflow_instance.overdue` part, une seule fois par passage. La fiche ne change pas d'étape.
  - Une durée normale plus longue que l'expiration est refusée (`normal_after_expiration`), et la dernière étape n'en a pas (`never_late`).
  - La limite lue est celle du workflow d'aujourd'hui, même pour une fiche sur une ancienne version : la changer compte tout de suite.
  - Le retard est cherché à chaque passage du traitement de fond, au moins une fois par minute (`workflows/src/stays.rs`) : rien n'est planifié. Une fiche archivée n'est jamais signalée.
- **Le temps passé aux étapes** est calculé à la lecture, à un seul endroit (`Module::measures`, `kernel/src/measures.rs`), pour tout ce qui le montre : listes, exports, guards, widgets, API et données pour les rapports.
  - Les clés sont `workflow.<module>.<workflow>.` puis `step` (l'étape), `since` (depuis quand, en jours), `late` (trop longtemps) et `time.<étape>` (total de tous les passages, en jours).
  - Revenir à une étape fait repartir `since` de zéro ; `time` s'ajoute. Changer de version sans changer d'étape continue la durée.
  - Une liste montre l'étape et la durée, filtre et trie dessus. Une liste placée sur une page peut choisir les autres colonnes. `GET /api/views/{object}/measures?ids=…&columns=…` les donne pour 200 fiches au plus.
  - Un workflow ou une étape dont un guard, un widget, une page ou une vue se sert ainsi ne se supprime pas.
- **Attendre des fiches.** Un passage peut attendre des fiches du workflow (`records`) : celles que ses actions ont créées et celles ajoutées depuis la fiche suivie. On règle leur objet, lesquelles compter (`filter`, un guard), combien doivent remplir un guard (`count` : `all`, `none` ou `at_least`) et le total d'un champ nombre (`total`). « Toutes » n'est pas rempli tant qu'il n'y en a aucune. Une fiche archivée ne compte plus.
- **Sans évènement ni bouton**, un passage qui attend des fiches se fait tout seul dès qu'elles sont prêtes. Le workflow les regarde de nouveau quand l'une d'elles change, ou quand la fiche suivie change ; pas quand change une autre fiche que leur guard lit par un lien.
- **Le compte est le même pour tout le monde.** Une fiche que la personne ne voit pas est comptée sans être nommée, et le total n'est alors pas montré.
- **Forcer** remplace la condition, rien d'autre : les actions se font, tout ou rien, et un bouton réservé à des rôles le reste. L'historique garde la raison et ce qui manquait, sans nommer de fiche.
- **Déplacer vers la nouvelle version** se fait à la main, fiche par fiche. Aucune action n'est lancée, les fiches déjà créées restent reliées, et les étapes passées gardent leurs champs. Ensuite, la fiche suit cette version comme les autres : si son étape avance toute seule et que ses fiches sont déjà prêtes, elle avance aussitôt, et la fenêtre le dit avant.
- **Une étape peut déclencher un évènement de la société**, toujours depuis la fiche suivie, avec l'action `crm:send_event`. Le module du workflow doit déclarer qu'il a besoin de celui de l'évènement. Il part avec le passage : si une autre action échoue, il ne part pas. Personne ne l'écoute : l'action réussit, et l'écran de réglage le signale. À la fin d'un workflow, le CRM ne déclenche rien de lui-même.
- **L'historique relie les deux workflows** : le passage dit ce qu'il a déclenché (`sent_events`), et le départ de l'autre dit quel workflow l'a causé (`by.from`).
- **Un workflow qui se relance lui-même**, seul ou par d'autres (`with`), est arrêté à la quatrième fois (`workflow_loop`), et le dit. Si la chaîne atteint avant 20 réactions, l'action qui déclenche l'évènement échoue (`chain_too_long`), et la fiche le dit aussi.

`<objet>.updated`, dans un départ ou un passage, peut préciser ce qui a changé : `change` (`field`, puis `from` et `to`, facultatifs). « Statut passe de Prospect à Client » ne réagit qu'à ce passage ; sans `from`, « devient Client » ; sans `to`, « n'est plus Prospect » ; sans aucun des deux, tout changement du champ. Dans une liste à plusieurs valeurs, `from` est une valeur qui part et `to` une valeur qui arrive. Les liaisons et les groupes ne se précisent pas, et d'une personne on sait seulement qu'elle change. Un champ attendu ainsi ne se supprime pas (`setting_used`).

- **Ce qui sert à une version encore suivie** ne se supprime pas : champ, objet, liste ou guard.
- **Les évènements** sont traités environ une seconde après l'enregistrement qui les a causés.

### Automatismes

Un automatisme est réglé dans un module, sous « Automatismes ». Il avance tout seul, case après case : chaque case appelle un service.

| Appel | Effet |
|---|---|
| `GET /api/workflows/module-automations` | Tous les automatismes. Ouvert à chaque membre |
| `GET /api/workflows/module-automations/actions` | Ce qu'on peut faire d'un automatisme : créer, modifier, supprimer, et pourquoi pas maintenant |
| `POST /api/workflows/module-automations/{module}` | Créer : `key`, `labels`, `object`, `definition` (`starts`, `boxes`), `places`. Demande le droit `schemas.create_modules`, comme les deux suivants |
| `PUT /api/workflows/module-automations/{module}/{key}` | Modifier : `version`, `labels`, `definition`, `places` (sans lui, les cases restent où elles sont). Refusé (`automation_changed`) si quelqu'un l'a changé depuis |
| `DELETE /api/workflows/module-automations/{module}/{key}` | Le supprimer |
| `GET /api/workflows/automation-services/{module}` | Les services qu'une case peut appeler. Ouvert à chaque membre, comme le suivant |
| `GET /api/workflows/automation-services/{module}/{name}/fields` | Les champs d'un service, avec son contexte en paramètres |
| `GET /api/workflows/automation-runs/{object}/{id}?ended=20` | Ce que les automatismes font et ont fait sur une fiche : ceux en cours, puis les derniers finis, avec chaque passage dans l'ordre. Ouvert à qui voit la fiche |
| `POST /api/workflows/automation-runs/{id}/stop` | Arrêter un automatisme en cours. Réservé à l'administrateur |

- **Un seul moteur** : un automatisme est écrit pour `urban-workflow`, comme un workflow, et ses cases sont contrôlées par le même code que les actions d'une étape.
- **Trois suites par case** : `started` (dès le départ), `succeeded` (réussi) et `failed` (en erreur). Chacune mène à une case au plus. Sans suite, il se termine là.
- **La première case** de la liste est celle par où il commence.
- **Revenir à une case déjà faite** demande `limit` : `max`, le nombre de fois où la flèche est prise au plus (1 à 100), et `exit`, la suite après ce nombre (une case, ou `end`). `exit` ne peut pas ramener au même endroit : un automatisme se termine toujours.
- **Un refus désigne sa case** dans `field`, comme `definition.boxes[1].failed.limit.max`.
- **Un évènement de la société** le démarre comme un workflow : `follows` dit la fiche à prendre, et ses cases lisent la fiche d'origine (`origin.<objet>`) et les champs de l'évènement (`started.<clé>`).
- **Une case peut déclencher un évènement de la société** (`crm:send_event`), toujours depuis la fiche de l'automatisme. Le module de l'automatisme doit avoir besoin de celui de l'évènement. Si rien n'écoute l'évènement, l'écran le signale.
- **Sans départ**, il est permis : il ne partira que si un workflow ou un autre automatisme le lance.
- **Il agit au nom du CRM** : ses cases se font même si la personne à l'origine n'a pas le droit de créer la fiche. L'historique de la fiche créée dit de quel automatisme elle vient.
- **Une case à la fois**, chacune dans sa propre transaction, enregistrée avec la suite qu'elle prend. Un redémarrage reprend où il en était, sans refaire ce qui a réussi. Le même évènement ne le démarre jamais deux fois sur une fiche.
- **Une erreur prend tout de suite le chemin « en erreur »** : c'est le dessin qui dit d'attendre et de recommencer. Sans ce chemin, cette suite s'arrête, les autres vont au bout, et l'automatisme finit « en erreur » (`box_failed`). Ce qui est fait reste fait, et la fiche d'origine n'est jamais touchée par un échec.
- **Un service extérieur** est appelé hors de toute transaction, avec la limite par minute des workflows. Un appel qui échoue n'est pas refait de lui-même. Si le serveur s'arrête pendant l'appel, le résultat est inconnu (`service_result_unknown`) : la case passe « en erreur », et le dit. Si le dessin y revient, le service reçoit la même `Idempotency-Key` tant que la case n'a pas réussi.
- **« Attendre »** (`crm:wait`) pose une ligne dans l'agenda du noyau, sans rien garder ouvert. La date prévue est dans `workflows.passages.due_at` ; la fiche et l'automatisme sont ceux de sa ligne dans `workflows.runs`.
- **« Lancer un automatisme »** (`crm:start_automation`) n'attend pas la fin de celui qu'il lance. La fiche doit être du type sur lequel il porte. Un automatisme lancé par un autre réglage ne se supprime pas.
- **Les boucles** : un automatisme déjà parti 3 fois dans la même suite d'évènements est arrêté, comme un workflow (`automation_loop`), et la fiche dit avec qui il tournait. Une attente d'une minute ou plus commence une nouvelle suite.
- **Un automatisme en cours finit sur sa version**, même s'il est changé ou supprimé. Une fiche archivée l'arrête.
- **Une copie de société** ne reprend ni automatisme en cours, ni attente, ni historique de passage.
- **La place des cases** (`places`) est gardée à part. La changer seule ne fait pas de nouvelle version.
- **Ce qu'il utilise** ne se supprime pas (service, évènement, champ, objet, guard) : le refus dit où.

### Évènements d'une société

Une société crée ses propres évènements, comme « Installation demandée », dans l'écran « Évènements » de « Modules ». Un module l'apporte, mais il appartient à toute l'application, et il n'est lié à aucun type de fiche. Ses champs sont ceux d'une table : même écran, mêmes types, mêmes normes.

| Appel | Effet |
|---|---|
| `GET /api/schemas/events` | Ceux de la société (`own`), puis ceux du CRM (`standard`), avec ce qui déclenche (`sent_by`) et ce qui écoute (`heard_by`). Ouvert à chaque membre |
| `POST /api/schemas/events` | En créer un : `module`, `workflow` (facultatif, la clé d'un workflow du module), `key`, `labels`. Dans une copie, avec le droit `schemas.create_modules`, comme les deux suivants. Clé déjà prise : `event_key_taken`, avec le module. Workflow absent du module : `unknown_workflow` |
| `PUT /api/schemas/events/{id}` | Changer ses noms. Ni la clé ni le module ne changent |
| `DELETE /api/schemas/events/{id}` | Le supprimer. Refusé (`setting_used`) tant que quelque chose s'en sert, même une ancienne version d'un workflow encore suivie |

- **Sa clé dit d'où il vient** : `<module>.<évènement>`, ou `<module>.<workflow>.<évènement>` s'il est prévu pour un workflow. On envoie dans `key` la dernière partie, le serveur ajoute le reste. Deux modules peuvent donc avoir chacun leur `standby`. L'évènement d'un formulaire public suit la même règle. Ceux créés avant gardent leur clé, sans préfixe.
- **Ses champs** passent par `/api/schemas/{schema_id}/fields`. En rendre un obligatoire est refusé (`event_not_filled`) avec la liste de ce qui ne le remplit pas, sauf avec `confirmed: true`.
- **Pour en déclencher un**, un module du programme appelle `crm_schemas::send` : les valeurs sont vérifiées, puis l'évènement `event.<clé>` est écrit avec elles, le module d'origine, la personne, et la fiche s'il y en a une. Ce module déclare dans `uses` ce qui le déclenche (`event.sent`) ou l'écoute (`event.heard`).
- **Le journal garde les valeurs telles quelles**, avec les noms du jour, même si l'évènement est supprimé ensuite.

- **Un workflow l'écoute** : il démarre, ou fait avancer la fiche d'où l'évènement est parti. Il en déclenche avec une action.
- **La fiche suivie** : parti d'une fiche du type suivi, l'évènement démarre pour elle, sans réglage. Pour les autres types, `follows` dit dans le départ le lien à prendre : `{"contact": "record.extended.main_account"}`. Un lien qui peut mener à plusieurs fiches est refusé (`follows_several`), avec ceux qui mènent à une seule.
- **Qui peut le déclencher** (`roles`) : sans rôle, ceux qui peuvent modifier la fiche ; avec des rôles, eux seuls, même s'ils ne peuvent pas la modifier. Un administrateur peut toujours. Cela vaut pour les personnes, l'API et les agents. Un automatisme, une date ou un webhook n'a besoin d'aucun rôle.
- **Si le workflow refuserait**, rien ne part : avant d'envoyer, le serveur demande à ce qui écoute (`events::check_sending`), et la personne lit pourquoi (`condition_unmet`).
- **Ce qu'on sait du clic reste connu** jusqu'à la fin : la fiche d'origine et les champs de l'évènement qui a démarré le workflow, dans les guards, les textes, les copies et les dates. Un évènement suivant fait avancer la fiche, sans remplacer ces valeurs. Le workflow ne garde que l'identifiant de l'évènement (`event_id`) : les valeurs sont lues dans le journal.
- **Quand rien ne démarre**, l'historique de la fiche d'origine dit pourquoi, sans nommer d'autre fiche. Sans fiche d'origine, le journal le dit.

### Boutons

Un bouton est un widget : il déclenche un évènement de la société depuis une fiche. Ceux des étapes de workflow, d'avant, marchent encore. Leur réglage commun est un seul composant (`web/src/modules/buttons/ButtonRules.tsx`), comme leur fenêtre (`PressDialog.tsx`) et le contrôle du serveur (`check_press`, dans `crates/modules/filling/src/buttons.rs`).

- **Confirmation** : `confirm`, éteinte au départ, et `question`, un texte composé lu avec les droits de la personne.
- **Qui peut cliquer** : pour le widget, ceux qui peuvent déclencher son évènement ; pour une étape, les `roles` du bouton. Il faut toujours pouvoir voir la fiche. Les autres ne voient pas le bouton, et le serveur refuse (`role_not_allowed`).
- **Un rôle utilisé** par un évènement, un widget placé ou un bouton ne se supprime pas (`setting_used`, avec ce qui l'utilise). Les rôles suivent les versions des réglages, comme les boutons. Si un rôle manque quand même à l'arrivée, le bouton reste fermé à tous sauf aux administrateurs, et son réglage le signale.

Le widget « Bouton » a dans sa `definition` un `button` : `event` (`m_installation.event:installation.installation_requested`), `values` par champ de l'évènement (`constant`, `copy`, `text` ou `ask`), `guard` et `otherwise`, `confirm`, `question`.

| Appel | Effet |
|---|---|
| `GET /api/widgets/sources?object=&event=` | Ce que les champs de cet évènement peuvent copier de ce type de fiche |
| `POST /api/widgets/screens/{écran}/press/{clé}?record=` | Cliquer : `id`, choisi par le navigateur, et `values` pour les champs demandés. Le même `id` deux fois ne déclenche qu'une fois |

- **Il ne change rien sur la fiche** : il écrit l'évènement, avec la fiche et la personne. Le reste est fait par ce qui l'écoute.
- **Tout est revu au clic** : le droit, le guard, les valeurs. Si une valeur ne convient pas, rien ne part.
- **Un champ de type lien** ne peut qu'être demandé à la personne.
- **Un champ obligatoire sans valeur est demandé tout seul** : rien n'est réglé pour lui, ou ce qu'il copie est vide sur cette fiche.

Ce qui se règle à l'endroit où un widget est placé, dans cet ordre :

- **Qui le voit** (`roles`) : sans rôle, tout le monde. Pas pour un bouton, qui suit son évènement. Cacher un widget ne protège pas ses données.
- **Visible** : `awaited`, pour un bouton, ne le montre que si une étape de la fiche attend son évènement, ou si un workflow démarrerait avec. Si rien n'écoute l'évènement, il se voit toujours. Coché pour un nouveau bouton, pas pour ceux d'avant. `guard` : si la fiche le remplit.
- **Grisé**, seulement pour ce qui se clique : le bouton par son `guard`, et le bouton d'ajout d'une liste par `add_guard`, avec sa phrase (`add_otherwise`).

### Évènements à une date

Un évènement d'une société peut partir à une date de ses fiches : « 30 jours avant Date de fin, à 08:00 ». La règle se fait dans la page de l'évènement, sous « Ce qui le déclenche ».

| Appel | Effet |
|---|---|
| `GET /api/agenda/rules` | Toutes les règles. Ouvert à chaque membre |
| `GET /api/agenda/events/{clé}/objects` | Ce qu'une règle de cet évènement peut utiliser : les objets à portée de son module, leurs champs date, les comptes dont prendre le fuseau, et ce qui convient à chaque champ de l'évènement |
| `POST /api/agenda/events/{clé}/rules` | En créer une : `object`, `field`, `amount`, `unit` (`day`, `week`, `month`), `side` (`before`, `after`), `at` (`08:00`), `timezone`, `guard`, `when_past` (`nothing`, `send`), `values`. Demande le droit `schemas.create_modules`, dans une copie, comme les deux suivants |
| `PUT /api/agenda/rules/{id}` | La modifier : `version`, `rule`. Refusé (`date_rule_changed`) si quelqu'un l'a changée depuis |
| `DELETE /api/agenda/rules/{id}` | La supprimer, avec ses départs |
| `GET /api/agenda/rules/{id}/departures` | Ses prochains départs, puis ceux qui n'auront pas lieu, avec la raison. 25 à la fois (`offset`). Seulement les fiches que la personne voit |

- **Rien ne parcourt les fiches à la recherche de dates** : chaque départ prévu est une ligne de `kernel.reminders`, une au plus par règle et par fiche. Un évènement d'une fiche ne recalcule qu'elle. Quand une règle est créée ou change, les fiches qui existent déjà sont regardées une fois, en tâche de fond, par lots de 200 ; `agenda.fills` retient où elle en est.
- **Au moment du départ**, la fiche, la condition « Seulement si » et les valeurs sont relues. L'évènement est écrit et la ligne retirée ensemble.
- **Une date déjà passée** ne déclenche rien. Avec `when_past: "send"`, l'évènement part tout de suite, mais seulement pour une date que quelqu'un vient de saisir : ni une nouvelle règle, ni une copie, ni une fiche restaurée n'envoie rien pour les dates du passé.
- **Le fuseau** est celui de l'entreprise, ou celui d'un compte : la fiche elle-même, ou celui où mène un de ses liens. Il vient du pays et du code postal de son adresse principale, pour la France et ses territoires seulement (`crm_kernel::timezone`). Sinon, celui de l'entreprise. L'heure est celle des horloges : une heure qui n'existe pas devient la première qui existe, une heure qui revient deux fois est la première.
- **Pendant l'application d'une version des réglages**, ces départs attendent. Une copie ne reçoit pas ceux de sa production : elle calcule ceux de ses propres fiches.

### Formulaires publics

Un formulaire que n'importe qui remplit, sans compte, par un lien, un QR code ou dans une page du site de la société. Il se règle dans « Modules », sous « Formulaires publics ». Il crée une fiche ou complète celle qui existe, puis déclenche son évènement, « Formulaire « Contact » déposé ». **Il ne fait rien d'autre** : changer un statut ou créer une autre fiche est le travail des automatismes et des workflows qui écoutent cet évènement.

| Appel | Effet |
|---|---|
| `GET /api/public_forms/forms` | Tous les formulaires, avec ce qui écoute leur évènement (`heard_by`), ce qui manque à une nouvelle fiche (`lacks`) et leurs `actions` |
| `GET /api/public_forms/modules/{module}/objects` | Les objets à portée du module, avec les champs qu'on peut demander et leurs règles de doublon exactes |
| `POST /api/public_forms/forms` | En créer un : `module`, `key`, `form`. Demande le droit `schemas.create_modules`, dans une copie, comme les deux suivants. Il est créé fermé |
| `PUT /api/public_forms/forms/{id}` | Le modifier : `version`, `form`. Refusé (`public_form_changed`) si quelqu'un l'a changé depuis |
| `DELETE /api/public_forms/forms/{id}` | Le supprimer, avec son évènement. Refusé (`setting_used`) si quelque chose l'écoute |
| `PUT /api/public_forms/forms/{id}/opening` et `/sites` | L'ouvrir ou le fermer, et choisir les sites qui l'affichent. Propre à chaque environnement, réservé aux administrateurs, sans lot |
| `GET /api/public_forms/forms/{id}/address`, `/preview`, `/deposits` | Son adresse ici, son aperçu, et ce qui est arrivé |
| `GET` et `POST /api/incoming/public_forms/{adresse}` | Ce que la page d'un visiteur lit et envoie. Sans connexion |

- **Retrouver** : par une règle de doublon exacte. Sans règle, chaque envoi crée une fiche. Une fiche retrouvée n'a que ses champs vides remplis (`crm_transactions::complete`) : rien n'est jamais remplacé, ni par une réponse, ni par une valeur remplie d'office. Une fiche archivée n'est pas touchée : une nouvelle est créée, et c'est signalé. Si plusieurs fiches répondent, l'envoi attend dans « Ce qui est arrivé » : par exemple, le nom en trouve une et l'e-mail une autre.
- **Les tables liées** : un formulaire demande aussi leurs champs, pour une ligne au plus de chacune (`emails.value`, `visits.extended.city`), et se sert de leurs règles (`emails.<clé de la règle>`). Une nouvelle fiche est créée avec ses lignes, en une seule fois. Une fiche retrouvée reçoit la ligne qu'elle n'a pas ; un e-mail ou un téléphone déjà là n'est pas ajouté. Sans type demandé, la ligne a le premier de la liste. Le code : `crates/modules/transactions/src/rows.rs`.
- **Un envoi est un message reçu**, comme ceux des services webhook : il est gardé, rangé ensuite, mis en attente s'il ne peut pas l'être, puis corrigé et rejoué. Un lot ouvert ne l'arrête pas.
- **Le visiteur n'apprend rien** : la réponse part avant qu'une fiche soit cherchée. Elle est la même, aussi vite, que la fiche existe ou non. Les liens, les champs masqués, calculés et automatiques ne se demandent pas.
- **Les robots** : une case invisible, un sceau qui dit quand la page a été ouverte, et des limites par adresse et par formulaire. Un robot reçoit le même merci, et rien n'est gardé, sauf un compte.
- **La page** (`web/public-form.html`, servie à `/f/{adresse}`) ne charge pas le CRM et n'envoie aucune session. Elle a ses propres en-têtes : `frame-ancestors` ne cite que les sites choisis, et seulement pour elle. Une copie a sa propre adresse.
- **L'accord** est gardé avec son texte, sa date et la version du formulaire. Après la durée de conservation des messages, les réponses sont effacées, et cette preuve reste. Anonymiser une personne vide ses envois. Après une fusion, les envois mènent à la fiche gardée.

### Services webhook

Un service webhook reçoit les données d'un autre logiciel. Un administrateur le déclare dans « Réglages », « Services webhook » : son nom, son contrat, les méthodes que les modules peuvent utiliser, ce qui est personnel (RGPD), et comment vérifier l'expéditeur. Il donne ensuite à l'autre logiciel l'adresse où envoyer ses messages. Chaque message reçu devient un évènement.

| Appel | Effet |
|---|---|
| `GET /api/webhooks` | Les services, et les fichiers de l'espace « Contrats entrants » |
| `POST /api/webhooks/read` | Lit le contrat publié à une adresse. N'enregistre rien : rend les fichiers lus, à renvoyer en enregistrant |
| `POST /api/webhooks/contracts`, `GET …/{id}`, `DELETE …/{id}` | Les fichiers de l'espace. Un fichier utilisé ne se supprime pas (`contract_used`) |
| `POST /api/webhooks/services`, `GET …/{id}`, `PUT …/{id}`, `DELETE …/{id}` | Un service, avec ce que dit son contrat |
| `POST /api/webhooks/services/{id}/versions/compare` | Ce qu'un contrat changerait par rapport à la version la plus récente, sans rien enregistrer |
| `POST /api/webhooks/services/{id}/versions`, `DELETE …/versions/{nom}` | Ajoute une version du contrat, avec les réglages de la précédente, ou en supprime une. Donnez la `version` lue du service |
| `POST /api/webhooks/services/{id}/versions/{nom}/methods` | Copie le réglage d'une méthode de la version d'avant (`from`) vers une méthode de celle-ci (`to`) |
| `POST /api/webhooks/services/{id}/identifier` | Essaie un calcul d'identifiant sur le dernier message reçu de la méthode, sans rien enregistrer |
| `GET /api/webhooks/services/{id}/receiver` | L'adresse du service dans cet environnement, la date de son secret, et les messages refusés : combien, quand, pourquoi |
| `PUT /api/webhooks/services/{id}/secret` | Donne ou remplace le secret, ou la clé. Il ne se relit jamais |
| `POST /api/incoming/webhooks/{adresse}` | Pour l'autre logiciel, sans connexion au CRM : envoie un message. Rend l'id de l'évènement (`event_id`) |
| `PUT /api/webhooks/retention` | La durée maximale de conservation des messages, pour toute l'entreprise (`max_days`, `null` pour aucune). Si des services la dépassent, refusé (`retention_above`) avec leurs noms, jusqu'à `confirmed: true` : leur durée est alors ramenée au maximum |
| `GET /api/webhooks/exposed` | Pour qui crée des modules (`schemas.create_modules`) : les méthodes exposées seulement, et leurs modèles |
| `POST /api/webhooks/recognise` | Les services qui ont déjà ce contrat, ou une autre version, et ce qui peut en être copié. N'enregistre rien |
| `POST /api/webhooks/copies` | Crée un service avec les réglages d'un autre (`from`), pour son propre expéditeur (`sender`) |
| `GET /api/webhooks/waiting`, `POST …/services/{id}/transactions` | Pour qui crée des modules : les transactions qui restent à copier, et leur copie |

Les autres appels demandent d'être administrateur. Un service est un réglage : il se change dans un lot, et part en production avec lui. Son adresse et son secret n'en sont pas : chaque environnement a les siens, même quand ses réglages sont verrouillés. Ils ne sont ni dans git, ni dans une copie.

- **Un contrat est du OpenAPI 3.1**, en JSON ou en YAML. Seule sa section `webhooks` est lue. Une méthode est un webhook ; si elle a plusieurs opérations, seule la première compte, `post` d'abord. Seul le JSON est décrit.
- **Le CRM garde sa copie**, avec les fichiers vers lesquels le contrat renvoie. Un contrat qui change ailleurs ne change rien ici, jusqu'à ce que quelqu'un le relise et enregistre. L'écran nomme alors ce que le nouveau contrat n'a plus.
- **Un contrat n'est pas de confiance** (`document.rs`, `reading.rs`) : 1 Mio et 20 fichiers au plus, 64 niveaux, 200 000 valeurs une fois les répétitions du YAML écrites, 20 secondes pour tout lire. Le serveur ne lit que des adresses publiques en `https`, suit 5 redirections, et contrôle chacune.
- **Un modèle est décrit une seule fois** (`contract.rs`), même s'il se contient lui-même. Sa clé est sa place dans le contrat (`#/components/schemas/Client`).
- **Les marques RGPD sont à côté du contrat**, jamais dedans, par modèle : elles valent pour toutes les méthodes qui l'utilisent. Un modèle marqué sans propriété est traité comme entièrement personnel.
- **Un service a une ou deux versions de son contrat** (voir « Deux versions d'un contrat »). `GET` et `PUT` sur un service en concernent une : la plus récente, sauf si `version` (`GET`) ou `contract_version` (`PUT`) en nomme une autre.
- **Ce qui utilise un service** le dit dans `Module::uses`, pour un réglage de type `webhook_service` dont la clé est l'id. Il ne peut alors pas être supprimé.

**Recevoir un message** (`receiving.rs`)

| Réponse | Quand |
|---|---|
| 200 | Le message est gardé, même s'il n'est pas conforme au contrat : il est alors en erreur dans le journal |
| 401 | L'adresse, la signature ou la clé ne va pas. La réponse est la même dans tous les cas, et part après le même temps |
| 400 `message_unreadable` | Ce n'est pas un objet JSON, ou il dépasse 64 niveaux ou 200 000 valeurs |
| 413 `message_too_large` | Plus de 1 Mio |
| 422 `method_not_exposed` | Le contrat a cette méthode, mais personne ne l'a exposée |
| 408, 429, 503 | Le message met plus de 10 secondes à arriver ; trop de messages ou de refus ; le CRM ne peut rien garder pour l'instant (mise en production en cours). À renvoyer, après `Retry-After` s'il est là |

- **L'expéditeur se prouve** (`proof.rs`) par une signature HMAC (SHA-256, SHA-512 ou SHA-1, en hexadécimal ou en base64) ou par une clé d'API dans un en-tête. La signature se calcule sur les octets reçus : le corps seul, ou l'horodatage, un séparateur, puis le corps. L'horodatage est en secondes, en millisecondes ou en RFC 3339, à 5 minutes près. Le secret a 16 caractères au minimum. Il sert à une seule de ces deux preuves : en changer demande un nouveau secret.
- **Un expéditeur ne ralentit pas les autres** (`gate.rs`) : 2 messages à la fois par service, 3 par entreprise, et 1 200 par minute et par service. Après 10 refus de suite à une même adresse, depuis un même endroit du réseau, il faut attendre de 1 à 60 secondes. Ces limites sont dans la mémoire de chaque programme. Derrière un proxy, réglez `CRM_CLIENT_ADDRESS_HEADER` : sinon, tous les expéditeurs comptent comme un seul endroit.
- **Le CRM ajoute à la racine du message** `_event_id`, `_integrated_at`, `_sender`, `_contract_id`, `_contract_version`, `_method` et `_source`. Ce que l'expéditeur a écrit sous ces noms est remplacé. `_external_id` et `_external_id_full` viennent juste après, si un identifiant est réglé.
- **Ce qui est vérifié** (`contract/check.rs`) : la présence des champs obligatoires et le type des valeurs. Un champ en trop n'est pas une erreur. Les formats, les valeurs permises et les limites ne sont pas vérifiés.
- **Un identifiant ne sert qu'une fois** : ceux d'un service supprimé, et les anciens expéditeurs, restent dans `webhooks.former_keys`.
- **Le contenu est à part** (`kernel.incoming`) : il peut être effacé sans toucher à l'évènement. Il n'est montré qu'aux administrateurs.
- **Rien de ce qui réagit au CRM** (workflows, automatismes, règles de date) n'est averti d'un message reçu : la base ne le donne à aucun `Listener`. Ce qui le range dans des tables est une transaction.

**Deux versions d'un contrat** (`versions.rs`, `changing.rs`, et `contract/compare.rs` dans `crates/openapi`)

Quand l'autre logiciel change de contrat, le service accepte l'ancien et le nouveau, à la même adresse et avec le même secret. Personne n'a à basculer au bon moment.

- **Chaque version a ses réglages** (`webhooks.versions`) : contrat, méthodes exposées, marques RGPD, identifiants et transactions. La nouvelle reçoit une copie de ceux de la précédente, pour les méthodes que les deux ont. Ensuite, changer l'une ne change pas l'autre. Une méthode qui a changé de nom n'est pas devinée : une personne dit où copier son réglage.
- **Ajouter et supprimer une version** se fait dans un lot, et part en production avec lui. Il y en a deux au plus (`webhook_versions_full`), et la dernière ne se supprime pas (`webhook_last_version`). Un numéro (`v1`, `v2`…) ne sert qu'une fois. Un module qui règle quelque chose par version le copie et l'enlève par `VersionUses`.
- **Reconnaître la version d'un message**, dans cet ordre : le message l'annonce, dans le champ ou l'en-tête réglé (`v2`, ou l'`info.version` du contrat) ; il ne respecte qu'un des contrats ; un seul contrat décrit tous ses champs ; le réglage « Si la version est inconnue » (`unknown_version`). Le journal dit comment elle a été trouvée (`version_from`).
- **Toujours en erreur**, quel que soit ce réglage : une version annoncée que personne ne connaît (`version_unknown`), un message qui ne respecte aucun des contrats (`off_versions`, avec ce qui ne va pas pour chacun).
- **Une version supprimée reste reconnue** : la dernière supprimée est gardée, marquée `removed`, avec son contrat. Ses messages sont en erreur (`version_removed`), au lieu de passer pour ceux de l'autre version et de perdre des champs.
- **Rejouer un message** garde sa version, sauf si c'est le réglage qui l'avait choisie : celui du moment s'applique alors.
- **Les dates et les nombres de messages** de l'écran sont ceux de la production, même vus d'une copie (`crm_kernel::read_production`).

**Un contrat déjà importé** (`copying.rs`, dans `crates/modules/webhooks` et `crates/modules/transactions`)

- **Reconnu** : le même contenu, quels que soient les espaces et l'ordre. Une autre version du même contrat a la même adresse, ou le même titre. Rien n'est copié sans qu'une personne le demande.
- **Copié** : méthodes, marques RGPD, identifiants, réception, conservation et transactions. **Jamais** : expéditeur, secret ou clé, adresse, messages. Ensuite, changer un service ne change pas l'autre.
- **Les transactions** demandent le droit `schemas.create_modules`. Sinon, ou si la personne les laisse, `transactions_from` dit d'où les copier plus tard.
- **Les deux services écrivent dans les mêmes tables** : une clé sans `_sender` mélange leurs fiches. La copie le dit avant d'enregistrer (`webhook_sender_missing`) et propose d'ajouter un champ « Expéditeur ». Le service d'origine garde ses clés : à compléter à la main.
- **Depuis une autre version**, les transactions copiées sont à revoir, par rapport au contrat d'origine (`copied_contract`).

**L'identifiant de la donnée** (`identifiers.rs` dans le noyau et dans le module)

`_external_id` dit de quoi parle un message : la commande C-1042. Deux messages sur la même commande ont le même, et sont gardés tous les deux. Le calcul est une expression JSLT, réglée par méthode exposée avec le service. Sans réglage, le message n'a pas d'identifiant, et ce n'est pas une erreur.

- **L'expéditeur n'attend pas ce calcul** : le message est gardé, puis le CRM calcule l'identifiant dans la seconde qui suit, sans transaction ouverte. `kernel.incoming.identify_at` dit qu'il reste à faire : ce qui utilise un message attend qu'il soit vide. Si c'est le CRM qui ne peut pas exécuter le script (trop de scripts, machine occupée), le message n'est pas en erreur : le calcul est refait, de moins en moins souvent, aussi longtemps qu'il le faut.
- **Ce que le script rend** : un texte, un nombre ou un booléen, gardé à l'identique. Un nombre entier garde tous ses chiffres, un nombre à virgule les 15 premiers : le moteur n'en garde pas plus. Une liste de valeurs simples les réunit avec `/` : dans chaque valeur, `~` devient `~0` et `/` devient `~1`. Ainsi `A` et `BC` donnent `A/BC`, jamais confondu avec `AB/C`. Vide, objet, plus de 200 caractères : le message est gardé en erreur, avec cette raison.
- **« Raccourcir »** garde les 16 premiers caractères du SHA-256, en hexadécimal. L'original, de 2 000 caractères au plus, reste dans `_external_id_full`. Si un même expéditeur envoie deux originaux différents qui donnent la même empreinte, le second message est en erreur et n'a pas d'`_external_id` : rien n'est remplacé.
- **Toujours le même** : une expression qui lit l'heure, le hasard, `_event_id` ou `_integrated_at` est refusée à l'enregistrement. Une expression mal écrite l'est aussi, avec la ligne et la colonne.
- **RGPD** : si l'expression lit une propriété marquée, les deux champs sont personnels aussi (`personal`), même raccourcis : l'empreinte d'une adresse e-mail désigne encore quelqu'un. C'est recalculé à chaque enregistrement du service. En cas de doute (`$..email`, champ absent du contrat), ils sont personnels. Chaque message garde le calcul du jour de sa réception dans `kernel.incoming.identifying`.
- **Changer le calcul** ne touche pas aux identifiants des messages déjà reçus. L'écran prévient avant d'enregistrer que les nouvelles fiches ne retrouveront plus les anciennes.

**La conservation des messages** (`retention.rs` dans le noyau et dans le module, `contract/personal.rs` dans `crates/openapi`)

Un message qui contient des données personnelles n'est pas gardé pour toujours. À une date, le CRM l'anonymise ou l'efface.

- **Un message est « RGPD »** si sa méthode utilise un modèle marqué, ou s'il contient un champ que le contrat ne décrit pas. Les champs du CRM et celui de la méthode ne comptent pas. Un message dont la méthode, la version ou le service est inconnu l'est en entier.
- **Le réglage est sur chaque service** (`retention: { days, action }`) : 90 jours et « Anonymiser » par défaut. Il y a toujours une fin : 0 ou vide est refusé (`retention_days`). L'entreprise peut fixer un maximum (`webhooks.limits`) ; sans lui, le logiciel n'accepte que 36 500 jours au plus.
- **La date est celle de la réception, plus la durée.** Elle est dans `kernel.incoming_retention`, avec les propriétés concernées, puis ce qui a été fait et quand. `kernel.events` et `kernel.tracking` ne sont jamais modifiés.
- **Anonymiser** vide les propriétés marquées, à chaque ligne d'une liste, et retire ce que le contrat ne décrit pas. Le reste se lit toujours. **Effacer** retire tout le contenu. Dans les deux cas, les textes d'erreur et les avertissements partent aussi, et `_external_id` s'il est personnel. La ligne du journal reste, et les fiches créées par le message ne changent pas.
- **Un message ainsi traité n'est plus rejoué** (`message_anonymised`, `message_erased`). S'il était en erreur, il est abandonné, et les suivants passent. Le journal prévient 7 jours avant.
- **Le travail se fait en tâche de fond**, par lots de 50, société par société. Il reprend où il en était après un arrêt.
- **Un réglage qui change recalcule les messages déjà reçus** : durée, action, marques, contrat. `kernel.incoming.retention_rule` retient avec quel réglage chacun a été jugé. En production, `PUT` est refusé (`retention_confirm`) avec le nombre de messages concernés et de ceux traités tout de suite, jusqu'à `confirmed: true`. Pour un lot, ces nombres sont sur la page de mise en production (`messages`). Dans une copie, rien n'est demandé : ses propres messages sont recalculés à la fin du lot.
- **Une personne anonymisée à la demande** suit le même chemin, tout de suite : `kernel.empty_message` est la seule façon de vider un message. S'y ajoute tout ce qui parle d'elle. Ces messages sont alors « anonymisés », comme à leur date.
- **Une marque de plus** vide aussi les messages déjà anonymisés. Rien ne rend ce qui a été vidé, sauf une sauvegarde remise.
- **Une sauvegarde remise** est nettoyée avant que quiconque y entre (`events::clean`). Les fichiers de sauvegarde, eux, gardent les données jusqu'à leur suppression.
- **Une nouvelle version d'un contrat** reprend les marques de la précédente. L'écran signale les propriétés nouvelles, à relire.

### Transactions

Une transaction range les messages d'une méthode dans les tables d'un module. Elle se règle dans « Modules », sous « Quand un évènement arrive ». C'est une suite d'étapes : chacune écrit dans un objet du module, ou dans une table liée à l'un d'eux, ce que rend son script JSLT. Elle peut aussi écrire dans les comptes et les contacts.

| Appel | Effet |
|---|---|
| `GET /api/transactions` | Celles de tous les modules, avec le nom de leur service, et `exposed` : sa méthode est-elle toujours exposée ? |
| `POST /api/transactions/{module}` | En crée une, pour une méthode exposée d'un service (`service_id`, `contract_version`, `method`, `steps`) |
| `PUT /api/transactions/{module}/{id}` | Change ses étapes. Donnez la `version` lue : si quelqu'un l'a changée depuis, c'est refusé (`transaction_changed`) |
| `DELETE /api/transactions/{module}/{id}` | La supprime. Les messages suivants restent dans le journal |
| `GET /api/transactions/to-review` | Celles copiées pour une nouvelle version d'un contrat : prête, à revoir ou à vérifier, avec l'étape, la ligne et le champ |
| `POST /api/transactions/{module}/{id}/checked` | Quelqu'un a vérifié une copie : elle convient |
| `POST /api/transactions/{module}/trial` | Essaie des étapes, enregistrées ou non, sur un message (`message`, le texte JSON). Rend `error`, `warnings`, et les fiches touchées (`rows`), avant et après |

Les lire demande d'être membre. Les changer demande `schemas.create_modules`, hors production. Une transaction est un réglage : elle est dans git, part avec son module, et n'est pas lue quand celui-ci est archivé.

- **Ce que lit un script** : le message dans `$.event`, et ce qu'ont rendu les étapes d'avant dans `$.step_1`, `$.step_2`…, avec l'`id` de chaque fiche, trouvée ou créée.
- **Ce qu'il rend** : une fiche, ou une liste de fiches. Un champ absent garde sa valeur, `null` la vide. Un champ écrit comme un simple chemin (`$.event.note`), que le message n'a pas, est absent lui aussi : un envoi incomplet n'efface rien. Un calcul qui donne `null`, lui, vide le champ. JSLT ne fait pas la différence : `Runner::rows` s'en charge, pour les transactions seulement. Pour créer une fiche d'un objet, il faut lui donner un nom (`name`).
- **Ce qu'il vérifie** : `warn(valeur, condition, message)` avertit sans rien arrêter, `ensure(valeur, condition, message)` arrête tout. Les deux rendent la valeur, et un champ absent du message reste absent. `require` et `requirethat` viennent du moteur, et arrêtent tout aussi. Pour le moteur, `<` et `>` ne comparent que des nombres : deux dates se comparent avec `datediff`. Une erreur n'enregistre rien (`StepFailure::Check`) ; les avertissements restent avec le message (`kernel.incoming.warnings`) et se filtrent dans le journal (`warned`). Chacun dit son étape, et l'élément de la liste qu'il concerne. Un texte est coupé après 300 caractères, et un message garde 100 avertissements : l'écran dit ce qui manque. Ces textes peuvent citer le message : ils sont effacés avec lui, par la base elle-même.
- **L'action** : créer ou modifier, seulement créer, seulement modifier, ou supprimer. La clé (un ou plusieurs champs) dit de quelle fiche il s'agit. Si elle en trouve plusieurs, ou une fiche archivée, c'est une erreur.
- **Les lignes d'une table liée** vont à la fiche de la dernière étape d'avant sur son objet. Leur clé se cherche dans cette fiche seulement.
- **Supprimer** : une fiche est archivée, comme à l'écran, et peut être restaurée. Une ligne d'une table liée est vraiment supprimée, et l'historique garde son contenu. Rien à supprimer, ou déjà archivé : il ne se passe rien. Les étapes suivantes voient ce qui a disparu.
- **Une ligne qui manque** (`missing`, sur une étape qui vise une table liée) est gardée, ou supprimée avec `delete`. Seules les lignes de la fiche reçue sont regardées. Une liste vide supprime tout. Une liste **absente**, ou `null`, ne supprime rien : JSLT rend `[]` dans les deux cas, donc le CRM regarde dans le message les listes que le script parcourt (`crm_scripts::Rows`). Dans le doute, il ne supprime rien.
- **Une méthode d'une version a une seule transaction**, tous modules compris : un message est fait, ou ne l'est pas.
- **Comme à l'écran** : mêmes normes, mêmes listes, mêmes évènements, même historique. L'auteur est l'expéditeur du service (`sender:<expéditeur>`), et chaque évènement a le message pour cause.
- **Rien n'est supprimé en silence** : une table, un champ, un service ou une méthode qu'une transaction utilise reste tant qu'elle s'en sert (`Module::uses`, `webhook_method_used`). Les champs cités par un script comptent aussi.
- **Une transaction copiée pour une nouvelle version** est relue sans être exécutée (`review.rs`, `crm_scripts::Places`). Elle est « à revoir » si son script lit un champ retiré, tant qu'il le lit, ou un champ dont le type a changé. Elle est « à vérifier » si le CRM ne peut pas savoir ce qu'il lit. Une méthode identique donne une transaction prête. Un lot ne se termine pas tant qu'il en reste une « à revoir » (`transactions_to_review`, par `Module::check_closing`).
- **Les comptes et les contacts** (`base.rs`) sont proposés si le module dit qu'il en a besoin (`needs` : `base`), avec leurs adresses, e-mails, téléphones et liens, chacun dans une étape. Ils passent par les mêmes fonctions que les écrans.
- **Sans clé**, les règles de doublons retrouvent la fiche, pour un compte, un contact ou un objet de l'entreprise : celles de son objet, et celles des tables liées que les étapes suivantes remplissent. Un contact est ainsi retrouvé par son e-mail, même si l'étape de ses e-mails vient après : le CRM lit d'avance ce qu'elle donnera. Il faut au moins une de ces règles. Cela vaut pour une étape qui rend une fiche, pas une liste.
- **20 étapes au plus**, et 1 000 fiches par étape.

**Faire un message** (`processing.rs` dans le noyau, `playing.rs` dans le module)

- **Aucun script ne tourne dans une transaction de la base.** Les scripts passent d'abord, l'un après l'autre : l'identifiant d'une fiche à créer est choisi à ce moment-là, et l'étape suivante le lit déjà. Puis tout s'écrit en une seule transaction, qui vérifie que chaque clé trouve toujours la même chose. Sinon, tout est refait.
- **Deux messages sur la même clé** ne font jamais deux fiches : l'écriture tient un verrou par table, pris toujours dans le même ordre.
- **Dans l'ordre d'arrivée**, un message à la fois par entreprise, quel que soit le nombre de programmes. `kernel.incoming.process_at` dit qu'un message reste à faire, `processed_at` qu'il l'est.
- **Une erreur ne se répare pas seule** : le message est tout de suite en erreur, avec l'étape, l'élément de la liste et la raison (`IncomingError::Step`). Ceux qui parlent de la même fiche attendent derrière lui, les autres passent (voir « Un blocage »). Si c'est le CRM qui ne peut pas, le message attend et est repris de moins en moins souvent, et les suivants de sa file avec lui.
- **Pendant l'application d'une version des réglages**, rien n'est fait : les messages attendent la fin. Un lot ouvert n'arrête rien.
- **`play` rend la transaction encore ouverte**, avec ce qu'elle a fait : on l'enregistre, ou on la laisse tomber pour un essai.

**Un blocage** (`queues.rs`, `replaying.rs` et `blockages.rs` dans le noyau)

- **Une file** réunit les messages du même expéditeur, sur le même objet (celui de la première étape) et avec le même `_external_id`, quelles que soient leur méthode et la version du contrat. Le premier en erreur retient les suivants, dans leur ordre d'arrivée. Sans identifiant, un message n'attend personne et ne bloque personne : l'écran de la transaction le rappelle.
- **L'objet n'est pas gardé avec le message** : chaque module dit ce que ses réglages du moment attendent (`Module::all_expected`). Une transaction supprimée ne retient donc plus personne.
- **Rejouer** reprend un message en erreur comme s'il arrivait : il est comparé de nouveau au contrat (`Module::check_again`), son identifiant est calculé s'il manque ou si son calcul a changé, puis la transaction **du moment** est jouée. Il reste en erreur, et bloquant, jusque-là (`kernel.incoming.replay_at`). S'il échoue encore, il garde la nouvelle raison. S'il réussit, ceux qui attendaient suivent, dans l'ordre.
- **Abandonner** : il ne sera jamais traité, et les suivants passent. Il reste dans le journal, avec son erreur et le nom de qui l'a fait. Un message en erreur dont le contenu est effacé est abandonné de fait.
- **Un message déjà traité n'est jamais rejoué.** Si un plus récent de la même fiche est déjà traité (`overtaken`), l'écran demande confirmation : rejouer l'ancien remettrait ses valeurs.
- **Ce qu'on peut faire** vient du serveur (`BlockageAction`) : « Rejouer », « Rejouer la sélection », « Abandonner ». Un message en train d'être rejoué les refuse (`message_replaying`). Un changement de réglages ne refuse rien et n'attend rien ; seule l'application d'une version fait attendre le rejeu.
- L'écran est dans « Réglages › Évènements › Blocages », pour les administrateurs.

**Essayer avec un message** (`trial.rs`)

- **Le même chemin qu'un vrai message** : taille, contrat, méthode, champs du CRM, identifiant (`crm_webhooks::Rehearsal`), puis `play`. À la fin, tout est annulé : ni fiche, ni historique, ni évènement, ni workflow. Seule la preuve de l'expéditeur n'est pas vérifiée.
- **Une étape échoue** : l'essai donne son numéro et la raison, puis rejoue les étapes d'avant pour montrer ce qu'elles auraient écrit.
- **Il écrit alors que les fiches sont verrouillées** par le changement de réglages. `Db::begin_trial` est seul à le permettre, dans une transaction que `commit` refuse d'enregistrer.
- **Là où l'écran se modifie seulement** : dans une copie dont les réglages sont ouverts, avec `schemas.create_modules`. Pas d'essai en production.
- **Ce que la personne n'a pas le droit de voir** n'est pas montré : la ligne est marquée `hidden`, avec les seules valeurs du message.
- **Il ne gêne personne** : un essai à la fois par société et deux par programme, 2 secondes d'attente au plus pour un verrou. 200 fiches montrées au plus.
- **L'exemple proposé** vient du contrat, avec ses propres valeurs quand il en donne (`example`, `default`, `enum`…).

### Scripts JSLT

`crm_scripts::Runner` vérifie un script écrit par une entreprise (`check`), dit ce qu'il lit (`reads`) et l'exécute sur un JSON (`run`). Il y en a un seul pour tout le programme : `Db::scripts`. Il calcule l'identifiant des messages reçus ; il sert aussi aux transactions, qui les rangent dans des tables. Ne l'appelez jamais avec une transaction ouverte.

- **Un processus par script.** Le moteur ne borne pas le temps de calcul. Le CRM se relance donc lui-même avec la commande `run-script`, et ce processus se tue vraiment. Il n'y a rien à installer.
- **Sans rien d'autre.** Ce processus a un environnement vide, donc aucun secret. Il ne peut ouvrir ni fichier, ni connexion. Seul le cœur du moteur est là, sans greffon.
- **Il ne survit pas au CRM** : son entrée se ferme quand le CRM s'arrête, même tué, et il s'arrête aussitôt.
- **Une erreur dit d'où elle vient** (`Failure::origin`) : du script, avec la ligne et la colonne quand on les connaît, ou de la donnée. Le moteur ne le dit pas : ce qui a échoué est essayé avec d'autres valeurs, et vient du script si tout échoue. L'explication du moteur (`detail`) est en français.
- **Des fonctions à nous** (`checks.rs`) : `warn` et `ensure` s'ajoutent à celles du moteur, `require` et `requirethat` sont remplacées pour dire quel élément est en cause, et ne jamais citer la donnée. Le moteur n'est pas modifié. `trace` reste une note de mise au point, jamais un avertissement.

**Lire une fiche par sa clé** (`records.rs`, dans `crm-scripts` et dans le module des services)

`record("account", $.account)` rend la fiche, avec ses champs, ses propriétés et son `id`, tous au même niveau. On la range dans une variable pour lire ses champs, et on peut enchaîner : `{ "a:": record("account", $.account), "g:": record("account", a:$.parent_id), "groupe": g:$.name }`.

- **Seul un script lancé par `run_with` a cette fonction**, avec `reads_records` pour le vérifier. Les autres ne la connaissent pas : l'identifiant d'un message et les transactions ne lisent que leur message.
- **Le processus du script n'ouvre toujours rien.** Il écrit la fiche qu'il veut sur sa sortie et attend. Le CRM la lit, avec les droits de la personne pour qui le script tourne, et la lui donne. Chaque lecture a sa propre transaction, très courte.
- **Une fiche absente, archivée, ou que la personne ne voit pas** donne la même réponse : `null`. Une clé vide aussi. Rien ne dit laquelle de ces raisons.
- **Le nom de l'objet est écrit en toutes lettres** dans le script : le CRM sait ainsi ce qui est lu (`Reads::records`). `crm_services::check_read` refuse à l'enregistrement un objet inconnu, ou d'un module qui n'est pas dans « A besoin de ».
- **Une même fiche n'est lue qu'une fois** par exécution.

| Limite | Valeur | Pourquoi |
|---|---|---|
| Temps de processeur | 2 secondes | Le plus gros JSON accepté demande 0,25 seconde |
| Durée totale | 10 secondes | Seulement si la machine est très occupée : c'est alors la faute du CRM (`Busy`) |
| Mémoire | 256 Mio | Le plus gros JSON accepté en demande 82 |
| Script | 64 Kio | |
| Données | 1 Mio et 64 Kio | Un message reçu, avec ce que le CRM y ajoute |
| Résultat | 1 Mio | |
| Fiches lues | 50, et 1 Mio en tout | Un script qui en lit trop s'arrête, avec cette raison |
| En même temps | 6, dont 2 par entreprise | Il faut trois entreprises en même temps pour prendre toutes les places, et chacune est rendue après 2 secondes de calcul |

Mesuré le 1er janvier 2027, sur 4 cœurs, avec un programme optimisé : cent scripts courts à la suite prennent 0,36 seconde, soit 3 millisecondes chacun (10 au plus). Avec le programme de développement : 0,95 seconde. Une commande de 1 000 lignes prend 10 millisecondes, une de 12 000 lignes 120. `cargo test -p crm-app --test api a_hundred_short_scripts -- --nocapture` refait la première mesure.

### Suivi des changements

La base de données écrit elle-même la trace de chaque changement, dans la même transaction :

| Table | Contenu |
|---|---|
| `kernel.events` | Pourquoi : « compte modifié », par qui, quand |
| `kernel.tracking` | Quoi : la table, l'identifiant de la ligne, l'action |
| `<table>_history` | Le contenu de la ligne après le changement |

Les trois sont reliées par `operation_id`. La base système a les siennes (`system.events`, `system.tracking`), pour les entreprises et leurs accès. Ces tables refusent toute modification ou suppression, et une écriture sans auteur connu est refusée. Un changement sans évènement l'est aussi : la base le vérifie à la fin de la transaction. À l'inverse, enregistrer une fiche sans rien y changer ne crée pas d'évènement.

### Les évènements

Chaque module déclare ce qui peut arriver à ses objets : `account.created`, `contact.email_added`… Un autre module peut s'y abonner et réagir.

| Requête | Effet |
|---|---|
| `GET /api/events` | Le journal : les évènements de toute l'entreprise, du plus récent au plus ancien. Filtres `object`, `event`, `actor`, `days`, et pour les messages reçus (`object=incoming`) `sender`, `contract`, `version`, `method`, `warned=true` pour ceux faits avec un avertissement, `personal=true` pour ceux qui sont RGPD, `waiting=true` pour ceux encore à traiter, et `expiring=true` pour ceux en erreur qui vont bientôt être abandonnés. Page suivante avec `before` |
| `GET /api/events/{id}` | Un évènement : ce qui a changé, sa cause, ce qu'il a déclenché, les lignes suivies en base |
| `GET /api/events/coming` | Ce qui partira tout seul, du plus proche au plus lointain : les départs des règles de date et les attentes des automatismes, avec leurs raisons. Filtres `object` et `event`. Page suivante avec `after`, à qui on donne le `next` reçu |
| `GET /api/events/coming/choices` | Les types de fiches et les évènements qui ont quelque chose de prévu, pour ces filtres |
| `GET /api/events/incoming` | Les expéditeurs, contrats, versions et méthodes à proposer dans les filtres |
| `GET /api/events/authors` | Les auteurs à proposer dans le filtre |
| `GET /api/events/counts` | Combien de fois chaque évènement est arrivé en 30 jours |
| `GET /api/events/catalogue` | Les types d'objets, leurs champs et leurs évènements, avec leur nom dans chaque langue |
| `GET /api/events/catalogue/{évènement}` | Le dernier exemple d'un évènement, avec tout ce que reçoit un `Listener`. `null` s'il n'est jamais arrivé |
| `GET /api/events/failures` | Les évènements mis de côté après trop d'échecs |
| `POST /api/events/failures/{id}/retry` | En retraiter un, puis ceux du même objet qui attendaient derrière |
| `GET /api/events/blockages` | Les messages en erreur (`blockages`), du plus ancien au plus récent, avec le nombre de ceux qui attendent derrière et ce qu'on peut faire de chacun (`actions`). `actions` de la page : sur plusieurs à la fois. Filtres `service`, `object` et `search` (l'identifiant). Page suivante avec `after` |
| `GET /api/events/blockages/summary` | Combien il y en a, combien seront bientôt abandonnés (`expiring`, `expiring_at`), avec les services et les objets à proposer dans les filtres |
| `GET /api/events/blockages/{id}` | Tous les messages de la même file que celui-ci, dans l'ordre d'arrivée, avec leur état. Ceux en erreur ont leurs `actions` |
| `POST /api/events/blockages/replay` | Rejoue de 1 à 100 messages en erreur (`ids`), et rend ceux qui seront rejoués |
| `GET /api/events/blockages/progress` | Ce que sont devenus les messages rejoués (`ids`, séparés par des virgules) |
| `POST /api/events/blockages/{id}/abandon` | Abandonne un message en erreur |

Toutes sont réservées aux administrateurs de l'entreprise. L'écran « Réglages » montre les échecs, quand il y en a.

Le journal réunit la base de l'entreprise et ce que la base système garde sur elle (invitations, jetons, services de connexion). Il ne montre que les champs déclarés par chaque objet : jamais un secret ni son empreinte. Dans l'interface, il est dans « Réglages › Évènements », pour les administrateurs.

- **Juste après** : un évènement est traité dans la seconde qui suit l'enregistrement, dans une autre transaction. Un traitement qui échoue n'empêche donc jamais d'enregistrer une fiche.
- **Rien ne se perd** : la base note qui doit recevoir l'évènement en même temps que l'évènement. Un programme arrêté reprend où il en était, et plusieurs programmes peuvent tourner ensemble.
- **Dans l'ordre** : les évènements d'un même objet sont traités l'un après l'autre.
- **En cas d'échec** : nouvel essai après 10 secondes, 1 minute, 5 minutes, 30 minutes, puis 2 heures. Ensuite, l'évènement est mis de côté. Seuls ceux du même objet attendent.
- **Chaîne** : un évènement causé par le traitement d'un autre garde sa cause et la personne à l'origine. Après 20 évènements à la suite, la chaîne est mise de côté : deux traitements se répondent sans doute sans fin.
- **Évènement précédent** : chaque évènement d'une fiche porte l'identifiant de celui qui le précède sur cette fiche (`previous_id`, `None` pour le premier). La base l'écrit à l'enregistrement, pendant que la fiche est tenue : deux changements en même temps se suivent, et un rappel prend sa place quand il part. Les évènements plus anciens que cette colonne le retrouvent par leur ordre. Le journal propose « Voir le précédent » ; il reste réservé aux administrateurs.

### Territoire et cases

Le globe est découpé en cases par [H3](https://h3geo.org), un standard libre. Un niveau plus grand a des cases plus petites. Code : `crates/modules/territories` et `web/src/map`.

- **Les niveaux** se choisissent dans « Réglages » (« Taille des cases ») : la plus grande et la plus petite case, de 3 à 9. Tant que personne n'a choisi, c'est de 4 à 9. Ce sont des réglages : ils suivent les versions, et les copies les reprennent.
- **Une seule case est calculée**, la plus petite. Les autres se trouvent en remontant par son code (`territories.parent` dans la base, `up` dans le programme, `cellAt` à l'écran). Ne jamais calculer chaque niveau depuis la position : les cases ne s'emboîtent pas parfaitement, et un lieu tomberait dans deux cases qui ne se contiennent pas.
- **N'importe quelle adresse compte** : son module la déclare dans `located()`, avec ses colonnes de position (`position`). `settle()` donne sa case avec l'enregistrement. Un changement de niveau recalcule tout dans `work()`, par morceaux de 1 000.
- **La carte** (`WorldMap`) ne charge rien d'un autre site. Le fond est un seul fichier, `web/src/map/world.pmtiles` (14 Mo), que l'écran lit par morceaux (`Range`, dans `crates/app/src/web.rs`). Il montre les pays, les régions, les routes principales et les villes, pas les rues. Données : [Natural Earth](https://www.naturalearthdata.com) (domaine public) et [GeoNames](https://www.geonames.org) (CC BY 4.0, mention obligatoire, affichée sur la carte). `web/map/build.sh` le refait.
- **Une position donnée à la main** reste quand l'adresse change, et devient « à revoir » (`is_position_outdated`) jusqu'à ce que quelqu'un la déplace, la confirme ou la retire. Celle que le service d'adresses a trouvée est effacée : il la retrouvera.
- **Le bord d'une grande case** est celui des plus petites qu'elle contient (`outline`) : vue de près, ce n'est pas un hexagone parfait.

| Appel | Effet |
|---|---|
| `GET /api/territories/grid` | Les niveaux choisis (`chosen`), ceux qu'on peut choisir avec leur surface moyenne en km² (`levels`), ce qui permet de les changer (`save`), et où en est le recalcul (`computing` : `done`, `total`, ou `null`) |
| `PUT /api/territories/grid` | Change les niveaux : `largest`, `smallest`. Réservé aux administrateurs |
| `GET /api/territories/place?latitude&longitude` | Les cases d'un lieu, de la plus grande à la plus petite, et sa zone dans chaque référentiel |
| `GET /api/territories/records/{objet}/{id}` | La même chose pour chaque adresse d'une fiche |

#### Référentiels de zones

Un référentiel est une liste de zones : les codes postaux d'un pays, ou les zones de l'entreprise. Une zone est un ensemble de cases, avec des propriétés. Un administrateur apporte un fichier de contours (GeoJSON) dans « Territoire ». Code : `crates/modules/territories/src/zones`.

- **Le fichier attend** (`draft`) tant qu'il n'est pas enregistré : rien ne change pour les zones d'aujourd'hui. Ses cases se calculent derrière, dans `work()`.
- **Chaque case va à la zone où tombe son centre.** Les cases d'une zone sont regroupées quand elles remplissent la case au-dessus. La plus petite case l'emporte.
- **Rien n'est perdu en silence** : une zone sans case, sans identifiant, ou qui en chevauche une autre reste de côté, et l'écran dit pourquoi.
- **Une nouvelle version** retrouve les zones par leur identifiant : elles gardent leur `id`.
- **Le fichier d'origine est gardé** : un changement de niveau recalcule les cases depuis les contours.
- **Listes, guards, rapports, widgets et API** lisent la zone de l'adresse principale d'une fiche par les clés `zone.{référentiel}` et `zone.{référentiel}.{propriété}` (`crm_kernel::measures`). Un champ calculé ne peut pas les lire.
- **Ce ne sont pas des réglages** : trop gros pour git. Une copie les reprend, et recalcule leurs cases.

| Appel | Effet |
|---|---|
| `GET /api/territories/zone-sets`, `GET …/{id}` | Les référentiels, avec leur source et leur mention obligatoire |
| `GET /api/territories/zone-sets/{id}/zones?search&limit&offset` | Ses zones et leurs propriétés |
| `PUT`, `DELETE /api/territories/zone-sets/{id}` | Change son nom, sa source ou sa mention, ou le supprime. Refusé si un guard, une liste ou un rapport s'en sert |
| `POST /api/territories/zone-files?name=&set=` | Apporte un fichier, 200 Mo au plus. `set` : le référentiel dont il remplace les zones |
| `GET`, `PUT`, `DELETE /api/territories/zone-files/{id}` | Ce que donne le fichier, ce qu'on choisit, ou l'abandonner |
| `POST /api/territories/zone-files/{id}/save` | Enregistre ses zones prêtes |
| `GET /api/territories/zone-files/{id}/cells`, `…/contours` | Ce qu'on voit sur la carte entre `west`, `south`, `east` et `north` |

## Les objets de l'entreprise

Dans un de ses modules, une entreprise crée un objet (« Opportunité ») et s'en sert aussitôt comme d'un compte, sans code.

- **Une vraie table** : l'objet `deal` du module `sales` est la table `m_sales.deal`, avec son historique, au standard « Objet ». Ses champs sont de vraies colonnes. Il est créé comme un module : dans une copie, puis mis en production. Sa table y arrive vide. Il n'entre pas dans le menu : « Voir les fiches », sur l'objet dans « Modules », ouvre sa liste.
- **Ses noms techniques** : `m_sales:deal` pour son type d'objet, `m_sales:deal.read`, `.write` et `.archive` pour ses droits, `m_sales:deal.created`, `.updated`, `.archived` et `.restored` pour ses évènements.
- **Qui le voit** : l'administrateur seul au départ. Il l'ouvre ensuite aux rôles de son choix, avec les mêmes portées que pour les comptes.
- **Listes de valeurs** : un champ choisit parmi les listes de son module et celles des modules cochés dans « A besoin de », le module de base compris. Décocher un module dont une liste sert est refusé (`list_out_of_reach`).
- **Tables liées** : une entreprise lie une table à un objet de son module, ou à un objet du module de base si son module l'a coché dans « A besoin de ». La table est toujours dans le module de l'entreprise : `m_sales.deal__lines`, ou `m_sales.base__accounts__contracts` pour un compte. Celles du CRM ne changent pas. Elle suit le standard « Table liée » : les droits et l'historique sont ceux de la fiche.
- **Spécialisations** : des champs pour certaines fiches seulement. C'est une table liée avec une ligne au plus par fiche (`kind: "specialization"`) et, si on veut, un guard sur son objet (`guard`, une clé) : sans guard, toutes les fiches l'ont. Elle est dans le module de l'entreprise, comme les autres tables liées, même quand elle spécialise un compte ou un contact.
  - Ses valeurs se lisent et s'envoient avec la fiche, sous `specializations.{clé}`, et s'enregistrent avec elle ou pas du tout. Une fiche lue dit pour chacune si elle est active (`active`).
  - Le serveur applique le guard. En remplir une qui n'est pas active est refusé (`specialization_inactive`). Quand la fiche ne remplit plus le guard, rien n'est effacé : ses valeurs se lisent, avec « Ne s'applique plus ».
  - Son guard ne peut pas porter sur une spécialisation. Le changer, ou changer ce qu'il vérifie, demande confirmation avec le nombre de fiches qui la perdent (`…/concerned`, `/api/guards/{id}/leaving`).
  - Remplie dans au moins une fiche, elle s'archive en production et ne s'y supprime pas.
  - **D'une ligne ou d'un lien** : une adresse, un e-mail, le lien d'un contact avec un compte ou une ligne d'une table liée peuvent en avoir aussi (`host`, le nom de leur table : `accounts.addresses`, `contacts.links`). Chaque ligne a alors la sienne, montrée sous ses autres champs, avec les droits de la fiche. Le guard porte sur la ligne, et lit aussi sa fiche. Une ligne retirée l'emporte avec elle ; l'historique la garde. Celle d'un autre module de l'entreprise ne se spécialise pas.
  - **Droits séparés de la fiche** (`own_rights`, « Non » d'office) : la spécialisation a alors ses propres droits, `m_sales:base__accounts__terms.read` et `.write`, sur une ligne sous son objet dans « Rôles ». Quand on l'active, personne ne perd ni ne gagne rien : chaque rôle garde ici ce qu'il pouvait sur la fiche.
    - Sans le droit de la voir, rien ne dit qu'elle existe : ni la fiche, ni l'historique, ni les listes, ni les widgets, ni l'API. Sans celui de la modifier, elle se lit, « Lecture seule ».
    - Le droit de la modifier suffit pour changer la spécialisation d'une fiche qu'on ne fait que voir. Un envoi qui change autre chose est refusé en entier.
    - Un champ obligatoire que la personne ne peut pas remplir ne bloque pas la création. Il est dit « à compléter » (`missing`) à ceux qui voient la spécialisation.
    - Une action ou un automatisme lancé par quelqu'un n'y change que ce que la personne pourrait changer. Une copie de fiche laisse de côté ce qu'elle ne peut pas modifier.
    - La faire suivre de nouveau la fiche demande confirmation, avec les rôles qui retrouvent ou perdent un droit (`follows_again`).
  - Le code : `crates/modules/schemas/src/specializations.rs`, `SpecializationCard.tsx` pour sa carte et `web/src/modules/records/specializations.tsx` pour la saisie.
- **Liens** : un champ de type « Lien vers un objet » (`link`) mène d'un objet ou d'une table liée du module vers un objet du même module ou d'un module coché dans « A besoin de ». Les comptes et les contacts mènent aussi l'un vers l'autre, ou vers eux-mêmes : un compte et son compte parent. Jamais l'inverse : un objet du CRM ne mène pas vers celui d'une entreprise. Un groupe de champs ne contient pas de lien. L'objet se choisit dans « Vers », ou d'un clic dans le diagramme. La colonne garde l'id de la fiche, sans clé étrangère : le programme vérifie qu'elle existe, qu'on peut la voir et qu'elle n'est pas archivée. Son nom ne part qu'à ceux qui ont le droit de la voir. Une copie prend aussi les fiches visées, et une donnée de référence ne mène qu'à une autre donnée de référence.
- **Plusieurs réponses** : un lien peut mener à plusieurs fiches (`multiple`), par exemple tous les leads d'un compte. Chacune est vérifiée comme une seule. Un widget ou un guard les suit comme les autres liens. Deux fiches fusionnées n'y comptent plus qu'une fois.
- **Montrer aussi son historique** (`tells_history`, non par défaut) : la fiche montre, avec son historique, celui des fiches où mène ce lien. Chaque ligne dit de quelle fiche elle parle et y mène ; « Cette fiche seulement » les cache. Un devis et son opportunité, un compte et ses leads, un contrat et celui qu'il remplace.
  - **Rien n'est recopié** : ce qui arrive ensuite sur la fiche d'origine se voit aussi. Retirer le lien ou le réglage retire ses lignes, ici seulement. Celles d'une fiche archivée restent.
  - **De proche en proche**, jusqu'à 200 fiches, les plus proches d'abord. Une boucle s'arrête d'elle-même.
  - **Mêmes droits que sur la fiche d'origine** : sans le droit de la voir, rien ne dit qu'elle existe. Un champ masqué reste masqué, une personne anonymisée le reste.
  - Sur la fiche d'origine, « A donné » liste les fiches qui viennent d'elle.
  - `GET …/{id}/history?sources=true` donne le tout, avec `of` sur chaque ligne venue d'ailleurs. `GET /api/schemas/sources/{table}/{id}` dit d'où vient une fiche (`from`) et ce qu'elle a donné (`gave`). Un programme ouvre une fiche avec `sources=true`.
  - Le code : `crates/modules/schemas/src/sources.rs` et `crates/kernel/src/events/history.rs`. Un nouvel objet du programme dit comment se racontent ses lignes avec `told`, dans son `ScreenModule`.
- **Guards d'un lien** : un lien peut avoir deux guards sur l'objet visé, indépendants, qui se choisissent sur la liaison ou sur son champ. « Contrainte » (`guard`) est évalué à chaque enregistrement de la fiche qui porte le lien, même si le lien n'a pas changé : s'il n'est pas rempli, rien ne s'enregistre (`linked_record_off_guard`). « Filtre de recherche » (`search_guard`) ne change que les fiches proposées. Les données de référence d'un module n'y sont pas soumises. `schemas` ne connaît pas `guards` : il passe par `crm_kernel::conditions`.
- **Liaisons** : « Apporté par », « Partenaire de » relient deux fiches de n'importe quels objets, du même ou non. Ce n'est pas un champ : un type de liaison a un nom dans chaque sens, se voit sur les deux fiches, et s'ajoute aussi **en production**, sans copie ni version. Deux tables fixes : `relations.types` et `relations.relations`.
  - « Une seule » est garanti par la base, même si deux personnes relient en même temps. « Possible si » (`guard`) et « Fiches proposées » (`search_guard`) sont vérifiés par le serveur ; « Proposée si » (`offer_guard`) ne change que l'écran.
  - « Objet au milieu » (`middle`) : un objet d'un module, dont la fiche s'enregistre avec la liaison ou pas du tout. Retirer la liaison l'archive.
  - Un type qui a servi s'archive, et ses objets ne changent plus. Il part et revient avec son module.
  - Une mise en production garde les types ajoutés en production (`crates/kernel/src/environments/live.rs`). Seul un type du même module, entre les mêmes objets et de même clé, est remplacé. Elle est refusée d'avance si elle retire un objet ou un guard qu'un type utilise.
  - Le code : `crates/modules/relations` et `web/src/modules/relations`.
- **Guards, widgets, presets, journal, « qui reprend ? », copies** : rien à ajouter, ils lisent les objets de l'entreprise en cours. Combien de temps garder leurs fiches : « Durée de conservation d'un objet ». Une copie reçoit les 1 000 dernières fiches, avec un nom inventé, sans responsable ni texte libre.

| Adresse | Rôle |
|---|---|
| `GET /api/records/{module}/{objet}` | La liste, comme celle des comptes. `sort` : `name`, `created_at` ou `updated_at`, avec `descending` |
| `POST /api/records/{module}/{objet}` | Créer : `{ "name": "Refonte du site", "assigned_user_id": null, "extended": {} }` |
| `GET` et `PUT /api/records/{module}/{objet}/{id}` | Lire, aussi à une date passée (`?at=`), et modifier avec la `version` lue |
| `POST /api/records/{module}/{objet}/{id}/delivered` | Reprendre la version du module, avec la `version` lue. La fiche dit dans `delivered` ce que le module contient, et si elle a été changée depuis. `null` : elle ne vient pas du module |
| `POST …/{id}/archive` et `…/{id}/restore` | Archiver, restaurer |
| `GET …/{id}/history` | Son historique |
| `GET /api/schemas/linked_tables` | Les tables liées de l'entreprise, avec leur nom complet (`table`) |
| `POST /api/schemas/modules/{module}/linked_tables` | En créer une : `{ "object": "accounts", "key": "contracts", "labels": { "fr": "Contrats" } }`. `PUT …/{objet}/{clé}` la renomme |
| `POST /api/schemas/specializations/{objet}/active` | Les spécialisations qu'aurait une fiche avec ces valeurs. À la place de l'objet, la table d'une ligne : `accounts.addresses`. Rien n'est enregistré : c'est ce que demande le formulaire pendant la saisie |
| `GET /api/schemas/specializations/{objet}/concerned?key=…&guard=…` | Combien de fiches auraient cette spécialisation avec ce guard, et combien la perdraient |
| `DELETE /api/schemas/modules/{module}`, `…/objects/{objet}`, `…/linked_tables/{objet}/{clé}` | Retirer un module, un objet ou une table liée, dans un lot. `GET …/removal` dit d'abord ce qui part avec. Sur un archivé : le supprimer pour de bon |
| `GET /api/schemas/archives` | Ce qui est archivé : quand, par qui, et combien de fiches étaient gardées ce jour-là |
| `POST …/restore` (mêmes adresses) | Le rétablir, avec les modules archivés dont il a besoin. `GET …/restoration` dit ce qui revient |
| `GET` et `POST /api/linked/{table}/{fiche}` | Ses lignes dans une fiche, aussi à une date passée (`?at=`), et en ajouter une : `{ "extended": { "number": "C-1" } }` |
| `PUT` et `DELETE /api/linked/{table}/{fiche}/{id}` | Changer ou retirer une ligne |
| `GET /api/schemas/links/{objet}?search=` | Les fiches à choisir pour un lien : 10 au plus, non archivées. `&field=<id>` applique le filtre de recherche de ce champ. `?ids=a,b` donne le nom de fiches déjà choisies, archivées comprises |
| `GET` et `POST /api/relations/types` | Les types de liaison, et en ajouter un. `GET …/form` dit ce qu'il faut remplir. `PUT` et `DELETE …/{id}`, `POST …/{id}/archive` et `…/restore` |
| `GET` et `POST /api/relations/records/{objet}/{id}` | Les liaisons d'une fiche, aussi à une date passée (`?at=`), et en ajouter une : `{ "type": "<id>", "side": "forward", "record": "<id>", "middle": { "extended": {} } }`. `PUT` et `DELETE …/{liaison}` |
| `GET …/{id}/offered` et `…/{id}/search?type=&side=&search=` | Les types possibles pour cette fiche, et les fiches à choisir : 10 au plus |

**Retirer et rétablir**

- **Ce qui part avec** : ses objets, ses tables liées, ses listes, guards, presets, widgets, formes, pages et données de référence, et les droits des rôles. L'écran le dit avant. Le module de base ne se supprime pas.
- **Refusé** si un autre module en a besoin (`module_needed`), si un lien y mène (`object_needed`) ou si l'un de ses guards sert ailleurs (`guard_needed`) : l'erreur nomme qui.
- **Mis en production** : s'il y a des fiches ou des lignes, il faut choisir entre archiver et supprimer pour de bon. Sinon, rien n'est demandé.
- **Archivé** : ses réglages et ses tables restent, avec une marque (`archived_at`) sur le module, l'objet ou la table. `schemas.is_archived(nom)` dit si un nom en dépend : tout ce qui propose des réglages l'écarte. Sa clé reste prise, et l'historique reste lisible.
- **Rétabli** : la marque disparaît, les fiches et les droits des rôles reviennent tels quels. Ses widgets reviennent à leur place sur les écrans des autres modules (`crates/modules/widgets/src/aside.rs`) : dans la même section, après le même voisin. Si l'écran a changé entre-temps, rien de ce qui y est ne bouge, et le widget va au plus près. Si ce dont sa place dépendait n'existe plus (guard, chemin), il reste à placer.

Dans le code :

- `crm_kernel::own` décrit un objet de l'entreprise (`OwnObject`). Ses noms viennent de clés vérifiées (`a-z`, `0-9`, `_`, 40 caractères au plus), jamais d'un texte tapé. Tout nom mis dans une requête est vérifié puis entre guillemets.
- Un module qui parcourt les types d'objets doit y ajouter ceux de l'entreprise en cours, sinon il ne verra que ceux du programme.
- Une donnée de référence est un réglage (`schemas.reference`), et `crm_schemas::reference` en fait des fiches dans la même transaction que les tables. Une fiche dont les valeurs ne sont plus celles que le module a livrées a été changée par quelqu'un : une nouvelle version n'y touche pas. Rien ne supprime jamais une fiche.
- `crates/modules/linked` sert les lignes de toutes les tables liées par une entreprise. Il lit la fiche avec les droits de son objet (`Assignment`), et n'écrit jamais dans une fiche archivée. Une donnée de référence apporte ses lignes avec elle.
- `crates/modules/records` sert toutes ces fiches, et `web/src/modules/own` leurs écrans : ce sont ceux des comptes et des contacts (`modules/records`), pas une copie. `useTenantPart` d'un `ScreenModule` donne les menus et les objets propres à l'entreprise.

## Ajouter un module

1. Créer `crates/modules/<nom>` et y implémenter `crm_kernel::Module`, sur le modèle de `accounts`.
2. L'ajouter à la liste de `crates/app/src/lib.rs`.

Règles à respecter :

- **Ses propres tables** : un module range ses tables dans le schéma PostgreSQL qui porte son nom et ne lit jamais celles d'un autre.
- **Les autres modules** : les déclarer dans `dependencies()` et appeler leurs fonctions publiques, par exemple `crm_accounts::find`, dans la même transaction.
- **Isolation** : un module ne voit que la base de l'entreprise en cours. Ses tables n'ont pas de colonne pour l'entreprise, et il n'accède jamais à la base système.
- **Liens entre tables** : une clé étrangère vers l'identifiant d'une dépendance déclarée est permise.
- **Propriétés personnalisées** : déclarer sa `crm_schemas::Table` dans `crates/app/src/lib.rs`, appeler `kernel.allow_inner` dans une migration, une fois la table suivie, puis utiliser ses fonctions (`definition`, `read`, `read_all`, `read_at`, `save`) et `crm_schemas::validate`, comme `accounts`. Ajouter ses sous-tables à `copied()` avec `inner_tables`, et vider ses textes (`free_columns`) là où ils pourraient désigner quelqu'un. Une table liée se déclare de même, avec sa colonne vers la fiche (`owner`) et la table de cette fiche (`object`) : `rows_at` lit alors ses lignes à une date, et son `Part` donne ses `properties`. Côté écran, `useAdded` et `AddedLines` les montrent dans sa fenêtre et sous sa ligne. Nommer les colonnes dans les requêtes, jamais `*` : leur liste change pendant que le programme tourne. L'écran « Modules » la propose alors tout seul. La liste des fiches accepte le filtre `off_rule`, avec `crm_schemas::off_rule` : c'est là que mène « Voir ces comptes ».
- **Un des deux standards** : chaque table de fiches est un objet ou une table liée, selon sa place dans `structure()`.
  - **Objet** (un compte, un contact) : il existe seul. Il a un nom (`title`), un responsable facultatif, `created_at`, `updated_at`, `archived_at` (`archivable`) et son propre historique.
  - **Table liée** (les adresses d'un compte) : elle est toujours dans une fiche. Sa colonne vers cette fiche est obligatoire, avec une clé étrangère, et ses changements sont dans l'historique de la fiche.
  - Ce qui manque est refusé, avec le nom de la table : au démarrage du programme pour ce que le module déclare, à l'ouverture de la base d'une entreprise pour ses colonnes. Les réglages, les listes de valeurs et les sous-tables des propriétés ne sont pas concernés.
- **Écran « Modules »** : `structure()` dit sous quel module l'entreprise voit ses tables, leur nom et les champs à montrer. Tout le reste (nom des champs, liens) vient des types d'objets. Un objet ou un champ que le module n'a pas déclaré empêche le CRM de démarrer.
- **Colonne de gauche de « Modules »** : `ModuleSide` la dessine partout pareil. Quatre groupes (Données, Écrans, Automatismes, Commun à toute l'entreprise), et une ligne `Family` par sorte de chose, avec son nombre et son « + ». Le navigateur retient ce qui est ouvert, et la famille de ce qui est à l'écran s'ouvre toute seule. Une nouvelle sorte de chose y est une `Family` de plus. La corbeille d'un élément (`deletable`) ouvre sa page en lui demandant la suppression (`useDeleting`) : la question et le refus restent ceux de la page. Elle n'apparaît que si la personne peut le supprimer.
- **Listes de valeurs** : elles sont toutes dans `schemas.list_values`, arbres compris. Un module n'en fait pas une table : une migration ajoute la sienne à `schemas.lists`, avec ses premières valeurs, et un objet la déclare avec `list`. La clé (`key`) d'une valeur est créée une fois pour toutes à partir de son nom : renommer, traduire ou retirer ne la change pas. La table qui utilise une valeur a une colonne fixe pour la liste et une clé étrangère sur les deux, comme `accounts.addresses` : la base refuse alors une valeur d'une autre liste. Pour une liste simple, `crm_schemas::TypeList` fait le reste.
- **Relations** : `relations()` dit par où aller d'un type de fiche à un autre, à travers une table du module. C'est le seul endroit où elles sont déclarées. Une relation fausse empêche le CRM de démarrer.
- **Guards** : garder la clé d'un guard dans ses réglages après `crm_guards::check`, demander `crm_guards::is_met` pour une fiche, ou `crm_guards::filter` pour une condition à mettre dans sa propre requête. Dire dans `uses()` lesquels de ses réglages utilisent un guard. Une liste d'objets accepte `?guard=`, et `list` dans les `objects` de ses écrans donne son adresse.
- **Widgets** : rien à faire pour que les fiches et les relations d'un module y soient proposées : tout vient des types d'objets et de `relations()`. `screens()` déclare un écran que l'entreprise range, `supplied()` un widget que le module fournit, avec le droit nécessaire. Une erreur empêche le CRM de démarrer.
- **API des programmes** : une fiche y est lue sans rien écrire dans le module `views`. Le module donne `listing()` et `lines()` pour la liste, `sheet()` pour la fiche, `in_menu()` si sa liste est dans le menu, et `part()` pour ses propres widgets (`Shows::Part` dans `supplied()`). Modèle : `views.rs`, dans `accounts`. Le test `every_part_of_a_page_is_told` échoue quand un widget ne dit rien.
- **Un composant de plus** : l'ajouter à la liste donnée à `Widgets` (`STANDARD` dans `component.rs`), et son dessin dans `web/src/modules/widgets/components.tsx`. Ni les widgets, ni les rangements ne changent.
- **Réglages qui en utilisent d'autres** : `uses()` les donne. Avant de supprimer un réglage, appeler `uses::check_none` ; avant d'en enregistrer un qui dépend d'un autre, `uses::lock`.
- **Ce qui disparaît avec un module, un objet ou une table** : un module qui garde des réglages sur des objets les retire dans `take_away()`, dit dans `unsound()` ceux qui ne tiennent plus, et écarte partout ceux qui sont archivés (`schemas.is_archived`). `former_objects()` donne à l'historique les objets disparus.
- **Suivi** : chaque table a une colonne `id` et appelle `kernel.track_table`, qui crée sa table d'historique, puis `kernel.guard_settings` pour des réglages ou `kernel.guard_records` pour des fiches. Une table qui dit seulement comment montrer quelque chose, sans que le travail en dépende, n'a pas de verrou : le module la donne dans `unlocked()`. Sinon, aucune base d'entreprise ne s'ouvre. Les sous-tables des propriétés appellent seulement `kernel.add_inner` : ce qui y change est écrit dans l'historique de la fiche, avec elle.
- **Droits** : les déclarer dans `permissions()`, sous la forme `<module>.<action>`. Chaque transaction demande le sien : `db.begin(&ctx, DROIT)`.
- **Personnes** : pour désigner un membre, clé étrangère vers `kernel.members (user_id)`.
- **Événements** : déclarer ses types d'objets dans `objects()` et leurs évènements avec `declare_events!`, puis appeler `events::record` à côté de chaque changement. Ne jamais renommer un évènement livré. Les champs déclarés sont ceux que les autres modules reçoivent : n'y mettre aucun secret. `title` dit quels champs forment le nom de l'objet dans le journal, et `links` à quel objet mène un champ. Côté écran, `objects` du module donne l'icône, la couleur et l'adresse.
- **Droits du rôle « Membre »** : une migration du module ajoute ses droits de travail au rôle `is_default` de `kernel.roles`, sur le modèle de `accounts` (`0002_member_role.sql`).
- **Responsable d'une fiche** : tout objet en a un, facultatif. Ajouter le champ `IN_CHARGE` et sa colonne, le déclarer dans `assignments()` et appeler `check_in_charge` avant d'enregistrer. Donner aussi le droit de les voir (`read`) : les rôles peuvent alors le limiter à une équipe ou à la personne. Chaque requête qui trouve ces fiches doit respecter `tx.owners_seen(READ)`, sur le modèle de `accounts/src/store.rs`, et le test `a_role_limits_the_records_seen` montre tout ce qu'il faut essayer. Le noyau confie ces fiches à quelqu'un d'autre quand la personne s'en va. Côté écran, `successor` les compte (« 2 comptes ») pour la question posée, et `records/owner.tsx` donne la liste, le filtre et l'affichage.
- **Réagir** : écrire un `events::Listener` et le donner dans `listeners()`. Il reçoit l'objet tel que l'évènement l'a laissé, les champs changés et les objets liés. Par défaut, il ne reçoit pas les évènements d'avant son installation (`wants_past`). Pour un effet hors de la base, comme un e-mail, transmettre l'identifiant de l'évènement : après une panne, il peut être présenté deux fois.
- **Plus tard** : `events::remind` demande un évènement à une date, `events::cancel_reminder` l'annule. Il arrive au plus tôt à cette date, au redémarrage si le programme était arrêté. Ses données restent dans le journal : y mettre des identifiants, jamais de données personnelles.
- **À une date que l'entreprise règle** : `events::plan` prévoit l'évènement d'une règle sur une fiche, ou le déplace, et `events::unplan` l'annule. À l'échéance, le noyau appelle `depart()` du module, qui l'écrit avec `events::depart` ou y renonce. Voir `agenda`.
- **Ce qui est prévu se lit** : le noyau trie l'agenda, sans savoir ce que les modules y mettent. Chaque module décrit ses propres lignes dans `coming()` : leur nom, leur fuseau, le réglage d'où elles viennent, et des détails que seul son écran sait dire (`coming` d'un `ScreenModule`). Ce qu'aucun module ne reconnaît n'est pas montré. L'écran est dans « Réglages › Évènements › À venir ».
- **Ce qui se calcule** : une table qui ne garde que le résultat d'un calcul n'est ni suivie, ni verrouillée, ni copiée : le module la donne dans `derived()`, et la remplit par petits morceaux dans `work()`.
- **Une adresse sur ses fiches** : la déclarer dans `located()`, pour que les règles en tirent un fuseau horaire.
- **Anciennes versions** : une colonne ajoutée plus tard est absente des historiques plus anciens, le code qui les relit doit l'accepter.
- **Migrations** : ne jamais modifier une migration déjà livrée, en ajouter une nouvelle. Elles sont appliquées à la base de chaque entreprise.

### Ses écrans

1. Créer `web/src/modules/<nom>` et y exporter un `ScreenModule` : ses entrées de menu, avec le droit nécessaire, et ses adresses. Ses tables et ses listes de valeurs apparaissent dans « Modules » d'après `structure()`.
2. L'ajouter à la liste de `web/src/modules/index.ts`.

- **Textes** : aucun dans les composants. Ils sont dans `web/src/i18n/<langue>/`, le français servant de modèle : une traduction oubliée, ou une raison d'erreur sans texte, bloque la compilation. Une langue de plus : `culture.rs` et un dossier.
- **Types** : ajouter `#[derive(ts_rs::TS)]` et `#[ts(export)]` aux données échangées. `cargo test` écrit leurs types TypeScript dans `web/src/api/types`, à enregistrer avec le reste. L'intégration continue refuse des types qui ne sont plus à jour.
- **Changements** : passer par `useAction`, qui ignore un double clic.
- <a id="boutons-et-actions"></a>**Boutons et actions** : une action n'est écrite qu'à un seul endroit, sur le serveur. Il donne sa clé, son nom dans chaque langue, et la raison quand elle n'est pas possible (`Action`, dans `crates/kernel/src/actions.rs`). L'écran la dessine, l'API la rend : rien n'est à reporter de l'un vers l'autre.
  - Modèle : `menus.rs`, dans le module `schemas`, décide des menus du diagramme de « Modules », et `diagramMenu.ts` ne dit que ce que chaque action ouvre.
  - Ce que demande une action vient aussi du serveur (`Parameter`, dans `crates/kernel/src/parameters.rs`). Modèle : `asked.rs` décrit les grilles d'un module, d'un objet, d'une table liée et d'une liste, et `parameters.ts` les dessine.
  - Les boutons des listes et des fiches viennent de `deeds()` : voir « API des programmes ».
  - Un appel qui modifie quelque chose passe par `perform(action, …)` au lieu de `api(…)`. `web/src/writes/writes.test.ts` échoue sinon, et dit lequel.
  - `web/src/writes/lists.ts` garde les exceptions : ce qui ne sert qu'à l'écran, ce qui est réservé aux personnes, et ce qui ne suit pas encore la règle. Cette dernière liste ne fait que raccourcir.
- **Sans le droit** : un bouton reste visible, avec `locked`.
- **Enregistrer sans quitter l'écran** : `SaveButton`. Il est bleu tant qu'il y a quelque chose à enregistrer, puis vert avec « ✓ Enregistré ».
  - Ce qui est tapé pendant l'envoi reste, et reste à enregistrer ; le reste prend la réponse du serveur. La règle est dans `web/src/ui/typing.ts` : `useTyped` pour un écran qui montre le serveur tant que rien n'est tapé, `useTyping` pour celui qui tient tout ce qu'il montre. Ne jamais remplacer la saisie par la réponse.
- **Listes** : cliquer n'importe où sur une ligne ouvre ce qu'elle montre. Pas de bouton « Modifier » ni « Voir » au bout. Mettre `Opener` sur le nom et la classe `opens` sur la ligne : clavier et lecteur d'écran suivent. `RecordList` pose déjà la classe. Il prend ses colonnes, ses filtres et ses tris au serveur ; l'écran ne donne que le dessin de chacun, par sa clé.
  - Les autres actions (Retirer, Tester…) gardent leur bouton, qui dit ce qu'il fait.
  - Une ligne qui n'ouvre rien, ou qui ouvre plusieurs choses comme un pays, ne se clique pas.
- **Place à l'écran** : `FoldButton` cache une colonne avec un chevron, `Splitter` règle la largeur d'un panneau. Le navigateur s'en souvient.
- **Noms à charger pour le journal** : `objects` montre les changements d'un objet. Quand ses valeurs ont besoin de noms venus du serveur, comme les conditions d'un guard, les donner dans `useObjects`.
- **Écran rangé par l'entreprise** : `<Screen screen="…" record={id} />` montre son rangement. `supplied` donne le composant de chaque widget déclaré dans `supplied()`, par sa clé. `<CustomizeButton screen="…" record={id} />` ouvre sa personnalisation. Pour qu'elle montre aussi les widgets fournis, le module les donne dans `supplied` de son `ScreenModule` : `suppliedBy` et `drawn` (`modules/records/supplied.tsx`) les tirent de la même liste que la fiche. `page`, dans `objects`, donne les phrases que montre sa composition.
- **Choisir un guard dans un réglage** : `GuardChoice` donne la liste, et le « + » qui mène à la page des guards puis revient. L'écran garde ce qui n'est pas enregistré avant de partir (`onLeave`).
- **Choisir des données reliées** : `DataTree`, dans `modules/widgets/tree`, montre les relations sous forme d'arbre, avec un filtre.
- **Presets** : une table déclarée dans `TABLES` en a d'office, sans rien ajouter côté serveur. Son formulaire de création doit partir de `useStart` et montrer son `choice` au-dessus des champs ; pour des lignes répétées, `PresetChoice` dans chaque ligne. Le sélecteur apparaît dès qu'il y a un choix à faire. Ajouter ce formulaire à `FORMS` dans `web/e2e/presets.spec.ts` : un objet qui n'y est pas ne compile pas, et le test vérifie que son sélecteur marche.
- **Propriétés personnalisées** : `ExtendedInput` et `ExtendedValues`, dans `modules/schemas`, les affichent pour n'importe quel module.

Pendant le développement, `npm run dev` dans `web/` recharge les écrans à chaque modification, avec `cargo run -- serve` à côté.

## Livraison sur Komodo

| | dev | uat |
|---|---|---|
| Branche livrée | `dev` | `main` |
| Stack | `crm-dev` | `crm-uat` |
| Réglages | `deploy/komodo/dev.toml` | `deploy/komodo/uat.toml` |
| Port sur le serveur | 8530 | 8540 |

Un push sur une de ces branches suffit. Les bases se mettent à jour toutes seules.

- **dev** : GitHub prévient Komodo, et le serveur construit l'image lui-même (`docker-compose.build.yml`), sans passer par GitHub Actions. La première fois prend environ 7 minutes, puis seul ce qui a changé est recompilé (profil `quick` de `Cargo.toml`) : de 15 secondes à un peu plus d'une minute. Si elle ne se construit pas, la version en place continue de tourner. Le code est livré sans attendre la CI : un test rouge se corrige après.
- **Tests de dev** : chaque push lance aussi la suite complète sur une autre machine (`deploy/tests/`), sans retarder la livraison. Un échec ouvre une issue `tests-en-echec`, que Claude corrige sur `dev` (`deploy/tests/correction.md`). Sur les PR vers `dev`, GitHub Actions ne joue que la partie rapide, en deux minutes environ : format, clippy, lint, build des écrans et tous les tests sans base de données. Ceux qui ont besoin d'une base ou d'un navigateur attendent `dev`. Il joue la suite complète sur `main` et sur les PR qui y vont.
- **uat** : GitHub Actions construit l'image `ghcr.io/tasty-dandy/app-crm`, l'essaie avec `docker-compose.yml`, la publie, puis demande à Komodo de redéployer.

- **Première livraison** : elle se lance dans Komodo, avec l'Action `deploy-dev` ou `deploy-uat`. Il faut la relancer si un fichier `.toml` change. Cette Action sert à plusieurs projets, et ses arguments enregistrés peuvent viser un autre dépôt. Ceux du CRM pour dev :

  ```json
  { "repo": "tasty-dandy/crm", "ref": "dev", "path": "deploy/komodo/dev.toml", "values": {} }
  ```
- **Webhook de dev** : dans GitHub, Settings › Webhooks. Adresse `https://<Komodo>/listener/github/stack/crm-dev/deploy`, type `application/json` (GitHub en propose un autre, que Komodo ne sait pas lire), secret : la valeur de la variable Komodo `CRM_WEBHOOK_SECRET`, événement « push » seulement.
- **Première entreprise** : ouvrir l'adresse du CRM, créer son compte, puis son entreprise. Le faire dès la mise en ligne : le premier visiteur devient l'administrateur.
- **À ne jamais perdre** : les variables Komodo `…_POSTGRES_PASSWORD`, `…_DATABASE_PASSWORD`, `…_SECRET_KEY` et `…_REPORTS_SECRET`. En garder une copie hors de Komodo.
- **Compte de la base** : le CRM se connecte avec son propre compte, `crm`, qui peut créer des bases (`CREATEDB`) et les comptes des personnes qui font des rapports (`CREATEROLE`). Un superutilisateur passerait outre la séparation entre les entreprises.
- **Volumes** : `databases_v2` contient la base système et toutes celles des entreprises, `backups_v2` leurs sauvegardes. `files_v1` contient les fichiers des fiches. Le CRM est reparti d'une base vide le 2026-12-29 : les anciens volumes `databases`, `backups` et `postgres_data` ne sont plus utilisés.

## Sauvegardes

Chaque nuit, le CRM sauvegarde toutes les entreprises et la base système, pendant que les gens travaillent. Les copies d'environnement n'en font pas partie. L'heure, la durée et le second emplacement se règlent dans « Administration › Sauvegardes » (`crates/kernel/src/backups/`).

- **Au départ** : à 2 h, heure de Paris, gardées 30 jours. La dernière sauvegarde d'une entreprise n'est jamais effacée, même trop vieille. Si le CRM était arrêté à cette heure-là, il sauvegarde en redémarrant.
- **Une entreprise qui échoue** n'arrête pas les autres. L'écran dit laquelle et pourquoi, et le CRM réessaie chaque heure.
- **Le second emplacement** est un stockage en ligne au format S3. Chaque sauvegarde y part aussi, puis y est effacée en même temps que sur la machine. S'il ne répond pas, ou si le CRM ne sait plus lire son secret, elles sont quand même faites sur la machine, base système comprise. L'écran dit pourquoi, et elles partent dès que c'est réparé. Il en faut un par CRM : un espace déjà utilisé par un autre est refusé. Quand on en change, les sauvegardes encore sur la machine partent vers le nouveau ; celles de l'ancien y restent, à effacer chez l'hébergeur.
- **Elles ne sont pas chiffrées par le CRM** et contiennent de vraies données personnelles : choisir un espace privé, dans un pays qui convient, et activer le chiffrement chez l'hébergeur. Elles ne se téléchargent jamais depuis le CRM.
- **`CRM_SECRET_KEY` n'est dans aucune sauvegarde.** En garder une copie ailleurs : sans elle, il faudra saisir de nouveau les mots de passe et les clés des services reliés.

### Remettre le CRM sur une machine neuve

Il faut la même `CRM_SECRET_KEY` qu'avant, et cinq valeurs du second emplacement : son adresse, le nom de son espace, sa région, l'identifiant de sa clé et le secret de cette clé. **Les noter ailleurs à l'avance** : sans l'ancienne machine, l'écran « Sauvegardes » ne peut plus les montrer, et le secret n'y est jamais montré.

Si l'ancienne machine marche encore, y arrêter le CRM d'abord : les deux écriraient dans le même espace.

1. Installer le CRM sans le démarrer. Prendre le dépôt, et poser à côté de `docker-compose.yml` un fichier `.env` avec les mêmes noms que dans `deploy/komodo/uat.toml` :

   | Nom | Valeur |
   |---|---|
   | `IMAGE_TAG` | `uat` |
   | `APP_PORT` | Le port du CRM sur la machine |
   | `PUBLIC_URL` | L'adresse du CRM, la même qu'avant si elle ne change pas |
   | `SECRET_KEY` | La `CRM_SECRET_KEY` d'avant, 64 caractères hexadécimaux |
   | `POSTGRES_PASSWORD`, `CRM_DATABASE_PASSWORD` | En hexadécimal. Ils peuvent être nouveaux : `openssl rand -hex 24` |
   | `COMPOSE_PROFILES`, `REPORTS_PORT`, `REPORTS_URL`, `REPORTS_SECRET` | Seulement si Superset servait avant : voir « Superset ». Ses rapports reviennent avec la base système |

   Puis lancer seulement sa base :

   ```bash
   docker compose up -d --wait postgres
   ```
2. Donner le secret du stockage par la variable `CRM_STORAGE_SECRET`, pour qu'il ne reste pas dans l'historique du terminal. Cette commande attend qu'on le colle, sans l'afficher :

   ```bash
   read -rs CRM_STORAGE_SECRET && export CRM_STORAGE_SECRET
   ```
3. Remettre les sauvegardes. Si le stockage est sur le réseau interne, ajouter `--allow-private-network` à la fin :

   ```bash
   docker compose run --rm -e CRM_STORAGE_SECRET app rebuild --storage https://s3.exemple.eu --bucket sauvegardes --region eu-west --key-id ma-cle
   ```
4. La commande dit ce qu'est devenue chaque entreprise. Elle peut être relancée : une base déjà remise n'est pas touchée. Si une entreprise était sur un autre serveur de bases, il doit être joignable.
5. Démarrer le CRM :

   ```bash
   docker compose up -d
   ```

**Si la commande s'arrête**, elle dit la cause probable. La corriger et relancer la même commande.

**La clé est vérifiée** avant de remettre la première entreprise. Si `SECRET_KEY` n'est pas celle d'avant, la commande s'arrête : mettre la bonne dans `.env`, puis relancer. Si elle est vraiment perdue, ajouter `--secret-key-lost` : les données reviennent, et la commande donne la liste de ce qu'il faut saisir de nouveau, à commencer par le secret du second emplacement. Une entreprise placée sur un autre serveur de bases attend alors que le mot de passe de ce serveur soit saisi de nouveau.

Chacun se reconnecte comme avant et retrouve les données de la dernière nuit. Les copies d'environnement sont perdues, mais leurs versions restent. **Une personne anonymisée depuis cette nuit-là est à anonymiser de nouveau** : la base système vient de la même nuit et ne le sait pas.

## Tests

```bash
cargo test --workspace
```

```bash
(cd web && npm run lint && npm test && npm run build)
```

```bash
cargo build && (cd web && npx playwright install chromium && npm run e2e)
```

`DATABASE_URL` doit être défini. Chaque test Rust crée sa propre base système temporaire ; les bases de ses entreprises sont supprimées au lancement suivant. La dernière commande essaie les écrans dans un navigateur, avec le vrai programme et une base `crm_e2e` recréée à chaque fois ; elle utilise `psql`. Les copies d'environnement ont besoin de `supabase` et `greenmask`, que `docker/tools.sh /usr/local/bin` installe, et des programmes `pg_dump` et `pg_restore`, de la même version que le serveur : plus anciens, ils refusent de le lire ; plus récents, ils peuvent refuser d'y remettre une sauvegarde. Le CRM prend dans `PATH` ceux de la version la plus proche ; son image a la 16 et la 17.

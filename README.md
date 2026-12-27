# CRM

CRM modulaire et multi-entreprises, en Rust et PostgreSQL. Il se construit bloc par bloc, comme un ERP : chaque module se branche sur les précédents.

L'analyse des solutions existantes et les prochaines étapes sont dans la [feuille de route](docs/feuille-de-route.md).

## Organisation

| Dossier | Rôle |
|---|---|
| `crates/kernel` | Le noyau : entreprises utilisatrices (*tenants*), personnes, rôles, connexion, base de données, journal des événements, branchement des modules |
| `crates/modules/schemas` | Les structures de données personnalisées, réutilisables par tous les modules |
| `crates/modules/accounts` | Les sociétés clientes : fiche, propriétés personnalisées, adresses, groupes, archivage, historique |
| `crates/app` | Le programme `crm`, qui assemble le tout |

## Démarrer

```bash
docker compose up -d
```

```bash
export DATABASE_URL=postgres://crm:crm@localhost:5432/crm
```

```bash
cargo run -- create-tenant "Mon entreprise"
```

```bash
cargo run -- invite-admin <id-affiché> vous@exemple.fr
```

```bash
cargo run -- serve
```

La base se met à jour toute seule au démarrage. L'invitation affichée sert à créer votre compte, avec `POST /api/auth/invitation`.

Autres commandes : `create-token <entreprise> <nom>` et `revoke-token <entreprise> <jeton>` pour relier un autre logiciel, `reset-password <e-mail>` pour quelqu'un qui a perdu son mot de passe.

## Connexion et droits

Une personne a un seul compte, et peut accéder à plusieurs entreprises avec un rôle dans chacune.

| Qui appelle | En-têtes |
|---|---|
| Une personne connectée | `Authorization: Bearer ses_…` et `X-Tenant: <entreprise>` |
| Un autre logiciel | `Authorization: Bearer crm_…` (accès complet à une seule entreprise) |

| Appel | Effet |
|---|---|
| `POST /api/auth/login` | Se connecter : `email`, `password`. Donne le jeton (7 jours) et la liste des entreprises |
| `POST /api/auth/invitation` | Accepter une invitation : `token`, `password`, `name`. Si le compte existe déjà, donner son mot de passe actuel |
| `GET /api/auth/me`, `POST /api/auth/logout` | Son compte, se déconnecter |
| `PUT /api/auth/password` | Changer de mot de passe (`current`, `new`). Ferme les autres connexions |
| `GET /api/users`, `PUT /api/users/{id}` | Membres, changer un accès : `role_id`, `active` |
| `GET`, `POST /api/users/invitations`, `DELETE …/{id}` | Inviter : `email`, `role_id`. Le jeton renvoyé est à transmettre à la personne, valable 7 jours |
| `GET`, `POST /api/roles`, `PUT /api/roles/{id}` | Rôles : `name`, `permissions` |
| `GET /api/permissions` | Droits proposés par les modules installés |

- Seuls les administrateurs gèrent les membres et les rôles. Il en reste toujours au moins un.
- Un changement de rôle ou un retrait d'accès prend effet immédiatement.
- Après 10 mots de passe faux en 15 minutes, l'adresse est bloquée jusqu'à la fin de ce délai.

### Connexion avec un service externe (OpenID Connect)

Google, Microsoft, Keycloak, etc. sont déclarés dans un fichier, donné par `serve --oidc-config` ou `CRM_OIDC_CONFIG`. Il contient des secrets : ne pas le mettre dans Git.

```json
{
  "redirect_url": "https://crm.exemple.fr/connexion",
  "providers": [
    { "id": "google", "name": "Google", "issuer": "https://accounts.google.com",
      "client_id": "…", "client_secret": "…" }
  ]
}
```

| Appel | Effet |
|---|---|
| `GET /api/auth/providers` | Services proposés |
| `POST /api/auth/oidc/start` | Commencer : `provider`, et `invitation` pour créer son compte. Donne l'adresse où envoyer la personne et un `flow_token` à garder dans le navigateur |
| `POST /api/auth/oidc/link` | Lier un service à son compte, une fois connecté : `provider` |
| `POST /api/auth/oidc/finish` | Terminer, au retour sur `redirect_url` : `state`, `code`, `flow_token` |

Un compte existant n'est jamais relié tout seul parce que l'e-mail est le même : son propriétaire doit le lier lui-même. Sinon, quelqu'un qui obtient cette adresse chez un fournisseur prendrait le compte.

## API

| Appel | Effet |
|---|---|
| `GET /health` | État du serveur (sans jeton) |
| `GET /api/modules` | Modules installés |
| `GET /api/accounts` | Liste. Filtres : `search`, `status`, `assigned_user_id`, `archived`, `limit`, `offset` |
| `POST /api/accounts` | Créer. Obligatoires : `name`, `status` (`prospect`, `customer`, `inactive`). `assigned_user_id` : le membre responsable |
| `GET /api/accounts/{id}` | Fiche et adresses. Avec `?at=2026-12-27T14:00:00Z` : telles qu'elles étaient à cette date |
| `PUT /api/accounts/{id}` | Remplacer la fiche : `{ "version": 1, "account": { … } }`. Un champ absent est vidé. Refusé (409) si quelqu'un l'a modifiée depuis |
| `POST /api/accounts/{id}/archive`, `/restore` | Archiver, restaurer |
| `GET /api/accounts/{id}/history` | 100 derniers changements, avec chaque ligne avant et après |
| `POST /api/accounts/{id}/addresses` | Ajouter une adresse (`billing`, `shipping`, `other`) |
| `PUT`, `DELETE /api/accounts/{id}/addresses/{id}` | Modifier, retirer une adresse |

### Propriétés personnalisées

Chaque entreprise définit ses propres structures, sans toucher au code. Il y a un seul schéma par table et par entreprise :

```
accounts.accounts          schemas.schemas (target = "accounts")
        ▲                          ▲
        │                   schemas.fields
        │                          ▲
        └── accounts.account_extended_values
            (une ligne par société et par propriété)
```

| Appel | Effet |
|---|---|
| `PUT /api/accounts/schema` | Obtenir le schéma des sociétés, créé au premier appel |
| `GET`, `POST /api/schemas` | Lister (`archived`), créer une structure à imbriquer : `{ "name": "Site" }` |
| `GET`, `PUT /api/schemas/{id}` | Schéma et ses propriétés, renommer |
| `POST /api/schemas/{id}/fields` | Ajouter une propriété : `key`, `label`, `type`, `multiple`, `required`, `options`, `nested_schema_id`, `position` |
| `PUT /api/schemas/{id}/fields/{id}` | Modifier `label`, `required`, `options`, `position` |
| `POST …/archive`, `…/restore` | Archiver, restaurer un schéma ou une propriété |

Types : `text`, `number`, `boolean`, `date`, `choice` (parmi `options`) et `object` (une structure décrite par un autre schéma). Avec `multiple`, la valeur est une liste.

Une société donne ses valeurs dans `extended` :

```json
{ "name": "ACME", "status": "customer",
  "extended": { "effectif": 120, "sites": [{ "ville": "Lyon" }] } }
```

- La clé, le type et la structure d'une propriété ne changent plus après sa création. Pour en changer, archiver la propriété et en créer une autre.
- Archiver une propriété la masque sans perdre ses valeurs.
- Si un schéma évolue, les valeurs déjà enregistrées restent acceptées tant qu'on ne les modifie pas. Une propriété devenue obligatoire est demandée à la prochaine modification de la fiche.

### Suivi des changements

La base de données écrit elle-même la trace de chaque changement, dans la même transaction :

| Table | Contenu |
|---|---|
| `kernel.events` | Pourquoi : « société modifiée », par qui, quand |
| `kernel.tracking` | Quoi : la table, l'identifiant de la ligne, l'action |
| `<table>_history` | Le contenu de la ligne après le changement |

Les trois sont reliées par `operation_id`. Ces tables refusent toute modification ou suppression, et une écriture sans auteur connu est refusée.

## Ajouter un module

1. Créer `crates/modules/<nom>` et y implémenter `crm_kernel::Module`, sur le modèle de `accounts`.
2. L'ajouter à la liste de `crates/app/src/lib.rs`.

Règles à respecter :

- **Ses propres tables** : un module range ses tables dans le schéma PostgreSQL qui porte son nom et ne lit jamais celles d'un autre.
- **Les autres modules** : les déclarer dans `dependencies()` et appeler leurs fonctions publiques, par exemple `crm_accounts::find`, dans la même transaction.
- **Isolation** : chaque table a une colonne `tenant_id` et appelle `kernel.protect_table`. Sinon, le programme refuse de démarrer.
- **Liens entre tables** : une clé étrangère vers l'identifiant d'une dépendance déclarée est permise. Toujours inclure `tenant_id` dans les clés étrangères, car PostgreSQL ne leur applique pas l'isolation.
- **Propriétés personnalisées** : créer une table de valeurs, puis utiliser `crm_schemas::ensure`, `for_target` et `Definition::validate`, comme `accounts`.
- **Suivi** : chaque table a une colonne `id` et appelle `kernel.track_table`, qui crée sa table d'historique. Sinon, le programme refuse de démarrer.
- **Droits** : les déclarer dans `permissions()`, sous la forme `<module>.<action>`. Chaque transaction demande le sien : `db.begin(&ctx, DROIT)`.
- **Personnes** : pour désigner un membre, clé étrangère vers `kernel.memberships (tenant_id, user_id)`.
- **Événements** : chaque opération enregistre sa raison avec `events::record`.
- **Anciennes versions** : une colonne ajoutée plus tard est absente des historiques plus anciens, le code qui les relit doit l'accepter.
- **Migrations** : ne jamais modifier une migration déjà livrée, en ajouter une nouvelle. Pour changer des données, appeler d'abord `kernel.migrate_as_tenant` pour chaque entreprise.

## Tests

```bash
cargo test --workspace
```

`DATABASE_URL` doit être défini ; chaque test crée sa propre base temporaire.

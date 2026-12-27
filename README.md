# CRM

CRM modulaire et multi-entreprises, en Rust et PostgreSQL. Il se construit bloc par bloc, comme un ERP : chaque module se branche sur les précédents.

L'analyse des solutions existantes et les prochaines étapes sont dans la [feuille de route](docs/feuille-de-route.md).

## Organisation

| Dossier | Rôle |
|---|---|
| `crates/kernel` | Le noyau : entreprises utilisatrices (*tenants*), accès, base de données, journal des événements, branchement des modules |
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
cargo run -- create-token <id-affiché> "poste de dev"
```

```bash
cargo run -- serve
```

La base se met à jour toute seule au démarrage. Le jeton n'est affiché qu'une fois ; il s'envoie dans l'en-tête `Authorization: Bearer <jeton>`.

## API

| Appel | Effet |
|---|---|
| `GET /health` | État du serveur (sans jeton) |
| `GET /api/modules` | Modules installés |
| `GET /api/accounts` | Liste. Filtres : `search`, `status`, `archived`, `limit`, `offset` |
| `POST /api/accounts` | Créer. Obligatoires : `name`, `status` (`prospect`, `customer`, `inactive`) |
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
- **Événements** : chaque opération enregistre sa raison avec `events::record`.
- **Anciennes versions** : une colonne ajoutée plus tard est absente des historiques plus anciens, le code qui les relit doit l'accepter.
- **Migrations** : ne jamais modifier une migration déjà livrée, en ajouter une nouvelle. Pour changer des données, appeler d'abord `kernel.migrate_as_tenant` pour chaque entreprise.

## Tests

```bash
cargo test --workspace
```

`DATABASE_URL` doit être défini ; chaque test crée sa propre base temporaire.

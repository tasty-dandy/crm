# CRM

CRM modulaire et multi-entreprises, en Rust et PostgreSQL. Il se construit bloc par bloc, comme un ERP : chaque module se branche sur les précédents.

## Organisation

| Dossier | Rôle |
|---|---|
| `crates/kernel` | Le noyau : entreprises utilisatrices (*tenants*), accès, base de données, journal des événements, branchement des modules |
| `crates/modules/accounts` | Les sociétés clientes : fiche, adresses, groupes, archivage, historique |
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
| `GET /api/accounts/{id}` | Fiche et adresses |
| `PUT /api/accounts/{id}` | Remplacer la fiche : `{ "version": 1, "account": { … } }`. Un champ absent est vidé. Refusé (409) si quelqu'un l'a modifiée depuis |
| `POST /api/accounts/{id}/archive`, `/restore` | Archiver, restaurer |
| `GET /api/accounts/{id}/history` | 100 derniers changements |
| `POST /api/accounts/{id}/addresses` | Ajouter une adresse (`billing`, `shipping`, `other`) |
| `PUT`, `DELETE /api/accounts/{id}/addresses/{id}` | Modifier, retirer une adresse |

## Ajouter un module

1. Créer `crates/modules/<nom>` et y implémenter `crm_kernel::Module`, sur le modèle de `accounts`.
2. L'ajouter à la liste de `crates/app/src/lib.rs`.

Règles à respecter :

- **Ses propres tables** : un module range ses tables dans le schéma PostgreSQL qui porte son nom et ne lit jamais celles d'un autre.
- **Les autres modules** : les déclarer dans `dependencies()` et appeler leurs fonctions publiques, par exemple `crm_accounts::find`, dans la même transaction.
- **Isolation** : chaque table a une colonne `tenant_id` et appelle `kernel.protect_table`. Sinon, le programme refuse de démarrer.
- **Liens entre tables** : inclure `tenant_id` dans les clés étrangères, car PostgreSQL ne leur applique pas l'isolation.
- **Historique** : chaque changement enregistre un événement avec `events::record`.
- **Migrations** : ne jamais modifier une migration déjà livrée, en ajouter une nouvelle.

## Tests

```bash
cargo test --workspace
```

`DATABASE_URL` doit être défini ; chaque test crée sa propre base temporaire.

# CRM

Présentation, commandes et règles des modules : `README.md`. Décisions et étapes : `docs/feuille-de-route.md`.

## Règles de workflow

### Livraison Komodo
Pousser sur `dev` livre la stack `crm-dev` : GitHub prévient Komodo, et le serveur
construit l'image lui-même. `main` livre `crm-uat` : GitHub Actions publie l'image, puis
Komodo redéploie. N'y fusionner que sur demande explicite de l'humain. Rien ne se modifie à la main dans Komodo : tout passe par
`deploy/komodo/dev.toml` et `deploy/komodo/uat.toml`, qui gardent les mêmes clés.
AVANT de créer ou modifier `deploy/komodo/`, `docker-compose.yml` ou `build-app.yml`, lis
dans docflow (workspace `globals`, bloc `documentation`) « STANDARD — Livraison Komodo :
environnements dev et uat (procédure) ».

# CRM

Présentation, commandes et règles des modules : `README.md`. Décisions et étapes : `docs/feuille-de-route.md`.

## Règles de workflow

### Livraison Komodo
Pousser sur `dev` livre la stack `crm-dev` : GitHub publie les images, puis Komodo
redéploie. `main` livre `crm-uat` de la même façon, et n'y fusionne que sur demande
explicite de l'humain. Rien ne se modifie à la main dans Komodo : tout passe par
`deploy/komodo/crm.toml` et `deploy/komodo/crm-uat.toml`, qui gardent les mêmes clés.
AVANT de créer ou modifier `deploy/komodo/`, `docker-compose.yml` ou `build-app.yml`, lis
dans docflow (workspace `globals`, bloc `documentation`) « STANDARD — Livraison Komodo :
environnements dev et uat (procédure) ».

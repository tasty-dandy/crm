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

### Tests
- **PR vers `dev`** : GitHub ne joue que la partie rapide, en 3 minutes environ : format,
  clippy, lint, build des écrans et tests unitaires. Attends qu'elle soit verte pour fusionner.
- **`dev`** : après chaque push, Komodo joue la suite complète. Un échec ouvre une issue
  `tests-en-echec`, qu'un autre Claude Code corrige : n'y touche pas. Reprends le dernier
  `dev` avant de pousser, il peut contenir ses corrections.
- **`main`** : la suite complète, avant et après la fusion. `main` ne doit jamais être cassé.
  `dev`, s'il est cassé, on répare.

**Un test unitaire n'utilise ni base de données, ni réseau, ni navigateur.** Où mettre un test :
- sans base : à côté du code, dans `src/` (`#[cfg(test)]`), ou en `*.test.ts` pour les écrans ;
- avec une base : dans `crates/app/tests/api/` ;
- dans le navigateur : dans `web/e2e/`.

### Écrans et API
**Une action (bouton, entrée de menu, champ d'une grille) n'est écrite qu'à un seul endroit, sur le
serveur.** L'écran la dessine, l'API la rend. Ce qui modifie quelque chose passe par
`perform(action, …)`, avec une action donnée par le serveur : un test échoue sinon
(`web/src/writes/`). N'ajoute jamais rien à sa liste d'attente. Détail : « Boutons et actions »
dans le README.

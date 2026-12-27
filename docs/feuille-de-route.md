# Analyse et feuille de route

Rédigé le 27 décembre 2026, à partir du code d'[EspoCRM](https://github.com/espocrm/espocrm/tree/9e48c3dc3875b13d3398de314551e6d269116b47) et de [Dolibarr](https://github.com/dolibarr/dolibarr/tree/e8c31994eda622f93300fcf488fa80e77473c886).

Ces deux logiciels sont sous licences AGPL et GPL, le nôtre sous licence MIT : on s'inspire de leurs idées, on ne copie pas leur code.

## 1. La modularité

| Sujet | EspoCRM | Dolibarr | Notre choix |
|---|---|---|---|
| **Module** | Un dossier de code, avec des fichiers JSON qui décrivent les objets, les écrans et les droits | Une classe par module, qui déclare ses droits, ses menus et ses tables. 97 classes dans le cœur | Un module Rust avec ses tables, ses règles et son API |
| **Dépendances** | Un simple ordre de chargement entre modules | `depends` et `requiredby` : activer un module active ceux dont il a besoin | Dépendances déclarées et vérifiées au démarrage ✅ |
| **Réagir à un changement** | Des *hooks* avant et après l'enregistrement | Des *triggers* nommés, comme `COMPANY_CREATE` | Des événements nommés, comme `account.created` ✅ |
| **Propriétés personnalisées** | Une vraie colonne ajoutée à la table | Une table `societe_extrafields` à côté, avec une colonne par propriété | Une table de valeurs, une ligne par propriété ✅ |
| **Portée des propriétés** | Une définition par type d'objet | Une définition par type d'objet (`elementtype`) et par société | **Un schéma par table et par entreprise**, à corriger (étape 1) |
| **Plusieurs entreprises** | Non prévu : une installation par entreprise | Une colonne `entity`, avec un filtre à écrire dans chaque requête et un module complémentaire | Isolation faite par la base ✅ |

**Ce qu'on retient**

- **De Dolibarr** : chaque module déclare ses propres droits d'accès. C'est à ajouter à notre contrat de module (étape 2).
- **D'EspoCRM** : les droits à trois niveaux, « tout / mon équipe / mes fiches ».
- **Des deux** : un seul schéma de propriétés par type d'objet.

**Ce qu'on évite**

- **Ajouter une colonne par propriété personnalisée.** Dans une base partagée, la propriété d'une entreprise modifierait la table de toutes les autres.
- **Filtrer les entreprises à la main.** Un seul oubli suffit pour montrer les données d'un autre.
- **La table fourre-tout.** Dans Dolibarr, `societe` sert de client, de prospect et de fournisseur, et une opportunité est un projet avec une case cochée. C'est difficile à faire évoluer.

## 2. Les utilisateurs d'une entreprise

EspoCRM relie des utilisateurs, des équipes et des rôles. Dolibarr utilise des utilisateurs, des groupes et des droits un par un.

**Proposition** : séparer la personne de son accès.

| Table | Contenu |
|---|---|
| `users` | La personne : nom, e-mail (unique), mot de passe chiffré |
| `memberships` | Son accès à une entreprise : rôle, actif ou non |
| `roles` | Les droits, par module : lire, créer, modifier, archiver |
| `sessions` | Les connexions ouvertes, qu'on peut couper |

Une même personne peut ainsi accéder à plusieurs entreprises avec un seul compte, par exemple un comptable externe. Le prévoir maintenant coûte peu, l'ajouter ensuite oblige à fusionner des comptes.

- `users` est la seule table commune à toutes les entreprises. Elle appartient donc au noyau, comme les jetons d'accès.
- Les équipes, et le niveau « mon équipe », viendront quand le besoin apparaîtra.
- Les jetons d'API restent, pour les connexions entre logiciels.

## 3. Accounts, Contacts, Leads, Opportunités

| Objet | EspoCRM | Dolibarr |
|---|---|---|
| **Account** | Type, secteur, site, e-mail, téléphone, 2 adresses, description, responsable, équipes | Table `societe`, très large : comptabilité, remises, SIREN, prospect, client, fournisseur |
| **Contact** | Civilité, nom, fonction, e-mail, téléphone, « ne pas appeler ». Lié à **plusieurs sociétés**, avec un rôle pour chacune | Lié à **une société principale**, avec des rôles par document |
| **Lead** | Objet à part : statut, source, puis **conversion** en Account, Contact et Opportunité, avec recherche de doublons | N'existe pas à part : c'est un projet avec un montant et un statut |
| **Opportunité** | Montant, étape, probabilité, date de clôture prévue, contacts avec un rôle | Un projet : montant, pourcentage, étapes dans une table |

**Proposition** : suivre le découpage d'EspoCRM, plus clair.

```
Lead ──conversion──▶ Account ◀──▶ Contact   (plusieurs à plusieurs, avec un rôle)
        ├─────────▶ Contact          ▲
        └─────────▶ Opportunité ─────┘       (décideur, prescripteur…)
                        │
                        └──▶ Étape d'un pipeline (réglable par entreprise)
```

- **Account** : il manque le responsable, l'e-mail, une description et la source.
- **Lead ou société prospect ?** Un lead est une piste pas encore vérifiée. Une société « prospect » est vérifiée, mais n'a encore rien acheté.
- **Étapes** : chaque entreprise vend à sa manière, elles sont donc dans une table et non dans le code.
- **Montants** : toujours enregistrés avec leur devise, et sans arrondi.

## 4. L'historique et le suivi des changements

### Ce que font les autres

- **EspoCRM** enregistre l'avant et l'après, mais seulement pour les champs marqués « audités » et les objets où le suivi est activé.
- **Dolibarr** ajoute une ligne de texte dans l'agenda (« société modifiée »). Il a en plus un journal infalsifiable, réservé surtout aux factures, paiements et dons.

Dans les deux cas, c'est le programme qui écrit la trace : un oubli dans le code et le changement est perdu.

### Event sourcing ou suivi des changements ?

Ce sont deux choses différentes :

| | Event sourcing strict | Tables + suivi complet |
|---|---|---|
| **La vérité est dans** | La liste des événements | Les tables habituelles |
| **Les tables sont** | Recalculées à partir des événements | Lues et écrites directement |
| **Historique complet** | Oui | Oui |
| **Retrouver une fiche à une date** | Oui | Oui |
| **Complexité** | Forte, sur chaque bloc | Faible |
| **Effacer une personne (RGPD)** | Difficile | Possible avec une procédure dédiée |

La structure demandée, une table `Tracking` et des tables d'historique, correspond à la deuxième colonne. **C'est celle que nous retenons** : elle donne les mêmes réponses, avec beaucoup moins de complexité. Un module précis pourra passer à l'event sourcing strict si un besoin réel apparaît.

### La structure

Trois niveaux, reliés par un même numéro d'opération :

| Table | Question | Exemple |
|---|---|---|
| `kernel.events` (existe) | **Pourquoi ?** | Marie a modifié la société ACME |
| `kernel.tracking` | **Quoi ?** | Table `accounts.accounts`, ligne `01a2…`, modification |
| `accounts.accounts_history` | **Quel contenu ?** | L'état complet de la ligne après le changement |
| `accounts.account_extended_values_history` | **Quel contenu ?** | L'état de la propriété après le changement |

`kernel.tracking` contient : numéro, entreprise, opération, date, utilisateur, table, identifiant de la ligne, action (ajout, modification, suppression).

### Les règles

- **C'est la base qui écrit la trace**, pas le programme : on ne peut donc pas l'oublier. Un essai sur PostgreSQL 16 a confirmé le principe.
- **Tout ou rien** : le changement et sa trace sont enregistrés ensemble.
- **Rien sans auteur** : une écriture sans opération connue est refusée.
- **L'historique ne se modifie pas.** Seule la procédure d'effacement RGPD y a accès.
- **Aucune table oubliée** : le programme refuse de démarrer si une table de module n'est pas suivie, comme il le fait déjà pour l'isolation.
- **Contenu en JSON** : ajouter une colonne à une table n'oblige pas à modifier son historique.

### Ce que cela change dans le code actuel

- Chaque ligne doit avoir un identifiant unique : `account_extended_values` n'en a pas encore.
- Enregistrer une fiche réécrit aujourd'hui toutes ses propriétés. Il faudra n'écrire que celles qui changent, sinon l'historique se remplit de faux changements.
- `kernel.events` ne contiendra plus la copie de la fiche, devenue inutile.

## 5. La feuille de route

| | Étape | Contenu | Terminé quand |
|---|---|---|---|
| ✅ | **Socle** | Noyau, isolation, Account, propriétés personnalisées | Fait |
| 1 | **Suivi et schéma par table** | `tracking`, tables d'historique, un seul schéma par table et par entreprise | On peut afficher une fiche telle qu'elle était à une date donnée |
| 2 | **Utilisateurs** | Personnes, accès, rôles, connexion, droits déclarés par module. Responsable sur Account | Chaque changement porte le nom d'une vraie personne |
| 3 | **Premiers écrans** | Connexion, liste et fiche des sociétés, historique, réglage des propriétés | Le CRM s'utilise sans passer par l'API |
| 4 | **Contacts** | Contacts, liens avec les sociétés et rôles, effacement RGPD | Une société affiche ses contacts |
| 5 | **Opportunités** | Pipelines, étapes, montants, tableau de suivi | On voit les ventes en cours et leur montant |
| 6 | **Leads** | Leads, doublons, conversion | Un lead devient société, contact et opportunité en une action |
| 7 | **Ensuite, selon le besoin** | Activités (appels, rendez-vous, tâches), recherche sur les propriétés, import et export, devis | À décider |

**Pourquoi cet ordre**

- **Le suivi d'abord** : un historique ne se rattrape pas, et chaque table créée ensuite en profitera automatiquement.
- **Les utilisateurs avant les écrans** : sinon, il faudrait reprendre tous les écrans pour y ajouter la connexion.
- **Les leads en dernier** : leur conversion crée une société, un contact et une opportunité, qui doivent déjà exister.
- À partir de l'étape 4, chaque bloc est livré avec ses écrans.

**Pas encore étudié** : le dessin des écrans, l'envoi d'e-mails (invitations, mot de passe oublié), la durée de conservation de l'historique, l'hébergement et les sauvegardes.

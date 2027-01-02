# Analyse et feuille de route

Rédigé le 27 décembre 2026, à partir du code d'[EspoCRM](https://github.com/espocrm/espocrm/tree/9e48c3dc3875b13d3398de314551e6d269116b47) et de [Dolibarr](https://github.com/dolibarr/dolibarr/tree/e8c31994eda622f93300fcf488fa80e77473c886).

Ces deux logiciels sont sous licences AGPL et GPL, le nôtre sous licence MIT : on s'inspire de leurs idées, on ne copie pas leur code.

## 1. La modularité

| Sujet | EspoCRM | Dolibarr | Notre choix |
|---|---|---|---|
| **Module** | Un dossier de code, avec des fichiers JSON qui décrivent les objets, les écrans et les droits | Une classe par module, qui déclare ses droits, ses menus et ses tables. 97 classes dans le cœur | Un module Rust avec ses tables, ses règles et son API |
| **Dépendances** | Un simple ordre de chargement entre modules | `depends` et `requiredby` : activer un module active ceux dont il a besoin | Dépendances déclarées et vérifiées au démarrage ✅ |
| **Réagir à un changement** | Des *hooks* avant et après l'enregistrement | Des *triggers* nommés, comme `COMPANY_CREATE` | Des événements nommés, comme `account.created` ✅ |
| **Propriétés personnalisées** | Une vraie colonne ajoutée à la table | Une table `societe_extrafields` à côté, avec une colonne par propriété | Une vraie colonne, dans la base de l'entreprise ✅ |
| **Portée des propriétés** | Une définition par type d'objet | Une définition par type d'objet (`elementtype`) et par société | **Un schéma par table et par entreprise** ✅ |
| **Plusieurs entreprises** | Non prévu : une installation par entreprise | Une colonne `entity`, avec un filtre à écrire dans chaque requête et un module complémentaire | **Une base par entreprise**, et une base système commune ✅ |

**Ce qu'on retient**

- **De Dolibarr** : chaque module déclare ses propres droits d'accès. C'est repris dans notre contrat de module.
- **D'EspoCRM** : les droits à trois niveaux, « tout / mon équipe / mes fiches ».
- **Des deux** : un seul schéma de propriétés par type d'objet.

**Ce qu'on évite**

- **Filtrer les entreprises à la main.** Un seul oubli suffit pour montrer les données d'un autre.
- **Mettre toutes les entreprises dans une base.** La propriété de l'une modifierait la table de toutes les autres, et on ne pourrait ni copier, ni sauvegarder, ni déplacer une seule entreprise. C'était notre premier choix, abandonné le 28 décembre 2026.
- **La table fourre-tout.** Dans Dolibarr, `societe` sert de client, de prospect et de fournisseur, et une opportunité est un projet avec une case cochée. C'est difficile à faire évoluer.

## 2. Les utilisateurs d'une entreprise

EspoCRM relie des utilisateurs, des équipes et des rôles. Dolibarr utilise des utilisateurs, des groupes et des droits un par un.

**Décision** : une personne peut accéder à plusieurs entreprises. On sépare donc la personne de son accès.

| Table | Contenu |
|---|---|
| `users` | La personne : nom, e-mail (unique), mot de passe chiffré |
| `accesses` | Les entreprises où elle peut entrer |
| `members` | Son profil dans une entreprise, dans la base de celle-ci |
| `profiles` | Ce qu'un membre reçoit en une fois : un rôle, une équipe s'il en a une, des presets, et d'autres facettes plus tard |
| `teams` | Les équipes de l'entreprise |
| `roles` | Les droits déclarés par les modules, par exemple : voir, modifier, archiver les sociétés |
| `invitations` | Les accès proposés, pas encore acceptés |
| `oidc_providers` | Les services de connexion externes déclarés par l'entreprise |
| `user_identities` | Les comptes externes (OpenID Connect) liés à la personne |
| `sessions` | Les connexions ouvertes, qu'on peut couper |

Un comptable externe, par exemple, suit ainsi plusieurs entreprises avec un seul compte.

- Connexion par e-mail et mot de passe, ou avec un service externe (OpenID Connect). Chaque entreprise déclare les siens, et ils n'ouvrent que cette entreprise.
- La personne et ses connexions sont communes à toutes les entreprises. Ces tables appartiennent donc au noyau, dans la base système.
- Une personne est dans l'équipe de son profil. Un rôle dit, par type de fiche, s'il les montre toutes, celles de l'équipe, ou seulement les siennes.
- Un preset donne des valeurs de départ à ce qu'on crée. Il se construit à côté des objets, et c'est le profil qui dit qui peut s'en servir et lequel s'applique d'office. Il remplit les formulaires, et les fiches créées par un import qui l'a choisi. L'API n'en applique aucun.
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
| **Effacer une personne (RGPD)** | Difficile | Possible avec une procédure dédiée, qui anonymise |

La structure demandée, une table `Tracking` et des tables d'historique, correspond à la deuxième colonne. **C'est celle que nous retenons** : elle donne les mêmes réponses, avec beaucoup moins de complexité. Un module précis pourra passer à l'event sourcing strict si un besoin réel apparaît.

### La structure

Trois niveaux, reliés par un même numéro d'opération :

| Table | Question | Exemple |
|---|---|---|
| `kernel.events` | **Pourquoi ?** | Marie a modifié la société ACME |
| `kernel.tracking` | **Quoi ?** | Table `accounts.accounts`, ligne `01a2…`, modification |
| `accounts.accounts_history` | **Quel contenu ?** | L'état complet de la ligne après le changement, propriétés comprises |

`kernel.tracking` contient : numéro, opération, date, auteur, table, identifiant de la ligne, action (ajout, modification, suppression).

### Les règles

- **C'est la base qui écrit la trace**, pas le programme : on ne peut donc pas l'oublier.
- **Tout ou rien** : le changement et sa trace sont enregistrés ensemble.
- **Rien sans auteur** : une écriture sans opération connue est refusée.
- **L'historique ne se modifie pas.** Seule exception : anonymiser une personne, avec une procédure dédiée.
- **Aucune table oubliée** : une base d'entreprise ne s'ouvre pas si une table de module n'est pas suivie.
- **Contenu en JSON** : ajouter une colonne à une table n'oblige pas à modifier son historique.

## 5. La feuille de route

| | Étape | Contenu | Terminé quand |
|---|---|---|---|
| ✅ | **Socle** | Noyau, isolation, Account, propriétés personnalisées | Fait |
| ✅ | **Étape 1 : suivi et schéma par table** | `tracking`, tables d'historique, un seul schéma par table et par entreprise | On peut afficher une fiche telle qu'elle était à une date donnée |
| ✅ | **Étape 2 : utilisateurs** | Personnes, accès, rôles, connexion par mot de passe ou OpenID Connect, droits déclarés par module. Responsable sur Account. Suivi étendu aux tables du noyau (accès, jetons) | Chaque changement porte le nom d'une vraie personne |
| ✅ | **Étape 3 : premiers écrans** | Connexion, liste et fiche des sociétés, historique, réglage des propriétés | Le CRM s'utilise sans passer par l'API |
| ✅ | **Étape 4 : contacts** | Contacts, liés à plusieurs comptes avec une fonction dans chacun. Le téléphone quitte le compte pour le contact, qui a autant d'e-mails et de téléphones que voulu, chacun avec un type choisi par l'administrateur. L'effacement RGPD viendra plus tard | Un compte affiche ses contacts |
| ✅ | **Langues** | Écrans en français, anglais, espagnol, allemand et italien. L'administrateur choisit les cultures ouvertes à son entreprise | Chacun lit le CRM dans sa langue |
| ✅ | **Secteurs d'activité** | Un arbre de secteurs et de sous-secteurs, réglé par l'administrateur, remplace le texte libre. Le filtre sur un secteur trouve aussi ses sous-secteurs | On retrouve tous les comptes d'un secteur |
| ✅ | **Pays** | Un référentiel commun des pays (ISO2, ISO3), de leurs cultures (LCID) et de leurs langues. Le pays d'une adresse y est choisi | Aucune adresse n'a un pays inconnu |
| ✅ | **Jours fériés** | Chaque pays est relié à son calendrier du package calendarium, qui calcule ses jours fériés | L'administrateur global voit les jours fériés d'un pays, année par année |
| ✅ | **Devises** | Chaque pays est relié aux devises qui y ont cours aujourd'hui, la principale en premier : code ISO 4217, symbole, nom et décimales | Chercher « euro » trouve tous les pays qui l'utilisent |
| ✅ | **Évènements** | Un catalogue de ce qui peut arriver, transmis aux modules sans perte et dans l'ordre, avec sa cause et des rappels à une date | Un module peut réagir à ce qui se passe dans un autre |
| ✅ | **Une base par entreprise** | Une base système et une base par entreprise. Les propriétés personnalisées deviennent de vraies colonnes. Départ d'une base neuve | Créer une entreprise crée sa base, et la panne de l'une ne gêne pas les autres |
| ✅ | **Création interrompue** | Le CRM finit seul une création arrêtée en route. Après un échec, la personne réessaie ou abandonne | Un arrêt ou une panne ne laisse ni doublon, ni entreprise à moitié créée |
| ✅ | **Listes de valeurs** | Types d'adresse, d'e-mail, de téléphone et secteurs d'activité dans une seule table. Chaque valeur a une clé qui ne change plus et un nom par langue | Ajouter une liste ne demande plus de nouvelle table |
| ✅ | **Écran Modules** | Un module, ses objets, puis leurs tables, leurs listes et leurs liaisons dans un diagramme. Une grille de propriétés, dans son propre dossier et prête à en sortir, montre et règle ce qui est choisi. Les tables se déplacent, et leur place est la même pour toute l'entreprise. Il remplace l'écran « Propriétés » | On voit d'un coup d'œil comment les données sont rangées, et on les adapte au même endroit |
| ✅ | **Champ relié à une liste** | Une propriété prend ses valeurs dans une liste, existante ou nouvelle, et la fiche en garde la clé. « Une seule » est une colonne, « Plusieurs » une sous-table, et on passe de l'une à l'autre. Le type « Choix » disparaît | Une société crée ses propres listes, et un rapport peut lire toutes les valeurs |
| ✅ | **Champs des tables liées** | Les adresses, les e-mails, les téléphones et le lien entre un contact et un compte reçoivent des champs ajoutés, avec le même code que les objets | « Horaires de livraison » se remplit sur chaque adresse |
| ✅ | **Normes et limites des champs** | Un champ « Texte » suit une norme du CRM (e-mail, SIRET, IBAN…) ou de la société (une regex, un exemple, un message). Un nombre et une date ont des limites. L'écran compte les fiches qui ne les respectent pas, sans les bloquer | « Référence contrat » n'accepte plus que `CT-2026-0042` |
| ✅ | **Nouvelle norme depuis « Modules »** | Un bouton sous les normes de la société, sans passer par un champ | On prépare une norme avant de créer les champs qui la suivent |
| ✅ | **Formats selon le pays** | Un compte a un pays, proposé d'après celui de la société. Il décide du format de son numéro d'entreprise et de son numéro de TVA ; celui d'une adresse décide de son code postal. Huit pays connus, rien n'est vérifié ailleurs, et une ancienne valeur reste | « 732 829 32 » est refusé comme SIREN, avec un exemple |
| ✅ | **Créer un module** | Une personne qui en a le droit crée un module dans un environnement de test et dit de quels autres il a besoin. L'administrateur l'applique en production. | Une société range ses propres objets à part, sans toucher au module de base |
| ✅ | **Créer un objet dans un module** | Un objet a sa table, sa liste, sa fiche, ses droits et son historique, comme un compte. Au départ, seul l'administrateur le voit, et rien ne s'ajoute au menu. Ses champs utilisent les listes de son module et de ceux dont il a besoin | Une société suit ses opportunités sans attendre un développement |
| ✅ | **Widgets et rangement des fiches** | Des widgets réglés par la société (chiffre, informations, liste, tableau, barres, chronologie, étapes), construits dans « Modules » sous les objets, avec un aperçu sur une vraie fiche. « Personnaliser la fiche » les place dans des sections et des onglets, et mène à « Modules » pour en créer un puis revenir | Une société change ce que montre la fiche Account sans développement |
| ✅ | **Formes écrites par la société** | Une société écrit ses propres formes de widget en TypeScript, dans un module : le code, ses places et ce qu'il a le droit de faire, avec un aperçu. Il tourne dans un cadre isolé, sans accès à internet ni à la session. L'administrateur le lit et l'accepte à la mise en production, et seul ce code y tourne | Une société montre ses opportunités en entonnoir sans attendre le CRM |
| ✅ | **Services extérieurs** | Dans un module, une société décrit sans code un appel à un autre site : ce qu'on lui donne, ce qui est envoyé, ce qu'on garde. Il remplit une table pendant la saisie, ou sert à une forme avec du code. Le CRM appelle, avec une clé propre à chaque environnement, et l'administrateur accepte ce qui sort à la mise en production | Une adresse se trouve en tapant quelques lettres, sans attendre un développement |
| ✅ | **Validation d'adresse (RNVP)** | Le CRM propose un service qui trouve les adresses de France pendant la saisie, les valide et garde leur position. Une adresse non reconnue s'enregistre, avec la mention « Non vérifiée ». Une entreprise peut s'en passer ou en choisir un autre | « 12 rue de la pai » devient « 12 Rue de la Paix, 75002 Paris » |
| ✅ | **Une même base pour tous les services** | Un service du CRM ou d'un module a un nom, un contexte s'il en attend un, des champs avec type, obligatoire et norme, et dit s'il peut être défait. Le CRM en propose quatre : « Créer une fiche », « Remplir un champ », « Désigner un responsable », « Déclencher un évènement ». La liste d'un module dit qui propose chacun. Les actions des workflows les appellent | « Créer une fiche » demande les champs d'un ticket ou ceux d'une livraison |
| ✅ | **Composer une page dans un module** | Sous « Pages », une page qui ne part d'aucune fiche : on la crée, on y place les widgets du module et de ceux dont il a besoin, on choisit si elle va dans le menu, sa place et les rôles qui la voient. Elle part en production avec son module | Une société a sa page « Suivi commercial » sans développement |
| ✅ | **Liste des fiches sur une page, branches du menu, liens entre pages** | Il n'y a qu'un type de page : la liste d'un objet s'y pose comme un widget, seule ou avec d'autres. Dans le menu, une page se place sous une entrée ou sous un simple titre, sur un seul niveau. Un lien mène d'une page ou d'une fiche à une autre page, dans le menu ou non | Une société a un titre « Ventes » avec sa liste d'opportunités et son suivi, sans développement |
| ✅ | **Composer la fiche d'un contact** | Sous « Pages » du module de base, « Fiche d'un compte » et « Fiche d'un contact » se composent de la même façon, avec les mêmes sections, onglets et widgets | Une société range la fiche de ses contacts, sans développement |
| ✅ | **Livrer des widgets dans un module** | Un widget est rangé dans un module et arrive avec lui en production, où l'écran dit lesquels sont placés et lesquels restent à placer. Il peut suivre un champ de type lien. Le module retiré, il quitte les fiches ; rétabli, il y reprend sa place. Reste, avec l'import du module d'une autre société : garder les widgets que la société a changés | « Opportunités en cours » sur la fiche d'un compte |
| ✅ | **Données de référence d'un module** | Dans « Modules », un objet a un onglet « Données de référence » : ces fiches arrivent en production avec le module. Celles saisies dans les pages du CRM d'un environnement de test y restent. Une nouvelle version ajoute et corrige, sans toucher aux fiches que la société a changées ou archivées | Un module « Boutique » arrive avec ses produits déjà remplis |
| ✅ | **Tables liées d'une société** | Dans « Modules », une table se lie à un objet de la société, ou à un compte ou un contact depuis un module qui a coché le module de base. Ses lignes se saisissent dans la fiche, avec le même historique | Des « Lignes » sur une opportunité, des « Contrats » sur un compte |
| ✅ | **Lien vers un objet** | Un champ d'un objet de la société mène à une fiche d'un autre objet, cherchée par son nom. S'il manque un objet, l'écran mène à « A besoin de » puis ramène au champ | Le « Compte » d'une opportunité, à ouvrir d'un clic |
| ✅ | **Champ modifiable et référence** | Un champ ajouté change de nom, de contraintes, et de type tant qu'il est vide. Les comptes et les contacts ont aussi des liens vers un objet, à choisir dans une liste ou en cliquant dans le diagramme | Le compte parent d'une filiale |
| ✅ | **Retirer et rétablir un module** | Un module, un objet ou une table liée se supprime dans un environnement de test, avec tout ce qui en dépend. À la mise en production, s'il y a des fiches, on choisit : archiver ou supprimer pour de bon. Ce qui est archivé se regarde et se rétablit, avec ses fiches et les droits des rôles | Une société se sépare d'un module sans rien perdre par erreur |
| ✅ | **Retirer une valeur d'une liste** | Une valeur se retire, avec le nombre de fiches qui l'ont, et se remet. Elle n'est jamais effacée. Les fiches qui l'ont la gardent et disent « À changer », sans rien bloquer | Une société met ses listes à jour sans perdre ce que ses fiches disent |
| ✅ | **Workflows d'un module** | Sous « Workflows », une société règle ce qui démarre un workflow, ses étapes, leurs champs, et ce qui mène de l'une à l'autre : un bouton ou un évènement, avec un guard. Chaque changement est une nouvelle version, et les fiches en cours finissent sur la leur. | Une « Installation » avance d'étape en étape sur la fiche d'un compte |
| ✅ | **Actions d'une étape** | En entrant dans une étape ou en en sortant, un workflow crée des fiches de n'importe quel objet, remplit un champ ou désigne un responsable. Chaque champ dit d'où vient sa valeur. Si une action échoue, rien n'est fait et le CRM dit pourquoi. Restent les textes à trous, les services des modules et les évènements propres | Passer « En cours » crée une livraison et trois tickets reliés |
| ✅ | **Débloquer une fiche dans un workflow** | Avec un droit dédié et une raison, on force une étape dont la condition n'est pas remplie. Un administrateur déplace une fiche vers la nouvelle version, sans relancer d'action. Un tableau dit combien de fiches suivent chaque version | Une installation bloquée par un ticket annulé se termine quand même |
| ✅ | **Dessiner un automatisme** | Dans un module, une société relie des cases sur un schéma ou dans une liste : chaque case appelle un service et a trois suites, dès le départ, réussi et en erreur. Une flèche peut revenir en arrière, un nombre de fois limité | « Accueillir un nouveau client » se règle sans développement |
| ✅ | **Faire tourner un automatisme** | Un évènement, un workflow ou un autre automatisme le lance. Il attend, recommence après une erreur, reprend après un redémarrage et s'arrête s'il tourne en boucle. La fiche montre chaque passage, avec son heure et son résultat, et un administrateur peut l'arrêter. | Un SMS en erreur est renvoyé une heure plus tard, et la fiche du client le dit |
| 5 | **Initialisation d'une société** | Inscription, compte client et ressources, envoi d'e-mails, membres et rôles, mises à jour société par société, limite du total des connexions | Une personne s'inscrit, crée sa société et y fait venir ses collègues, sans aide technique |
| 6 | **Modules et composants graphiques** | Revoir ce qu'est un module, où on le range et comment il s'ajoute. Une nouvelle société a de base les objets Account, Contact et Address. À cadrer | Un module s'ajoute à une société sans toucher aux autres |
| 7 | **Environnements** | Copie d'une société, réglages dans git, mise en production | Un réglage est essayé sur une copie avant d'aller en production |
| 8 | **Personnalisation des objets** | Propriétés, listes et arbres d'un objet, au même endroit | Une société adapte ses fiches sans développement |
| ✅ | **Évènements d'une société** | Un module apporte ses propres évènements, avec des champs réglés comme ceux d'une table, à côté de ceux du CRM. Un workflow démarre dessus, et suit la fiche d'origine ou celle qui lui est reliée. Reste l'action d'étape qui en déclenche un | « Installation demandée » existe une seule fois pour toute l'application |
| ✅ | **Passage d'une valeur à une autre** | Un workflow écoute un champ précis d'une fiche, et au besoin sa valeur d'avant et d'après. Chaque évènement d'une fiche mène au précédent | « Statut passe de Prospect à Client » démarre l'accueil, et changer le nom d'un client ne démarre rien |
| ✅ | **Évènements et suivi** | Les écrans : journal, catalogue des évènements, et ce qui partira tout seul | On voit ce qui s'est passé dans le CRM, et pourquoi |
| ✅ | **Recevoir un message** | Un service webhook a une adresse et un secret dans chaque environnement. Un message dont l'expéditeur est prouvé devient un évènement du journal, avec son contrat, sa version et sa méthode. Non conforme, il est gardé en erreur. Un identifiant calculé dit de quelle commande ou de quel client il parle. Quand l'autre logiciel change de contrat, le service accepte l'ancienne et la nouvelle version, chacune avec ses réglages, jusqu'à ce que l'ancienne soit supprimée | Une commande de la boutique en ligne arrive dans le CRM |
| ✅ | **Ranger un message dans des tables** | Dans un module, une transaction dit ce que devient chaque message d'une méthode : des étapes, chacune dans une table du module, avec un script. Tout est enregistré, ou rien. Les lignes que le message ne donne plus sont gardées ou supprimées, au choix. Une erreur est gardée avec le message, avec son étape et sa raison. Elle retient les messages suivants de la même fiche, jusqu'à ce qu'un administrateur la rejoue ou l'abandonne. Un script peut aussi vérifier les données, avec ses propres messages : une erreur arrête tout, un avertissement reste dans le journal. Un essai sur un message montre ce qui serait écrit, sans rien enregistrer. Un message retrouve ou crée aussi son compte et son contact, par les règles de doublons | Une commande de la boutique devient une fiche et ses lignes, sans développement |
| ✅ | **Formulaires publics** | Dans un module, une société compose un formulaire que n'importe qui remplit sans compte, par un lien, un QR code ou dans son site. La fiche est créée, ou retrouvée par une règle de doublon exacte, et seuls ses champs vides sont remplis. Le reste est fait par ce qui écoute « Formulaire déposé ». Ce qui n'a pas pu créer de fiche attend, se corrige et se rejoue | Un lead qui remplit « Contact » devient « Chaud », et quelqu'un a une tâche pour le rappeler |
| 10 | **Processus** | Un état associé à un objet, que les évènements font évoluer. Moteur : urban-workflow. Le socle et les actions sont livrés | Une fiche avance toute seule d'une étape à l'autre |
| 11 | **Opportunities et Cases** | Deux nouveaux modules, qui s'ajoutent à l'existant : ils éprouvent l'étape 6 | On les ajoute à une société sans modifier Account ni Contact |
| ✅ | **Importer un fichier Excel ou CSV** | Toute personne qui en a le droit dit où va chaque colonne, essaie, puis importe ; l'import se relance avec chaque nouveau fichier, par l'écran ou par l'API, et son dernier passage s'annule. Les lignes refusées se lisent par raison, se corrigent, se réessaient ou s'abandonnent. Une ligne qui ressemble à une fiche n'est pas refusée : la personne dit si c'est la même. L'essai montre chaque fiche telle qu'elle sera. Un fichier remplit aussi les comptes avec leur adresse, et les contacts avec leurs e-mails, leurs téléphones et leur compte | « Produits du catalogue » relancé chaque mois |
| ✅ | **Recherche globale** | Ctrl+K, depuis n'importe quel écran, trouve les fiches par les champs cochés « Trouvable dans la recherche globale », et les écrans. L'aperçu de la fiche choisie est à droite. Avant de taper, chacun voit les dernières fiches qu'il a ouvertes | « morel » trouve « Morél » et « claire.morel@exemple.fr » en moins d'une demi-seconde, et Entrée ouvre la fiche |
| | **Ensuite, selon le besoin** | Leads, activités (appels, rendez-vous, tâches), recherche sur les propriétés, devis | À décider |

**Pourquoi cet ordre**

- **Le suivi d'abord** : un historique ne se rattrape pas, et chaque table créée ensuite en profitera automatiquement.
- **Les utilisateurs avant les écrans** : sinon, il faudrait reprendre tous les écrans pour y ajouter la connexion.
- **Les modules avant les objets suivants** : Opportunities et Cases viennent s'ajouter à l'existant. Il faut donc savoir d'abord comment un module se range et s'intègre.
- **Les étapes 5 à 11** : ordre choisi le 28 décembre 2026.
- **Les leads après** : leur conversion crée une société, un contact et une opportunité, qui doivent déjà exister.
- À partir de l'étape 4, chaque bloc est livré avec ses écrans.

**Décisions pour les écrans (étape 3)**

- **Technique** : écrans en TypeScript et React, serveur en Rust. Un seul programme à installer. Les types des écrans sont générés depuis le code Rust, pour que les deux ne puissent pas se contredire.
- **Style** : ludique et bleu, avec des formes arrondies. Une couleur par secteur et par responsable, des confettis quand un prospect devient client.
- **Après un enregistrement** : on reste sur la fiche.
- **Sans le droit de modifier** : les boutons restent visibles mais grisés, avec une explication.
- **Connexion** : une adresse par entreprise, comme `/norelia`, ou `norelia.yoops.org` quand un host commun est réglé.
- **Deux personnes sur la même fiche** : la seconde voit ce qui a changé et garde sa saisie, rien n'est écrasé.
- **Compte parent** : il se cherche par son nom en modifiant un compte. Un compte ne peut être rattaché ni à lui-même, ni à un compte qui dépend déjà de lui.

**Envoi d'e-mails** : avec un seul Listmonk et un seul expéditeur pour tout le CRM. Chaque entreprise change les textes, son logo et sa couleur. Une invitation dure 7 jours, un lien de mot de passe oublié 1 heure. Sans Listmonk, on remet les liens soi-même.

**Sauvegardes** : chaque nuit, sans arrêter le travail, gardées 30 jours, avec une copie dans un second emplacement au format S3. Un administrateur règle l'heure et la durée. Prévenir quand le CRM est en panne viendra plus tard.

**Connexion renforcée** : chacun peut ajouter un code donné par son téléphone, avec 8 codes de secours. Une entreprise peut l'exiger, ou n'ouvrir qu'avec son service de connexion. Qui a tout perdu s'adresse à l'administrateur du CRM.

**Textes légaux** : les mêmes conditions d'utilisation et mentions légales pour tout le CRM, écrites par l'administrateur général. Une version publiée ne change plus. Chacun accepte les conditions en créant son compte, puis de nouveau quand l'administrateur le demande. Sans texte publié, rien ne change.

**Anonymiser une personne (RGPD)** : on n'efface pas une personne, on l'anonymise et on la désactive. Sa fiche reste avec ses comptes, sans rien qui dise qui c'était, ni dans l'historique, ni dans les messages reçus. C'est définitif et réservé aux administrateurs. Les membres, dont le nom signe l'historique, ne sont pas concernés. Un contact sans activité l'est tout seul après la durée choisie par l'entreprise, 3 ans au départ, annoncé 30 jours avant.

**Dédoublonnage** : une règle dit quels champs, ensemble, font qu'une fiche existe déjà. La seconde est refusée. Si l'ancienne est archivée, on prévient : la personne crée quand même, copie ses informations ou la restaure. Un champ peut aussi être seulement ressemblant : la règle prévient alors, et ne refuse jamais, dans un import non plus.

**Pas encore étudié** : la durée de conservation de l'historique et l'hébergement.

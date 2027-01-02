# Écrire un service du CRM en Rust

Un service est un petit calcul : il reçoit des valeurs, il en rend d'autres. On l'écrit comme une
fonction Rust ordinaire, on le publie dans un registre, puis on l'ajoute à un module du CRM. Le
fichier dit lui-même ce qu'il reçoit et ce qu'il rend : rien n'est à ressaisir dans le CRM.

## 1. Partir de l'exemple

Copier le dossier [`example/`](example/) dans un dépôt neuf. Il contient tout : le service
« Calculer un prix », ses tests et sa publication. Il faut [Rust](https://rustup.rs), et l'outil
d'essai, à installer une fois :

```bash
cargo install --locked --git https://github.com/tasty-dandy/crm crm-service-cli
```

## 2. Écrire la fonction

Tout est dans `src/lib.rs`. Pour un autre service, changer les champs, la fonction et son nom :

```rust
#[derive(Inputs)]                                   // ce qu'il reçoit
struct Asked {
    #[text(en = "Quantity", fr = "Quantité")]       // le nom que lisent les gens
    quantity: Number,                               // le nom du champ : en anglais
    #[text(en = "Discount", fr = "Remise")]
    discount: Option<Percentage>,                   // Option : facultatif
}

#[derive(Outputs)]                                  // ce qu'il rend
struct Price { /* … */ }

#[derive(Refusals)]                                 // les erreurs prévues, si besoin
enum Refused {
    #[text(en = "The discount is too large", fr = "Remise trop grande")]
    DiscountTooLarge,
}

#[service(en = "Calculate a price", fr = "Calculer un prix")]
#[about(fr = "Une phrase de plus, facultative.")]
fn calculate_price(asked: Asked) -> Result<Price, Refused> { /* … */ }

crm_service::services![calculate_price];            // tous les services du fichier
```

Sans erreur prévue, la fonction rend directement `Price`. Un fichier peut contenir plusieurs
services : `services![calculate_price, calculate_margin]`.

| Dans le CRM | En Rust | S'écrit |
|---|---|---|
| Texte | `String` | |
| Nombre | `Number` | `Number::from(3)`, `"2.5".parse()` |
| Montant | `Amount` | `prix * quantité`, `.round(2)` |
| Pourcentage | `Percentage` | `10` veut dire 10 % ; `remise.of(montant)` |
| Date | `Date` | `date.plus_days(30)`, `fin.days_since(début)` |
| Oui ou non | `bool` | |
| Liste | un `enum` avec `#[derive(Choices)]` et un `#[text(…)]` par valeur | |

Un prix n'est **jamais** un nombre à virgule flottante : `f64` est refusé à la construction. Les
calculs sont exacts ; c'est à la fonction d'arrondir, avec `.round(2)`.

**Une erreur prévue** (`Refusals`) montre sa phrase à la personne. **Un plantage** (`unwrap`,
division par zéro) arrête l'action sans rien enregistrer : à garder pour ce qui n'arrive jamais.

## 3. Ce qu'un service ne peut pas faire

Ni réseau, ni fichiers, ni heure, ni hasard, ni rien du CRM : il ne voit que les valeurs de
l'appel. Les mêmes valeurs rendent donc toujours le même résultat. Un code qui demande autre chose
(`std::net`, `std::fs`, `std::time`) ne se construit pas. Si le calcul dépend du jour, recevoir
une `Date`.

Limites : 5 secondes, 64 Mio de mémoire, un fichier de 20 Mio, 1 Mio de valeurs.

## 4. Essayer

Sans le CRM, dans la même boîte fermée que lui :

```bash
cargo test
```
```bash
crm-service try calculate_price quantity=4 unit_price=120.00 discount=10
```
```bash
crm-service check
```

`check` montre ce que le fichier dit de lui-même, ou pourquoi le CRM le refuserait.

## 5. Publier

Sur GitHub, poser une version suffit : `.github/workflows/publish.yml` teste, vérifie et publie
dans `ghcr.io/<compte>/<dépôt>`.

```bash
git tag v1.0.0 && git push --tags
```

Ailleurs, avec l'outil libre [`oras`](https://oras.land) :

```bash
crm-service check --out service.wasm
```
```bash
oras push registre.exemple.fr/services/calculate-price:1.0.0 --artifact-type application/vnd.crm.service.v1 service.wasm:application/wasm
```

- La version s'écrit `1.4.0`. Une version publiée ne se remplace pas : en publier une nouvelle.
- Ajouter un champ facultatif ou un résultat est sans risque. Renommer ou retirer un champ, ou en
  rendre un obligatoire, oblige à revoir les workflows qui s'en servent : le CRM le montre avant.
- Sur GitHub, un paquet neuf est privé : le rendre public, ou donner au CRM une clé qui a le droit
  `read:packages`.

## 6. Ajouter à un module du CRM

1. Un administrateur général autorise le registre : Administration → Registres.
2. Dans une **copie** de l'entreprise : Modules → le module → Ajouter un service → Service en
   Rust, puis le registre, le paquet et la version.
3. L'essayer, l'utiliser dans un workflow, puis mettre le module en production.

## Le format, pour qui n'utilise pas la bibliothèque

Un module WebAssembly (cible `wasm32v1-none`) qui n'importe rien et exporte :

| Export | Rôle |
|---|---|
| `memory` | sa mémoire |
| `crm_alloc(len: i32) -> i32` | réserve `len` octets et rend leur place |
| `crm_describe() -> i64` | rend la description |
| `crm_call(at: i32, len: i32) -> i64` | reçoit une demande, rend la réponse |

Un résultat `i64` dit où lire du JSON en UTF-8 : la place dans les 32 bits de poids fort, la
longueur dans les autres. Chaque appel a une mémoire neuve.

```json
{
  "format": 1,
  "needs": [],
  "services": [{
    "key": "calculate_price",
    "label": {"fr": "Calculer un prix", "en": "Calculate a price"},
    "description": {},
    "inputs": [
      {"key": "quantity", "label": {"fr": "Quantité"}, "type": "number", "required": true}
    ],
    "outputs": [
      {"key": "total", "label": {"fr": "Prix total"}, "type": "amount", "required": true}
    ],
    "refusals": [{"key": "discount_too_large", "label": {"fr": "Remise trop grande"}}]
  }]
}
```

- `type` : `text`, `number`, `amount`, `percentage`, `date`, `yes_no` ou `choice` (avec
  `"choices": [{"key", "label"}]`).
- Demande : `{"service": "calculate_price", "inputs": {"quantity": "4"}}`. Réponse :
  `{"ok": {"total": "432.00"}}` ou `{"refused": "discount_too_large"}`.
- Un nombre, un montant ou un pourcentage est un **texte** (`"432.00"`), une date aussi
  (`"2027-01-31"`), oui ou non un booléen. Un champ facultatif vide est absent ou `null`.
- `format` est la version du format. Le CRM lit la sienne et les plus anciennes.
- `needs` est réservé aux demandes qu'un service pourra un jour faire au CRM, par des imports du
  module `crm`. Il est vide aujourd'hui ; un fichier qui demande est refusé, avec cette raison. Un
  service déjà publié n'aura rien à changer.

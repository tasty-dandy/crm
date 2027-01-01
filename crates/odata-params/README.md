# odata-params

Reads the `$filter` of an OData V4 address into a tree. Our own copy of
[odata-params](https://github.com/JenChampagne/odata-params) 0.4.0, whose last version is from
July 2024: we maintain it here.

```rust
use odata_params::filters::{Expr, parse_str};

let filter = parse_str("status eq 'customer' and archived_at eq null").unwrap();
assert!(matches!(filter, Expr::And(..)));
```

## What is different from the original

- A quote inside a text is doubled (`'L''Oréal'`), as the standard says. The original read `\'`.
- `and` goes before `or`, and `not` only applies to what follows it.
- A name can have a single letter, and a keyword inside a name is no longer taken for one
  (`nullable`, `notes`, `order`).
- Numbers can be negative.
- A filter that is nested too deep, or too long, is refused: it could stop the whole program.
- What checked the types and wrote a filter back as text is gone: the CRM does neither with it.

The corrections of the grammar come from
[cf-gears-toolkit-odata](https://crates.io/crates/cf-gears-toolkit-odata) 0.11.1, another copy of
the same library.

## Licences

The original is under MIT or Apache-2.0, © 2024 Jenifer Champagne. The corrections of
cf-gears-toolkit-odata are under Apache-2.0, and so is this copy: see `LICENSE-APACHE`.

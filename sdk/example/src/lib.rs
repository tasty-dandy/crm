#![cfg_attr(target_arch = "wasm32", no_std)]

use crm_service::prelude::*;

#[derive(Inputs)]
struct Asked {
    #[text(en = "Quantity", fr = "Quantité")]
    quantity: Number,
    #[text(en = "Unit price", fr = "Prix unitaire")]
    unit_price: Amount,
    /// `Option` : le champ peut rester vide.
    #[text(en = "Discount", fr = "Remise")]
    discount: Option<Percentage>,
}

#[derive(Debug, PartialEq, Outputs)]
struct Price {
    #[text(en = "Total price", fr = "Prix total")]
    total: Amount,
    #[text(en = "Discount given", fr = "Remise appliquée")]
    discount_given: Amount,
}

#[derive(Debug, PartialEq, Refusals)]
enum Refused {
    #[text(en = "The discount is too large", fr = "Remise trop grande")]
    DiscountTooLarge,
}

#[service(en = "Calculate a price", fr = "Calculer un prix")]
#[about(
    en = "The price of a quantity, once the discount is taken off.",
    fr = "Le prix d'une quantité, une fois la remise enlevée."
)]
fn calculate_price(asked: Asked) -> Result<Price, Refused> {
    let discount = asked.discount.unwrap_or_default();
    if discount > Percentage::from(50) {
        return Err(Refused::DiscountTooLarge);
    }
    let full = asked.unit_price * asked.quantity;
    let discount_given = discount.of(full).round(2);
    Ok(Price {
        total: (full - discount_given).round(2),
        discount_given,
    })
}

crm_service::services![calculate_price];

#[cfg(test)]
mod tests {
    use super::*;

    fn price(discount: Option<i64>) -> Result<Price, Refused> {
        calculate_price(Asked {
            quantity: Number::from(4),
            unit_price: "120.00".parse().unwrap(),
            discount: discount.map(Percentage::from),
        })
    }

    #[test]
    fn the_discount_is_taken_off() {
        let expected = Price {
            total: "432.00".parse().unwrap(),
            discount_given: "48.00".parse().unwrap(),
        };
        assert_eq!(price(Some(10)), Ok(expected));
    }

    #[test]
    fn no_discount_is_the_full_price() {
        assert_eq!(price(None).unwrap().total, Amount::from(480));
    }

    #[test]
    fn a_large_discount_is_refused() {
        assert_eq!(price(Some(60)), Err(Refused::DiscountTooLarge));
    }
}

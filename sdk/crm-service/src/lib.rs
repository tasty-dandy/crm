//! Writes a CRM service as an ordinary Rust function.
//!
//! ```
//! #![cfg_attr(target_arch = "wasm32", no_std)]
//! use crm_service::prelude::*;
//!
//! #[derive(Inputs)]
//! struct Asked {
//!     #[text(en = "Quantity", fr = "Quantité")]
//!     quantity: Number,
//!     #[text(en = "Unit price", fr = "Prix unitaire")]
//!     unit_price: Amount,
//! }
//!
//! #[derive(Outputs)]
//! struct Price {
//!     #[text(en = "Total", fr = "Total")]
//!     total: Amount,
//! }
//!
//! #[service(en = "Calculate a price", fr = "Calculer un prix")]
//! fn calculate_price(asked: Asked) -> Price {
//!     Price { total: asked.unit_price * asked.quantity }
//! }
//!
//! crm_service::services![calculate_price];
//! ```
//!
//! The file is built for `wasm32v1-none`, which has nothing of a machine: neither network, nor
//! files, nor clock. The whole guide is `sdk/GUIDE.md`, in the repository of the CRM.

#![no_std]

extern crate alloc;

#[cfg(all(target_arch = "wasm32", not(target_os = "none")))]
compile_error!(
    "un service du CRM se construit pour « wasm32v1-none » : \
     cargo build --release --target wasm32v1-none"
);

mod describe;
mod types;

#[doc(hidden)]
pub mod inside;

pub use crm_service_macros::{Choices, Inputs, Outputs, Refusals, service};
pub use rust_decimal::Decimal;
pub use types::{Amount, Date, Number, Percentage};

/// The version of the format that this library writes.
pub const FORMAT: u32 = 1;

/// Everything that a file of services uses.
pub mod prelude {
    pub use alloc::{format, string::String, string::ToString, vec, vec::Vec};

    pub use crate::{
        Amount, Choices, Date, Decimal, Inputs, Number, Outputs, Percentage, Refusals, service,
    };
}

/// Ends the file: the services that it holds, by the names of their functions.
#[macro_export]
macro_rules! services {
    ($($service:ident),+ $(,)?) => {
        /// What the CRM calls.
        #[cfg(target_arch = "wasm32")]
        const _: () = {
            const SERVICES: &[$crate::inside::Service] = &[$($service::SERVICE),+];

            #[unsafe(no_mangle)]
            extern "C" fn crm_alloc(len: usize) -> *mut u8 {
                $crate::inside::alloc(len)
            }

            #[unsafe(no_mangle)]
            extern "C" fn crm_describe() -> u64 {
                $crate::inside::describe(SERVICES)
            }

            /// # Safety
            /// `at` comes from `crm_alloc`, called with the same `len`.
            #[unsafe(no_mangle)]
            unsafe extern "C" fn crm_call(at: *mut u8, len: usize) -> u64 {
                unsafe { $crate::inside::call(SERVICES, at, len) }
            }
        };

        /// So that a name that is no service is told when the tests are built too.
        #[cfg(not(target_arch = "wasm32"))]
        const _: &[$crate::inside::Service] = &[$($service::SERVICE),+];
    };
}

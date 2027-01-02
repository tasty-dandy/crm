//! The attributes of `crm-service`: they write what a file tells about itself, from the
//! ordinary Rust that people write.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Tokens;
use quote::quote;
use syn::ext::IdentExt as _;
use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::spanned::Spanned as _;
use syn::{
    Attribute, Data, DeriveInput, Error, Fields, FnArg, Ident, ItemFn, LitStr, Result, ReturnType,
    Token, parse_macro_input,
};

/// `en = "Total", fr = "Total"`
struct Texts(Vec<(Ident, LitStr)>);

impl Parse for Texts {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        let one = |input: ParseStream<'_>| {
            let language = Ident::parse_any(input)?;
            let code = language.unraw().to_string();
            if code.len() != 2 || !code.bytes().all(|byte| byte.is_ascii_lowercase()) {
                let wanted = "une langue sur deux lettres : fr = \"…\", en = \"…\"";
                return Err(Error::new(language.span(), wanted));
            }
            input.parse::<Token![=]>()?;
            let text: LitStr = input.parse()?;
            if text.value().trim().is_empty() {
                return Err(Error::new(text.span(), "texte vide"));
            }
            Ok((language, text))
        };
        let all = Punctuated::<_, Token![,]>::parse_terminated_with(input, one)?;
        let mut texts: Vec<(Ident, LitStr)> = vec![];
        for (language, text) in all {
            if texts.iter().any(|(known, _)| *known == language) {
                return Err(Error::new(language.span(), "langue écrite deux fois"));
            }
            texts.push((language, text));
        }
        Ok(Self(texts))
    }
}

impl Texts {
    fn tokens(&self) -> Tokens {
        let one = self.0.iter().map(|(language, text)| {
            let language = language.unraw().to_string();
            quote!((#language, #text))
        });
        quote!(&[#(#one),*])
    }
}

/// The texts of an attribute of this name, if it is there.
fn texts(attributes: &[Attribute], name: &str) -> Result<Option<Texts>> {
    let mut found = (attributes.iter()).filter(|attribute| attribute.path().is_ident(name));
    let Some(first) = found.next() else {
        return Ok(None);
    };
    if let Some(again) = found.next() {
        return Err(Error::new(
            again.span(),
            format!("#[{name}] écrit deux fois"),
        ));
    }
    let texts: Texts = first.parse_args()?;
    if texts.0.is_empty() {
        let wanted = format!("au moins une langue : #[{name}(fr = \"…\", en = \"…\")]");
        return Err(Error::new(first.span(), wanted));
    }
    Ok(Some(texts))
}

fn label(attributes: &[Attribute], name: &Ident) -> Result<Tokens> {
    let texts = texts(attributes, "text")?.ok_or_else(|| {
        let wanted = format!("« {name} » n'a pas de nom lisible : #[text(fr = \"…\", en = \"…\")]");
        Error::new(name.span(), wanted)
    })?;
    Ok(texts.tokens())
}

/// `DiscountTooLarge` gives `discount_too_large`.
fn snake(name: &Ident) -> String {
    let mut key = String::new();
    for (place, letter) in name.unraw().to_string().chars().enumerate() {
        if letter.is_uppercase() && place > 0 {
            key.push('_');
        }
        key.extend(letter.to_lowercase());
    }
    key
}

struct Described {
    /// The constant that tells the fields.
    fields: Tokens,
    names: Vec<Ident>,
    keys: Vec<String>,
}

fn structure(input: &DeriveInput) -> Result<Described> {
    let wanted = "une structure avec des champs nommés";
    let Data::Struct(data) = &input.data else {
        return Err(Error::new(input.ident.span(), wanted));
    };
    let fields = match &data.fields {
        Fields::Named(fields) => &fields.named,
        _ => return Err(Error::new(input.ident.span(), wanted)),
    };
    if !input.generics.params.is_empty() {
        return Err(Error::new(input.generics.span(), "sans type générique"));
    }
    let (mut told, mut names, mut keys) = (vec![], vec![], vec![]);
    for field in fields {
        let name = field.ident.clone().expect("named");
        let (kind, key) = (&field.ty, name.unraw().to_string());
        let label = label(&field.attrs, &name)?;
        told.push(quote!(::crm_service::inside::Field {
            key: #key,
            label: #label,
            kind: <#kind as ::crm_service::inside::Typed>::KIND,
            required: <#kind as ::crm_service::inside::Typed>::REQUIRED,
            choices: <#kind as ::crm_service::inside::Typed>::CHOICES,
        }));
        names.push(name);
        keys.push(key);
    }
    Ok(Described {
        fields: quote!(const FIELDS: &'static [::crm_service::inside::Field] = &[#(#told),*];),
        names,
        keys,
    })
}

/// What a service receives. `Option<…>` is a field that may be left empty.
#[proc_macro_derive(Inputs, attributes(text))]
pub fn inputs(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let write = || {
        let (
            name,
            Described {
                fields,
                names,
                keys,
            },
        ) = (&input.ident, structure(&input)?);
        Ok(quote! {
            impl ::crm_service::inside::Inputs for #name {
                #fields
                fn read(mut values: ::crm_service::inside::Values) -> Option<Self> {
                    Some(Self {
                        #(#names: ::crm_service::inside::take(&mut values, #keys)?),*
                    })
                }
            }
        })
    };
    finish(write())
}

/// What a service gives back.
#[proc_macro_derive(Outputs, attributes(text))]
pub fn outputs(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let write = || {
        let (
            name,
            Described {
                fields,
                names,
                keys,
            },
        ) = (&input.ident, structure(&input)?);
        Ok(quote! {
            impl ::crm_service::inside::Outputs for #name {
                #fields
                fn write(self) -> ::crm_service::inside::Value {
                    let mut values = ::crm_service::inside::Values::new();
                    #(values.insert(
                        #keys.into(),
                        ::crm_service::inside::Typed::write(self.#names),
                    );)*
                    values.into()
                }
            }
        })
    };
    finish(write())
}

/// The names of an enumeration, their keys and the constant that tells them.
fn enumeration(input: &DeriveInput) -> Result<(Vec<&Ident>, Vec<String>, Tokens)> {
    let wanted = "une énumération dont les valeurs sont de simples noms";
    let Data::Enum(data) = &input.data else {
        return Err(Error::new(input.ident.span(), wanted));
    };
    let (mut names, mut keys, mut told) = (vec![], vec![], vec![]);
    for variant in &data.variants {
        if !matches!(variant.fields, Fields::Unit) {
            return Err(Error::new(variant.span(), wanted));
        }
        let (key, label) = (
            snake(&variant.ident),
            label(&variant.attrs, &variant.ident)?,
        );
        told.push(quote!((#key, #label)));
        names.push(&variant.ident);
        keys.push(key);
    }
    let told = quote! {
        const CHOICES: &'static [::crm_service::inside::Choice] = &[#(#told),*];
    };
    Ok((names, keys, told))
}

/// The errors that a service can give back, with the sentence that people read.
#[proc_macro_derive(Refusals, attributes(text))]
pub fn refusals(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let write = || {
        let (name, (names, keys, told)) = (&input.ident, enumeration(&input)?);
        Ok(quote! {
            impl ::crm_service::inside::Refusals for #name {
                #told
                fn key(&self) -> &'static str {
                    match *self { #(Self::#names => #keys),* }
                }
            }
        })
    };
    finish(write())
}

/// A list of values, among which people choose one.
#[proc_macro_derive(Choices, attributes(text))]
pub fn choices(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let write = || {
        let (name, (names, keys, told)) = (&input.ident, enumeration(&input)?);
        if names.is_empty() {
            return Err(Error::new(name.span(), "une liste a au moins une valeur"));
        }
        Ok(quote! {
            impl ::crm_service::inside::Typed for #name {
                const KIND: &'static str = "choice";
                #told
                fn read(value: ::crm_service::inside::Value) -> Option<Self> {
                    match value.as_str()? { #(#keys => Some(Self::#names),)* _ => None }
                }
                fn write(self) -> ::crm_service::inside::Value {
                    match self { #(Self::#names => #keys.into()),* }
                }
            }
        })
    };
    finish(write())
}

/// Makes a service of a function: its name is the key, the texts are what people read.
/// `#[about(fr = "…")]` under it tells more.
#[proc_macro_attribute]
pub fn service(attribute: TokenStream, item: TokenStream) -> TokenStream {
    let label = parse_macro_input!(attribute as Texts);
    let mut function = parse_macro_input!(item as ItemFn);
    let mut write = || {
        let name = function.sig.ident.clone();
        if label.0.is_empty() {
            let wanted = "le nom du service : #[service(fr = \"…\", en = \"…\")]";
            return Err(Error::new(name.span(), wanted));
        }
        let about = texts(&function.attrs, "about")?;
        function
            .attrs
            .retain(|attribute| !attribute.path().is_ident("about"));
        let signature = &function.sig;
        let wanted = "une fonction ordinaire, qui reçoit une structure #[derive(Inputs)]";
        if signature.asyncness.is_some() || !signature.generics.params.is_empty() {
            return Err(Error::new(signature.span(), wanted));
        }
        let received = match signature.inputs.iter().collect::<Vec<_>>()[..] {
            [FnArg::Typed(received)] => &received.ty,
            _ => return Err(Error::new(signature.span(), wanted)),
        };
        let ReturnType::Type(_, returned) = &signature.output else {
            let wanted = "le service rend une structure #[derive(Outputs)], ou un Result";
            return Err(Error::new(signature.span(), wanted));
        };
        let (key, label) = (name.unraw().to_string(), label.tokens());
        let description = about.map_or(quote!(&[]), |texts| texts.tokens());
        let visibility = &function.vis;
        // A type of the same name as the function: `services!` finds the service there.
        Ok(quote! {
            #function

            #[doc(hidden)]
            #[allow(non_camel_case_types)]
            #visibility enum #name {}

            impl #name {
                #visibility const SERVICE: ::crm_service::inside::Service =
                    ::crm_service::inside::Service {
                        key: #key,
                        label: #label,
                        description: #description,
                        inputs: <#received as ::crm_service::inside::Inputs>::FIELDS,
                        outputs: <#returned as ::crm_service::inside::Returned>::OUTPUTS,
                        refusals: <#returned as ::crm_service::inside::Returned>::REFUSALS,
                        call: |values| {
                            let asked = <#received as ::crm_service::inside::Inputs>::read(values)?;
                            Some(::crm_service::inside::Returned::answer(#name(asked)))
                        },
                    };
            }
        })
    };
    finish(write())
}

fn finish(written: Result<Tokens>) -> TokenStream {
    written
        .unwrap_or_else(|error| error.to_compile_error())
        .into()
}

//! What a program asks of a table, in the address.

use axum::http::HeaderMap;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};

use crate::refused::{Result, invalid, unsupported};

/// Rows in a page, unless the program wants fewer. A table of 100,000 rows takes 20 calls:
/// a connection can make 120 in a minute.
pub const PAGE: usize = 5_000;

/// Where a page starts: after the row with these values, one for each column of the order.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct After {
    #[serde(rename = "a")]
    pub values: Vec<Option<String>>,
}

impl After {
    pub fn token(&self) -> String {
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(self).unwrap_or_default())
    }

    fn read(token: &str) -> Result<Self> {
        let found = URL_SAFE_NO_PAD.decode(token).ok();
        let found = found.and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok());
        let found = found.filter(|after| {
            let mut values = after.values.iter().flatten();
            !values.any(|value| value.contains('\0'))
        });
        found.ok_or_else(|| invalid("$skiptoken is not one that was given here."))
    }
}

/// The same for a table, and for the rows linked to those of another.
#[derive(Debug, Default)]
pub struct Options {
    pub select: Option<Vec<String>>,
    pub filter: Option<String>,
    pub expand: Vec<(String, Options)>,
    /// Columns, each with whether it goes down.
    pub order: Vec<(String, bool)>,
    pub top: Option<usize>,
    pub skip: usize,
    pub after: Option<After>,
    pub count: bool,
}

impl Options {
    pub fn read(parameters: &[(String, String)]) -> Result<Self> {
        let mut options = Self::default();
        let mut seen = Vec::new();
        for (name, value) in parameters {
            // The others are not of the standard: nobody here knows them.
            if !name.starts_with('$') {
                continue;
            }
            if seen.contains(&name) {
                return Err(invalid(format!("{name} is there twice.")));
            }
            seen.push(name);
            match name.as_str() {
                "$orderby" => options.order = order(value)?,
                "$top" => options.top = Some(number(name, value)?),
                "$skip" => options.skip = number(name, value)?,
                "$skiptoken" => options.after = Some(After::read(value)?),
                "$count" => {
                    options.count =
                        (value.parse()).map_err(|_| invalid("$count is either true or false."))?;
                }
                "$format" => format(value)?,
                _ => options.usual(name, value)?,
            }
        }
        // The address of the next page already counts what was left out.
        if options.after.is_some() {
            options.skip = 0;
        }
        Ok(options)
    }

    /// What also goes with linked rows.
    fn usual(&mut self, name: &str, value: &str) -> Result<()> {
        match name {
            "$select" => {
                let names = value.split(',').map(|name| name.trim().to_owned());
                self.select = Some(names.collect());
            }
            "$filter" => self.filter = Some(value.to_owned()),
            "$expand" => self.expand = expand(value)?,
            _ => return Err(unsupported(name)),
        }
        Ok(())
    }
}

fn number(name: &str, value: &str) -> Result<usize> {
    let number: Option<u32> = value.trim().parse().ok();
    let number = number.ok_or_else(|| invalid(format!("{name} is not a number.")))?;
    Ok(number as usize)
}

fn format(value: &str) -> Result<()> {
    match value == "json" || value.starts_with("application/json") {
        true => Ok(()),
        false => Err(unsupported("Any format but JSON")),
    }
}

fn order(value: &str) -> Result<Vec<(String, bool)>> {
    let parts = value.split(',').map(|part| {
        let mut words = part.split_whitespace();
        let (name, way, more) = (words.next(), words.next(), words.next());
        match (name, way, more) {
            (Some(name), None | Some("asc"), None) => Ok((name.to_owned(), false)),
            (Some(name), Some("desc"), None) => Ok((name.to_owned(), true)),
            _ => Err(invalid("$orderby cannot be read.")),
        }
    });
    parts.collect()
}

/// `account__link($select=name;$expand=…),contact__emails`.
fn expand(value: &str) -> Result<Vec<(String, Options)>> {
    let wrong = || invalid("$expand cannot be read.");
    let parts = split(value, ',').ok_or_else(wrong)?;
    let parts = parts.into_iter().map(|part| {
        let part = part.trim();
        let (name, inner) = match part.split_once('(') {
            None => (part, None),
            Some((name, rest)) => (name, Some(rest.strip_suffix(')').ok_or_else(wrong)?)),
        };
        if name.is_empty() {
            return Err(wrong());
        }
        let mut options = Options::default();
        for option in split(inner.unwrap_or_default(), ';').ok_or_else(wrong)? {
            if let Some((name, value)) = option.split_once('=') {
                options.usual(name.trim(), value)?;
            } else if !option.is_empty() {
                return Err(wrong());
            }
        }
        Ok((name.trim().to_owned(), options))
    });
    parts.collect()
}

/// Around this mark, but not inside parentheses or a text. `None` if one is not closed.
fn split(value: &str, mark: char) -> Option<Vec<&str>> {
    let (mut parts, mut start, mut depth, mut quoted) = (Vec::new(), 0, 0_usize, false);
    for (at, one) in value.char_indices() {
        match one {
            '\'' => quoted = !quoted,
            _ if quoted => {}
            '(' => depth += 1,
            ')' => depth = depth.checked_sub(1)?,
            one if one == mark && depth == 0 => {
                parts.push(&value[start..at]);
                start = at + one.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&value[start..]);
    (depth == 0 && !quoted).then_some(parts)
}

/// What the program prefers, in the headers.
#[derive(Clone, Copy, Debug)]
pub struct Wishes {
    pub page: usize,
    /// Numbers as texts: some programs would round them.
    pub exact: bool,
}

impl Wishes {
    pub fn read(headers: &HeaderMap, format: Option<&str>) -> Result<Self> {
        let values = |name: &str| {
            let all = headers.get_all(name).into_iter();
            let texts = all.filter_map(|value| value.to_str().ok());
            texts.collect::<Vec<_>>().join(",").to_ascii_lowercase()
        };
        let prefer = values("prefer");
        let size = prefer.split([',', ';']).find_map(|one| {
            let (name, value) = one.split_once('=')?;
            let name = name.trim();
            let name = name.strip_prefix("odata.").unwrap_or(name);
            (name == "maxpagesize").then(|| value.trim().parse().ok())?
        });
        let accept = values("accept");
        let known = ["json", "*/*", "application/*", "xml"];
        if !accept.is_empty() && format.is_none() && !known.iter().any(|one| accept.contains(one)) {
            return Err(unsupported("Any format but JSON"));
        }
        let asked = format.map_or(accept, str::to_ascii_lowercase);
        Ok(Self {
            page: size.unwrap_or(PAGE).clamp(1, PAGE),
            exact: asked.contains("ieee754compatible=true"),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(parameters: &[(&str, &str)]) -> Result<Options> {
        let all = parameters.iter();
        let all: Vec<_> = all
            .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
            .collect();
        Options::read(&all)
    }

    #[test]
    fn linked_rows_have_options_of_their_own() {
        let text = "a($select=x,y;$filter=n eq 'b),(;c';$expand=d($select=z)),e";
        let options = read(&[("$expand", text), ("key", "ignored")]).unwrap();
        let [(a, inner), (e, _)] = options.expand.as_slice() else {
            panic!("{options:?}");
        };
        assert_eq!((a.as_str(), e.as_str()), ("a", "e"));
        assert_eq!(
            inner.select.as_deref(),
            Some(&["x".to_owned(), "y".to_owned()][..])
        );
        assert_eq!(inner.filter.as_deref(), Some("n eq 'b),(;c'"));
        assert_eq!(inner.expand[0].0, "d");
        for wrong in ["a(", "a)", "a('", "a($top=1)", "a(x)", ""] {
            assert!(read(&[("$expand", wrong)]).is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_page_goes_on_where_the_last_one_ended() {
        let after = After {
            values: vec![Some("é".to_owned()), None],
        };
        let options = read(&[("$skiptoken", &after.token()), ("$skip", "5")]).unwrap();
        assert_eq!((options.after, options.skip), (Some(after), 0));
        for wrong in ["", "x", "bm8"] {
            assert!(read(&[("$skiptoken", wrong)]).is_err());
        }
    }

    #[test]
    fn what_is_not_known_is_refused() {
        for (name, value) in [
            ("$apply", "x"),
            ("$search", "x"),
            ("$format", "atom"),
            ("$top", "-1"),
            ("$count", "yes"),
            ("$orderby", "a up"),
            ("$orderby", "a desc b"),
        ] {
            assert!(read(&[(name, value)]).is_err(), "{name}={value}");
        }
        assert!(read(&[("$top", "1"), ("$top", "2")]).is_err());
        let order = read(&[("$orderby", "a desc, b")]).unwrap().order;
        assert_eq!(order, [("a".to_owned(), true), ("b".to_owned(), false)]);
    }
}

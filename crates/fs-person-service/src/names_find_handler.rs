//! `people.names.find`: a page of display names.
//!
//! Pattern: Command (handler, `handler.rs`) – the object names its key and asks the persons; the answer is the value object
//! `PersonNamesPage` printed once. Deviation: none. The persons are the ones with a name, in the order of the name shown (lower
//! case, then id), filtered by the optional `text` (a part of the name, case does not matter). The cursor is the place of the next
//! page (the same opaque number as the lists of this module); the page size is `limit_of` (the module's own page limit). No `agent`
//! and nothing else of a person leaves. Nothing is written.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use fs_kernel_interfaces::module::{Applied, Refusal};
use fs_kernel_interfaces::object::{Handler, Keyed, Reply, Stamped};
use fs_kernel_person_directory::{PersonName, PersonNamesPage};
use fs_kernel_types::{BasicValue as _, PageCursor};
use fs_person::{Person, PersonRepo};

use crate::commands::{bad, no_expect, text_args};
use crate::forms::broken;
use crate::handler::Unit;
use crate::names_read::{COMMAND_NAMES_FIND, NAMES_FIND_ARGS, row_of};
use crate::pages::{limit_of, place_of};

/// The handler of `people.names.find`.
pub(crate) struct NamesFind;

impl Keyed for NamesFind {
    fn key(&self) -> &str {
        COMMAND_NAMES_FIND
    }
}

impl<R: PersonRepo + 'static> Handler<Unit<R>> for NamesFind {
    fn run<'a>(&'a self, unit: &'a Unit<R>, sent: &'a Stamped) -> Reply<'a, Applied> {
        let repo = unit.repo.clone();
        let what = sent.command().what.clone();
        Box::pin(async move {
            let mut got = text_args(&what.args, &NAMES_FIND_ARGS)?;
            no_expect(&what)?;
            let needle = got.remove("text").unwrap_or_default().to_lowercase();
            let limit = match got.remove("limit").as_deref() {
                None | Some("") => 0,
                Some(n) => n
                    .parse::<u32>()
                    .map_err(|_| bad("`limit` is a whole number"))?,
            };
            let from = place_of(&got.remove("cursor").unwrap_or_default())?;
            let mut rows: Vec<PersonName> = Person::known(&*repo)
                .await
                .map_err(|e| broken(&e))?
                .iter()
                .filter_map(row_of)
                .filter(|r| r.name().text().to_lowercase().contains(&needle))
                .collect();
            rows.sort_by_cached_key(|r| (r.name().text().to_lowercase(), r.person().canonical()));
            let total = rows.len();
            let page: Vec<PersonName> = rows.into_iter().skip(from).take(limit_of(limit)).collect();
            let end = from.saturating_add(page.len());
            let next = (end < total).then(|| PageCursor(end.to_string()));
            let mut done = Applied::default();
            done.text = PersonNamesPage::new(page, next).encode();
            Ok::<_, Refusal>(done)
        })
    }
}

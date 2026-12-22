//! The search of the persons: the filter leaf `people.name`, "the name that is shown contains this text".
//!
//! Pattern: Specification built by a Factory Method in a Registry ([`ConditionMaker`]); the wrapper asks it about the values it
//! has already cut for the asker, so a hidden name answers `Open` and is never found. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract

use fs_kernel_interfaces::module::{Refusal, kinds};
use fs_kernel_interfaces::object::{
    Answer, Answering, Bound, Condition, ConditionMaker, Dispatch, Keyed, Makers, Registry,
};
use fs_kernel_types::Utc;

/// The key of the leaf; the list of the persons declares it in `filters`.
pub(crate) const NAME_LEAF: &str = "people.name";
const TEXT: &str = "text";
/// The shown value the wrapper says about a record (the field `name`).
const ABOUT_NAME: &str = "about.value.name";

/// The filter leaves of the list of the persons.
pub(crate) fn name_search() -> Registry<dyn ConditionMaker> {
    let mut makers: Registry<dyn ConditionMaker> = Registry::new();
    makers
        .register(Box::new(NameMaker))
        .expect("one maker under one constant key");
    makers
}

struct NameMaker;

impl Keyed for NameMaker {
    fn key(&self) -> &'static str {
        NAME_LEAF
    }
}

impl ConditionMaker for NameMaker {
    fn make(&self, bound: &Bound, _makers: &dyn Makers) -> Result<Box<dyn Condition>, Refusal> {
        let bad = || {
            Refusal::saying(
                &kinds::BAD_ARGUMENTS,
                "people.name takes one `text` and no parts",
            )
        };
        let [text] = bound.args() else {
            return Err(bad());
        };
        if !bound.parts().is_empty() || text.path != TEXT || text.text.is_empty() {
            return Err(bad());
        }
        Ok(Box::new(NameContains {
            text: text.text.to_lowercase(),
            name: bound.fact(ABOUT_NAME).map(str::to_lowercase),
        }))
    }
}

struct NameContains {
    text: String,
    name: Option<String>,
}

impl Condition for NameContains {
    fn fulfilled<'a>(&'a self, _bus: &'a dyn Dispatch, _at: Utc) -> Answering<'a> {
        Box::pin(async move {
            match &self.name {
                None => Answer::Open,
                Some(name) if name.contains(&self.text) => Answer::Yes,
                Some(_) => Answer::No,
            }
        })
    }
}

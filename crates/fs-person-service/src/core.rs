//! The person module as a `ModuleCore` for `fs_rpc::Guarded`: the forms `me`, `rows` (the profiles as a list) and
//! `tiles` (the same profiles as tiles), `single-record` (one profile as a whole), and the command `me.create`, and nothing else.
//!
//! Pattern: Template Method (steps) – this delivers only `page` and `blob` (no image or file field); the order
//! check -> change -> report stands once in `Guarded<PersonCore>`. Adapter: the port [`PersonRepo`] (the anchor and the profiles)
//! as the records of `catalog/forms.json` (`pages.rs`, `rows.rs`). A command is a handler object (`handler.rs`, pattern Command in a
//! Registry): `apply` only looks it up. Deviation: `revert` answers `not-revertible` (the one
//! birth is not taken back) and `changes` is empty, and there is no feed; the three profile commands (`commands.rs`) make, change and delete profiles, and `revert` of them is `not-revertible` too (no change is logged for taking back).
//! Rights are asked by `Guarded` (`rules.rs`) and, once more before any read of the store, by `pages::refused`; the actor is the
//! connection, never an argument.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`
#![allow(clippy::unused_async_trait_impl)] // the trait is async, some methods have nothing to await

use std::sync::Arc;

use fs_interfaces::module::{
    Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, Context, Invocation, ModuleCore, Page,
    PageQuery, Refusal, RightsRules, SAMPLE_PROVIDER, StepRef,
};
use fs_person::PersonRepo;

use crate::forms::{LEVEL, PROVIDER, refuse, served};
use crate::handler::{Handlers, Unit, handlers};
use crate::owner::Owner;
use crate::pages::{page_of, refused};
use crate::rules::PersonRules;

/// The person module over one repository of the anchor and the profiles.
pub struct PersonCore<R> {
    repo: Arc<R>,
    owner: Owner,
    rules: Box<dyn RightsRules>,
    commands: Handlers<R>,
}

impl<R: PersonRepo + 'static> PersonCore<R> {
    /// The module over `repo`, whose person is `owner` (read once, see [`Owner::read`]), with the rules of the owner ([`PersonRules`]).
    #[must_use]
    pub fn new(repo: Arc<R>, owner: Owner) -> Self {
        let rules = Box::new(PersonRules::new(owner.clone()));
        Self::with_rules(repo, owner, rules)
    }

    /// The module with other rules (a test that shows what the rules are for).
    #[must_use]
    pub fn with_rules(repo: Arc<R>, owner: Owner, rules: Box<dyn RightsRules>) -> Self {
        Self {
            repo,
            owner,
            rules,
            commands: handlers(),
        }
    }

    /// What a command works on.
    fn unit(&self) -> Unit<R> {
        Unit {
            repo: self.repo.clone(),
            owner: self.owner.clone(),
        }
    }

    /// The one birth of `me.create`, for the start of the service ([`PersonCore::ensure_me`]).
    pub(crate) async fn birth(&self) -> Result<Applied, Refusal> {
        self.unit().birth().await
    }

    /// The owner of this installation (for the context of the service itself, `bootstrap.rs`).
    pub(crate) fn owner(&self) -> &Owner {
        &self.owner
    }
}

impl<R: PersonRepo + 'static> ModuleCore for PersonCore<R> {
    fn level(&self) -> u32 {
        LEVEL
    }

    /// `person`, or `fake` (`SAMPLE_PROVIDER`) when the repository is the sample data: a host shows it as sample data, never as real.
    fn provider(&self) -> &str {
        if self.repo.is_sample() {
            SAMPLE_PROVIDER
        } else {
            PROVIDER
        }
    }

    fn rules(&self) -> &dyn RightsRules {
        self.rules.as_ref()
    }

    async fn page(&self, cx: &Context, q: PageQuery) -> Result<Page, Refusal> {
        let Some(form) = served(&q.form) else {
            let why = "this module draws me@1.0.0, rows@1.0, tiles@1.1 and single-record@1.2";
            return Err(refuse("unknown-form", 404, why));
        };
        if refused(self.rules(), cx).is_some() {
            return Ok(Page::default());
        }
        page_of(&*self.repo, form, &q).await
    }

    async fn blob(&self, _cx: &Context, _record: &str, _field: &str) -> Result<Blob, Refusal> {
        Err(refuse(
            "unsupported",
            501,
            "this module has no image or file field",
        ))
    }

    async fn apply(&self, cx: &Context, c: Invocation) -> Result<Applied, Refusal> {
        let Some(handler) = self.commands.get(&c.command) else {
            return Err(refuse(
                "unknown-command",
                404,
                format!("no command {:?}", c.command),
            ));
        };
        handler.run(&self.unit(), cx, &c).await
    }

    async fn revert(
        &self,
        _cx: &Context,
        _change: &str,
        _step: StepRef,
    ) -> Result<Applied, Refusal> {
        Err(refuse(
            "not-revertible",
            422,
            "the birth of the one person is not taken back",
        ))
    }

    async fn changes(&self, _cx: &Context, _q: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }

    fn feed(&self, _sink: ChangeFeed) {
        // No change feed: the one birth is told by the answer of `me.create`.
    }
}

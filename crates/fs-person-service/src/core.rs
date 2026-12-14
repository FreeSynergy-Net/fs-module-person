//! The person module behind `fs_rpc::Guarded`: the forms `me`, `rows` (the profiles as a list) and `tiles` (the same profiles as
//! tiles), `single-record` (one profile as a whole, or the anchor for its id), and the commands of `commands.toml`, and nothing else.
//!
//! Pattern: Strategy (the `Parts` of one module for `fs_rpc::handled::Handled`) – the reading half (`ModuleRead`) here, the commands
//! as handler objects (`handler.rs`), the forms as form objects (`pages.rs`); `apply` is written once in `Handled`, the order
//! declared -> check -> stamp -> change once in `Guarded`. Adapter: the port [`PersonRepo`] (the anchor and the profiles) as the
//! records of `catalog/forms.json` (`pages.rs`, `rows.rs`). Deviation: nothing can be taken back (the one birth is not, and no change of
//! a profile command is logged for it): `command_of` names nothing, so the door answers `unknown-change`; `changes` is empty. The
//! feed tells every written object (`feed.rs`), so a host that shows a name hears that it changed.
//! Rights are asked by `Guarded` (`rules.rs`) and, once more before any read of the store, by `pages::refused`; the actor is the
//! connection, never an argument.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`
#![allow(clippy::unused_async_trait_impl)] // the trait is async, some methods have nothing to await

use std::sync::Arc;

use fs_kernel_interfaces::module::{
    AnsweredType, Applied, Blob, ChangeFeed, ChangePage, ChangesQuery, ClearedRevert, Context,
    Declaration, FeedBreak, ModuleRead, Page, PageQuery, Refusal, RightsRules, SAMPLE_PROVIDER,
    StepRef,
};
use fs_kernel_interfaces::object::{ConditionMaker, Handlers, Registry};
use fs_kernel_module::{CommandKind, declaration, read_commands};
use fs_kernel_service_kit::feed::Feeds;
use fs_person::PersonRepo;
use fs_person_ai::AiCatalogs;
use fs_rpc::Underway;
use fs_rpc::handled::Parts;
use fs_types::Utc;

use crate::ai_create::COMMAND_AI_CREATE;
use crate::commands::COMMAND_PROFILE_CREATE;
use crate::feed::Written;
use crate::forms::{COMMAND_CREATE, LEVEL, PROVIDER, broken, refuse};
use crate::handler::{Unit, handlers};
use crate::neighbours::{ToNeighbours, from_neighbour};
use crate::owner::Owner;
use crate::pages::{ServedForms, refused, served, served_forms};
use crate::published::{Accounts, PersonKinds};
use crate::rules::PersonRules;
use crate::search::name_search;
use crate::viewer::Viewer;

/// The person module over one repository of the anchor and the profiles.
pub struct PersonCore<R> {
    repo: Arc<R>,
    owner: Owner,
    rules: Box<dyn RightsRules>,
    kinds: PersonKinds,
    declared: Declaration,
    commands: Handlers<Unit<R>>,
    forms: ServedForms<R>,
    underway: Underway,
    feeds: Feeds,
    catalogs: Arc<AiCatalogs>,
    search: Registry<dyn ConditionMaker>,
}

/// What `catalog/commands.json` declares, from the copy the crate embeds (a test holds the two equal).
fn declared() -> Declaration {
    // the commands on the whole set (the two creates) are `Set`, every other one works on one record: `expect: required` is for a record only
    let commands = read_commands(include_str!("../data/commands.json"), |key| {
        if key == COMMAND_CREATE || key == COMMAND_PROFILE_CREATE || key == COMMAND_AI_CREATE {
            CommandKind::Set
        } else {
            CommandKind::Record
        }
    })
    .expect("the embedded commands.json reads");
    declaration(&commands).expect("the embedded commands.json declares every command completely")
}

impl<R: PersonRepo + 'static> PersonCore<R> {
    /// The module over `repo`, whose person is `owner` (read once, see [`Owner::read`]), with the rules of the owner ([`PersonRules`]).
    #[must_use]
    pub fn new(repo: Arc<R>, owner: Owner) -> Self {
        let rules = Box::new(PersonRules::new(owner.clone()));
        Self::with_rules(repo, owner, rules)
    }

    /// The module with other rules (a test that shows what the rules are for). A neighbour's read link is let read the published
    /// kinds besides ([`ToNeighbours`]), whatever these rules say; every other asker is asked by `rules` alone.
    ///
    /// # Panics
    /// Never in practice: the AI catalogs the package ships read (a test holds it).
    #[must_use]
    pub fn with_rules(repo: Arc<R>, owner: Owner, rules: Box<dyn RightsRules>) -> Self {
        let kinds = PersonKinds::new(Accounts::default());
        let catalogs = Arc::new(AiCatalogs::shipped().expect("the shipped AI catalogs read"));
        Self {
            repo,
            owner,
            rules: Box::new(ToNeighbours::new(rules, kinds.clone())),
            kinds,
            declared: declared(),
            commands: handlers(),
            forms: served_forms(&catalogs),
            underway: Underway::new(),
            feeds: Feeds::default(),
            catalogs,
            search: name_search(),
        }
    }

    /// Hand every write to `underway` (the one of the start value): whoever ends the module waits there for it. Without this the
    /// module keeps one of its own that nobody waits for.
    #[must_use]
    pub fn finishing(mut self, underway: Underway) -> Self {
        self.underway = underway;
        self
    }

    /// The one birth of `me.create`, for the start of the service ([`PersonCore::ensure_me`]).
    pub(crate) async fn birth(&self) -> Result<Applied, Refusal> {
        self.fresh_unit().birth().await
    }

    fn fresh_unit(&self) -> Unit<R> {
        Unit {
            repo: self.repo.clone(),
            owner: self.owner.clone(),
            underway: self.underway.clone(),
            catalogs: self.catalogs.clone(),
        }
    }

    /// What the module publishes to its neighbours, and which record is of which kind.
    pub(crate) fn kinds(&self) -> &PersonKinds {
        &self.kinds
    }

    /// The owner of this installation (for the context of the service itself, `bootstrap.rs`).
    pub(crate) fn owner(&self) -> &Owner {
        &self.owner
    }
}

impl<R: PersonRepo + 'static> ModuleRead for PersonCore<R> {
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

    fn declared(&self) -> &Declaration {
        &self.declared
    }

    fn filters(&self, form: &str) -> Option<&Registry<dyn ConditionMaker>> {
        let mut untyped = PageQuery::default();
        form.clone_into(&mut untyped.form);
        self.filters_for(&untyped)
    }

    fn filters_for(&self, query: &PageQuery) -> Option<&Registry<dyn ConditionMaker>> {
        let found = served(&self.forms, query).ok()?;
        found.form.leaves(&self.search)
    }

    async fn page(&self, cx: &Context, q: PageQuery) -> Result<Page, Refusal> {
        // The door tells the kind of a record by its id; it must know the accounts as they are NOW before it cuts the page.
        if from_neighbour(cx) {
            let accounts = self.kinds.accounts();
            accounts
                .refresh(&*self.repo)
                .await
                .map_err(|e| broken(&e))?;
        }
        let found = served(&self.forms, &q)?;
        let mut page = if refused(self.rules(), cx).is_some() {
            Page::default()
        } else {
            let viewer = Viewer::new(self.rules(), cx);
            found.form.page(&*self.repo, &q, &viewer).await?
        };
        page.answered = AnsweredType::of(&found.key);
        Ok(page)
    }

    async fn blob(&self, _cx: &Context, _record: &str, _field: &str) -> Result<Blob, Refusal> {
        Err(refuse(
            "unsupported",
            501,
            "this module has no image or file field",
        ))
    }

    async fn changes(&self, _cx: &Context, _q: ChangesQuery) -> Result<ChangePage, Refusal> {
        Ok(ChangePage::default())
    }

    fn feed(&self, sink: ChangeFeed) {
        if let Some(written) = self.repo.written() {
            self.feeds
                .follow(Ok::<_, std::convert::Infallible>(written), Written, sink);
        }
    }

    fn on_feed_break(&self, sink: FeedBreak) {
        self.feeds.on_break(sink);
    }
}

impl<R: PersonRepo + 'static> Parts for PersonCore<R> {
    type Unit = Unit<R>;

    fn handlers(&self) -> &Handlers<Unit<R>> {
        &self.commands
    }

    fn unit(&self, _cx: &Context) -> Unit<R> {
        self.fresh_unit()
    }

    /// No command of this module can be taken back. The door gets no further than [`Parts::command_of`], which names nothing.
    async fn revert(
        &self,
        _cleared: ClearedRevert<'_>,
        _step: StepRef,
        _at: Utc,
    ) -> Result<Applied, Refusal> {
        Err(refuse(
            "not-revertible",
            422,
            "the birth of the one person is not taken back",
        ))
    }

    /// No change of this module is listed with its command (`changes` is empty), so there is nothing to name: `None` for
    /// every text and every sender, which also tells nobody whether a record exists.
    async fn command_of(&self, _cx: &Context, _change: &str) -> Result<Option<String>, Refusal> {
        Ok(None)
    }
}

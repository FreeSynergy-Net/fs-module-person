//! The kind a record states (`core.human`, `core.ai`) and what `person.facts` answers from it, and the command `actor.kind.change`
//! that marks another record. Each test names what a wrong implementation would get wrong.
//!
//! Pattern: Scenario test over the real store, the real core and the real door; the counter-proofs are the rules of the module (a bot
//! is refused) and the rule of the change (`ActorKind::becomes`).
#![cfg(unix)]

mod at_support;
mod common;
#[macro_use]
mod crud_common;

use std::sync::Arc;

use common::{Repo, invoke, invoke_expect, serve_service};
use crud_common::{refused, rev_of};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_types::BasicValue as _;
use fs_objects::{ActivityFilter, By, Store};
use fs_person::{ActorKind, MeRepo, NewProfile, PersonStore, ProfileRepo, ProfileWrite};
use fs_person_service::{COMMAND_KIND_CHANGE, Owner, PersonCore, PersonService};
use fs_rpc::{AllBots, Ports};
use tokio::task::LocalSet;

/// An account that is not the owner: the one profiles can describe.
const OTHER: &str = "urn:uuid:01900000-0000-7000-8000-0000000000aa";

async fn me_urn(repo: &Repo) -> String {
    repo.me().await.unwrap().unwrap().urn()
}

/// A profile that describes `account` (made behind the service, as the module itself never takes another account in `describes`).
async fn describing(repo: &Repo, account: &str, name: &str) -> String {
    let me = repo.me().await.unwrap().unwrap();
    let by = By::new(me.urn(), me.person_ref());
    let mut new = NewProfile::named(name);
    new.describes = Some(account.to_owned());
    let made = repo.create_profile(&by, new).await.unwrap();
    format!("urn:uuid:{}", made.id)
}

async fn facts(repo: &Repo, account: &str) -> String {
    common::seat::facts_as_group(repo, account).await
}

async fn mark(
    source: &form_source::Client,
    repo: &Repo,
    record: &str,
    to: &str,
    reason: &str,
) -> common::Answer {
    let rev = rev_of(repo, record).await;
    invoke_expect(
        source,
        COMMAND_KIND_CHANGE,
        record,
        &[("to", to), ("reason", reason)],
        &rev,
    )
    .await
}

/// `me.create` runs on the human session of the owner: "me" says `core.human`, so the one person the module is sure about answers `no`.
#[tokio::test(flavor = "current_thread")]
async fn me_born_by_me_create_is_not_an_agent() {
    connected!(source, repo, {
        assert_eq!(
            repo.me().await.unwrap().unwrap().kind,
            Some(ActorKind::Human)
        );
        assert_eq!(
            facts(&repo, &me_urn(&repo).await).await,
            "agent=no supervised=open"
        );
    });
}

/// A profile (made by a human, even one that describes an account) says nothing: no default mark, so the answer is `unknown`.
#[tokio::test(flavor = "current_thread")]
async fn a_profile_made_by_a_human_stays_unknown() {
    connected!(source, repo, {
        describing(&repo, OTHER, "Ana").await;
        let made = invoke(source, "person.profile.create", "", &[("name", "Bo")]).await;
        assert!(!made.failed, "{made:?}");
        assert_eq!(facts(&repo, OTHER).await, "agent=open supervised=open");
        assert_eq!(
            facts(&repo, &made.record).await,
            "agent=open supervised=open"
        );
    });
}

/// A first mark works and `person.facts` answers from it; the mark is logged with the owner as the actor.
#[tokio::test(flavor = "current_thread")]
async fn a_first_mark_is_logged_and_facts_answers_from_it() {
    connected!(source, repo, {
        let profile = describing(&repo, OTHER, "Ana").await;
        let before = repo
            .0
            .activities(&ActivityFilter::default())
            .await
            .unwrap()
            .len();
        let done = mark(
            source,
            &repo,
            &profile,
            "core.human",
            "she wrote it herself",
        )
        .await;
        assert!(!done.failed, "{done:?}");
        assert_eq!(facts(&repo, OTHER).await, "agent=no supervised=open");
        let log = repo.0.activities(&ActivityFilter::default()).await.unwrap();
        assert_eq!(log.len(), before + 1, "the mark is not logged");
        let last = log.last().unwrap();
        assert_eq!(
            last.actor,
            me_urn(&repo).await,
            "the log names another actor"
        );
        assert_eq!(
            last.object.to_string(),
            profile.trim_start_matches("urn:uuid:")
        );
    });
}

/// `core.human` -> `core.ai` is the safe-side correction and is allowed (and logged); `core.ai` -> `core.human` is refused and the
/// answer stays `yes`. A wrong direction would let an AI become a human.
#[tokio::test(flavor = "current_thread")]
async fn human_to_ai_is_allowed_and_ai_to_human_is_refused() {
    connected!(source, repo, {
        let profile = describing(&repo, OTHER, "Sol").await;
        let first = mark(source, &repo, &profile, "core.human", "first guess").await;
        assert!(!first.failed, "{first:?}");
        assert_eq!(facts(&repo, OTHER).await, "agent=no supervised=open");
        let corrected = mark(source, &repo, &profile, "core.ai", "it is an assistant").await;
        assert!(!corrected.failed, "{corrected:?}");
        assert_eq!(facts(&repo, OTHER).await, "agent=yes supervised=open");
        let back = mark(source, &repo, &profile, "core.human", "no").await;
        refused(&back, "form-source-rejected");
        assert_eq!(facts(&repo, OTHER).await, "agent=yes supervised=open");
        let same = mark(source, &repo, &profile, "core.ai", "again").await;
        refused(&same, "form-source-rejected");
    });
}

/// Nothing marks itself: the own record (the anchor, and a profile that describes it) is refused through the command.
#[tokio::test(flavor = "current_thread")]
async fn the_own_record_is_refused() {
    connected!(source, repo, {
        let me = me_urn(&repo).await;
        let mine = describing(&repo, &me, "Me, written down").await;
        for record in [mine, me.clone()] {
            let a = mark(source, &repo, &record, "core.ai", "oops").await;
            refused(&a, "form-source-rejected");
        }
        assert_eq!(facts(&repo, &me).await, "agent=no supervised=open");
    });
}

/// A stale revision, a bad kind, a missing reason and a missing revision are refused and nothing is written.
#[tokio::test(flavor = "current_thread")]
async fn stale_or_malformed_calls_write_nothing() {
    connected!(source, repo, {
        let profile = describing(&repo, OTHER, "Ana").await;
        let rev = rev_of(&repo, &profile).await;
        let moved = invoke_expect(
            source,
            "person.update",
            &profile,
            &[("name", "Ana B.")],
            &rev,
        )
        .await;
        assert!(!moved.failed, "{moved:?}");
        let stale = invoke_expect(
            source,
            COMMAND_KIND_CHANGE,
            &profile,
            &[("to", "core.ai"), ("reason", "x")],
            &rev,
        )
        .await;
        refused(&stale, "form-source-conflict");
        let now = rev_of(&repo, &profile).await;
        for (args, expect, kind) in [
            (
                vec![("to", "core.machine"), ("reason", "x")],
                now.as_str(),
                "form-source-bad-arguments",
            ),
            (
                vec![("to", "core.ai"), ("reason", " ")],
                now.as_str(),
                "form-source-bad-arguments",
            ),
            (
                vec![("to", "core.ai"), ("reason", "x")],
                "",
                "form-source-bad-arguments",
            ),
        ] {
            let a = invoke_expect(source, COMMAND_KIND_CHANGE, &profile, &args, expect).await;
            refused(&a, kind);
        }
        assert_eq!(facts(&repo, OTHER).await, "agent=open supervised=open");
        assert_eq!(rev_of(&repo, &profile).await, now, "a refused call wrote");
    });
}

/// Two profiles describe the account and only one is marked: the records disagree (one says nothing), so the answer is `unknown`.
#[tokio::test(flavor = "current_thread")]
async fn records_that_disagree_answer_unknown() {
    connected!(source, repo, {
        let one = describing(&repo, OTHER, "Ana").await;
        let _two = describing(&repo, OTHER, "Ana (work)").await;
        let done = mark(source, &repo, &one, "core.human", "known").await;
        assert!(!done.failed, "{done:?}");
        assert_eq!(facts(&repo, OTHER).await, "agent=open supervised=open");
    });
}

/// A bot (and a run) cannot mark: the rules refuse it before anything is written. The anchor and the profile are made behind the
/// service, the door is the one of a bot.
#[tokio::test(flavor = "current_thread")]
async fn a_bot_cannot_mark() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    let repo: Repo = Arc::new(PersonStore(
        fs_objects::TursoStore::open_in_memory().await.unwrap(),
    ));
    repo.create_me().await.unwrap();
    let profile = describing(&repo, OTHER, "Ana").await;
    LocalSet::new()
        .run_until(async {
            let owner = Owner::read(&*repo).await.unwrap();
            let service = PersonService::guarding(
                PersonCore::new(repo.clone(), owner.clone()),
                Ports::new(AllBots, owner),
                |_| {},
            );
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let c = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let rev = rev_of(&repo, &profile).await;
            let a = invoke_expect(
                &c.client,
                COMMAND_KIND_CHANGE,
                &profile,
                &[("to", "core.ai"), ("reason", "x")],
                &rev,
            )
            .await;
            assert!(a.failed, "a bot marked: {a:?}");
            assert_eq!(rev_of(&repo, &profile).await, rev, "the refused call wrote");
            let page = repo.page(0, 10).await.unwrap();
            assert_eq!(page[0].kind(), None);
        })
        .await;
}

/// A card that states AI but describes an account is not marked AI by its own kind: the answer of the account counts (here nobody
/// answers for it, so the mark stays empty; a human account never turns AI by a card's kind).
#[tokio::test(flavor = "current_thread")]
async fn a_card_stating_ai_that_describes_an_account_takes_no_mark_from_its_own_kind() {
    connected!(source, repo, {
        let record = describing(&repo, OTHER, "Ghost").await;
        let a = mark(source, &repo, &record, "core.ai", "an assistant").await;
        assert!(!a.failed, "{a:?}");
        let id = record.strip_prefix("urn:uuid:").unwrap().parse().unwrap();
        let card = repo.get(id).await.unwrap().unwrap();
        assert_eq!(card.kind(), Some(ActorKind::Ai));
        // the mark is the answer of the account the card describes, never the card's own kind
        let account = fs_kernel_types::Reference::parse(OTHER).unwrap();
        let asked = fs_person::AccountFacts::ai_answer(&*repo, &account)
            .await
            .unwrap();
        assert_eq!(card.mark(&*repo).await.unwrap(), asked.mark());
    });
}

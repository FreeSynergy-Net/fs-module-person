//! S2 of CUT-person-hybrid: `person.me.choose` as a native of the host, over a real in-memory store. Pattern: Conformance kit
//! (one row per way the word answers; the profiles are made through the shared create word, the anchor through `ensure_anchor`).
#![allow(clippy::result_large_err)]

use std::sync::Arc;

use fs_kernel_interfaces::module::{
    Actor, Applied, Caller, CommandFacts, Context, Declaration, Refusal,
};
use fs_kernel_interfaces::object::{Command, CommandKey, Handlers, KindName, Stamped};
use fs_kernel_rights::RightsCatalog;
use fs_object_host::{
    HostRights, HostUnit, HostedKind, JsonSheet, Natives, SecretArgs, SheetSource as _, facts_of,
    handlers_of, shipped_words, with_natives,
};
use fs_objects::{By, ObjectId, TursoStore};
use fs_person_service::natives::MeChoose;
use fs_record_words::{Fields, RecordUnit as _};
use fs_types::{BasicValue as _, CheckedName as _, PersonArt, PersonRef, Reference, Utc};

const COMMANDS: &str = include_str!("../../../catalog/commands.json");
const FORMS: &str = include_str!("../../../catalog/forms.json");
const CHOOSE: &str = "person.me.choose";

fn person_of(id: ObjectId) -> PersonRef {
    PersonRef {
        id: Reference::parse(&format!("urn:uuid:{id}")).unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
}

struct World {
    unit: HostUnit,
    handlers: Handlers<HostUnit>,
    kind: HostedKind,
    anchor: String,
}

/// A fresh store whose owner is "me" (the anchor of kind `Person` born through `ensure_anchor` when `with_anchor`), the handlers of the
/// sheet plus the native word.
fn world(with_anchor: bool) -> World {
    let rt = rt();
    let store = Arc::new(rt.block_on(TursoStore::open_in_memory()).unwrap());
    let me = ObjectId::new();
    let owner = person_of(me);
    let unit = HostUnit::new(store, By::new("test", owner.clone()));
    let sheet = JsonSheet::new("person", COMMANDS, FORMS);
    let kinds = sheet.kinds().expect("the sheet");
    let kind = kinds
        .iter()
        .find(|k| k.key == "profile")
        .expect("the kind profile")
        .clone();
    let rights =
        HostRights::named("owner-only", &RightsCatalog::standard(), &owner).expect("a rule");
    let shared = handlers_of(&kinds, &shipped_words(), &rights).expect("the host starts");
    let mut facts: Vec<CommandFacts> = kinds.iter().flat_map(|k| facts_of(k).unwrap()).collect();
    facts.push(CommandFacts::new(
        CommandKey::parse(CHOOSE).unwrap(),
        KindName::parse("ContactProfile").unwrap(),
        "Update",
    ));
    let declared = Declaration::of(facts).expect("a declaration");
    let natives = Natives::of(
        vec![Box::new(MeChoose::over((*kind.kind).clone()))],
        sheet.declared_params(),
    );
    let floor = SecretArgs::from_kinds(&kinds);
    let handlers = with_natives(shared, natives, &declared, &floor).expect("starts");
    let anchor = if with_anchor {
        rt.block_on(unit.ensure_anchor(&KindName::parse("Person").unwrap(), &Fields::new()))
            .expect("the anchor")
            .stored
            .id
    } else {
        String::new()
    };
    World {
        unit,
        handlers,
        kind,
        anchor,
    }
}

fn stamped(key: &str, kind: &str, args: &[(&str, &str)], actor: Actor) -> Stamped {
    let mut c = Command::new(
        KindName::parse(kind).unwrap(),
        "Update",
        &CommandKey::parse(key).unwrap(),
    );
    for (path, text) in args {
        c = c.arg(path, text);
    }
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    c.stamped_by_connection(
        Context::from_connection(caller, actor, person_of(ObjectId::new())),
        Utc::from_millis(0),
    )
}

impl World {
    fn run(&self, key: &str, args: &[(&str, &str)]) -> Result<Applied, Refusal> {
        let handler = self.handlers.get(key).expect("a handler");
        rt().block_on(handler.run(
            &self.unit,
            &stamped(key, "ContactProfile", args, Actor::Person),
        ))
    }
    fn profile(&self, name: &str) -> String {
        self.run("profile.create", &[("name", name)])
            .expect("a create")
            .record
    }
    fn describes(&self, id: &str) -> Vec<String> {
        let got = rt()
            .block_on(self.unit.scoped(&self.kind.kind).get(id))
            .unwrap()
            .unwrap();
        got.fields.get("describes").cloned().unwrap_or_default()
    }
}

fn refused(r: Result<Applied, Refusal>) -> String {
    let e = r.expect_err("a refusal");
    format!("{e:?}")
}

#[test]
fn choosing_a_profile_makes_it_the_one_that_describes_me() {
    let w = world(true);
    let id = w.profile("Ada");
    assert_eq!(w.run(CHOOSE, &[("id", &id)]).expect("chosen").record, id);
    assert_eq!(w.describes(&id), vec![w.anchor.clone()]);
}

#[test]
fn choosing_the_same_profile_again_is_done_and_writes_nothing() {
    let w = world(true);
    let id = w.profile("Ada");
    w.run(CHOOSE, &[("id", &id)]).unwrap();
    assert_eq!(
        w.run(CHOOSE, &[("id", &id)]).expect("idempotent").record,
        id
    );
    assert_eq!(w.describes(&id), vec![w.anchor.clone()]);
}

#[test]
fn another_profile_that_already_describes_me_refuses_with_422() {
    let w = world(true);
    let (first, second) = (w.profile("Ada"), w.profile("Bea"));
    w.run(CHOOSE, &[("id", &first)]).unwrap();
    let said = refused(w.run(CHOOSE, &[("id", &second)]));
    assert!(said.contains("rejected") || said.contains("422"), "{said}");
    assert!(
        w.describes(&second).is_empty(),
        "nothing is written for the second"
    );
}

#[test]
fn an_unknown_profile_and_a_missing_id_are_refused() {
    let w = world(true);
    let said = refused(w.run(
        CHOOSE,
        &[("id", "urn:uuid:00000000-0000-0000-0000-000000000000")],
    ));
    assert!(
        said.contains("unknown-record") || said.contains("404"),
        "{said}"
    );
    let said = refused(w.run(CHOOSE, &[]));
    assert!(said.contains("bad") || said.contains("missing"), "{said}");
}

#[test]
fn without_the_anchor_me_is_not_created_404() {
    let w = world(false);
    let said = refused(w.run(
        CHOOSE,
        &[("id", "urn:uuid:00000000-0000-0000-0000-000000000001")],
    ));
    assert!(
        said.contains("not created") || said.contains("404"),
        "{said}"
    );
}

#[test]
fn a_trashed_profile_is_refused() {
    let w = world(true);
    let id = w.profile("Ada");
    let got = rt()
        .block_on(w.unit.scoped(&w.kind.kind).get(&id))
        .unwrap()
        .unwrap();
    rt().block_on(
        w.unit
            .scoped(&w.kind.kind)
            .write(vec![fs_record_words::Write::on(
                &id,
                &got.revision,
                fs_record_words::WriteKind::Trash(true),
            )]),
    )
    .expect("trashed");
    let said = refused(w.run(CHOOSE, &[("id", &id)]));
    assert!(said.contains("trash") || said.contains("422"), "{said}");
}

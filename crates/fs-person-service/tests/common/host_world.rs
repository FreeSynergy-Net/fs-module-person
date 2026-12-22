//! The host world of the person rows: a real in-memory store, the handlers of the sheet plus the natives, the stamped asks.
//! Pattern: Object Mother.
#![allow(clippy::result_large_err, dead_code)]

use std::sync::Arc;

use fs_kernel_interfaces::module::{
    Actor, Applied, Caller, CommandFacts, Context, Declaration, Refusal,
};
use fs_kernel_interfaces::object::{Command, CommandKey, KindName, Stamped};
use fs_kernel_rights::RightsCatalog;
use fs_kernel_types::{BasicValue as _, CheckedName as _, PersonArt, PersonRef, Reference, Utc};
use fs_object_host::{
    HostRights, HostUnit, HostedKind, JsonSheet, Natives, ObjectHost, SheetSource as _, facts_of,
    shipped_words,
};
use fs_objects::{ObjectId, TursoStore};
use fs_person_service::natives::{
    Delete, Facts, KindChange, MeChoose, MeCreate, NamesFind, NamesGet, OnePerson, PeopleList,
};
use fs_record_words::{Fields, RecordUnit as _};
use fs_rpc::handled::Parts;

pub const COMMANDS: &str = include_str!("../../../../catalog/commands.json");
pub const FORMS: &str = include_str!("../../../../catalog/forms.json");
pub const CHOOSE: &str = "person.me.choose";
pub const CREATE: &str = "me.create";
pub const DELETE: &str = "person.delete";
pub const KIND: &str = "actor.kind.change";
pub const FACTS: &str = "person.facts";
pub const NAMES_GET: &str = "people.names.get";
pub const NAMES_FIND: &str = "people.names.find";

pub fn person_of(id: ObjectId) -> PersonRef {
    PersonRef {
        id: Reference::parse(&format!("urn:uuid:{id}")).unwrap(),
        art: PersonArt::Person,
        abzug: None,
    }
}

pub fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
}

pub struct World {
    pub unit: HostUnit,
    pub host: ObjectHost,
    pub owner: PersonRef,
    pub kind: HostedKind,
    pub anchor: String,
}

/// A fresh store whose owner is "me" (the anchor of kind `Person` born through `ensure_anchor` when `with_anchor`), the handlers of the
/// sheet plus the native word.
pub fn world(with_anchor: bool) -> World {
    let store = Arc::new(rt().block_on(TursoStore::open_in_memory()).unwrap());
    let w = world_over(store, &format!("urn:uuid:{}", ObjectId::new()));
    if with_anchor {
        let anchor = rt()
            .block_on(
                w.unit
                    .ensure_anchor(&KindName::parse("Person").unwrap(), &Fields::new()),
            )
            .expect("the anchor")
            .stored
            .id;
        return World { anchor, ..w };
    }
    w
}

/// The host over a store that exists already, its owner being the person `owner` (a urn:uuid); no anchor is born here.
pub fn world_over(store: Arc<TursoStore>, owner: &str) -> World {
    let me: ObjectId = owner.strip_prefix("urn:uuid:").unwrap().parse().unwrap();
    let owner = person_of(me);
    let sheet = JsonSheet::new("person", &with_projections(), FORMS);
    let kinds = sheet.kinds().expect("the sheet");
    let kind = kinds
        .iter()
        .find(|k| k.key == "profile")
        .expect("the kind profile")
        .clone();
    let rights =
        HostRights::named("owner-only", &RightsCatalog::standard(), &owner).expect("a rule");
    let mut facts: Vec<CommandFacts> = kinds.iter().flat_map(|k| facts_of(k).unwrap()).collect();
    facts.push(CommandFacts::new(
        CommandKey::parse(CHOOSE).unwrap(),
        KindName::parse("ContactProfile").unwrap(),
        "Update",
    ));
    facts.push(CommandFacts::new(
        CommandKey::parse(CREATE).unwrap(),
        KindName::parse("ContactProfile").unwrap(),
        "Create",
    ));
    facts.push(CommandFacts::new(
        CommandKey::parse(DELETE).unwrap(),
        KindName::parse("ContactProfile").unwrap(),
        "Delete",
    ));
    facts.push(CommandFacts::new(
        CommandKey::parse(KIND).unwrap(),
        KindName::parse("ContactProfile").unwrap(),
        "Update",
    ));
    facts.push(CommandFacts::new(
        CommandKey::parse(FACTS).unwrap(),
        KindName::parse("Person").unwrap(),
        "View",
    ));
    for key in [NAMES_GET, NAMES_FIND] {
        facts.push(CommandFacts::new(
            CommandKey::parse(key).unwrap(),
            KindName::parse("Person").unwrap(),
            "View",
        ));
    }
    let declared = Declaration::of(facts).expect("a declaration");
    let natives = Natives::of(
        vec![
            Box::new(MeChoose::over((*kind.kind).clone())),
            Box::new(MeCreate::over((*kind.kind).clone())),
            Box::new(Delete::over((*kind.kind).clone())),
            Box::new(KindChange::over((*kind.kind).clone())),
            Box::new(Facts),
            Box::new(NamesGet),
            Box::new(NamesFind),
        ],
        sheet.declared_params(),
    );
    let natives = natives.with_projections(sheet.projections(&kinds).expect("the projections"));
    let natives = natives.with_pages(vec![Box::new(PeopleList), Box::new(OnePerson)]);
    let host = ObjectHost::start_with(
        "person",
        store,
        owner.clone(),
        rights,
        declared,
        kinds,
        &shipped_words(),
        natives,
    )
    .expect("the host starts");
    let unit = Parts::unit(&host, &owner_context(&owner));
    let anchor = owner.id.canonical();
    World {
        unit,
        host,
        owner,
        kind,
        anchor,
    }
}

/// The context of the owner of the installation: a person on a connection.
pub fn owner_context(owner: &PersonRef) -> Context {
    let caller = Caller::Connection {
        system_id: "1000".into(),
        system_name: None,
    };
    Context::from_connection(caller, Actor::Person, owner.clone())
}

pub fn stamped(key: &str, kind: &str, args: &[(&str, &str)], actor: Actor) -> Stamped {
    stamped_on(key, kind, args, None, None, actor)
}

pub fn stamped_on(
    key: &str,
    kind: &str,
    args: &[(&str, &str)],
    record: Option<&str>,
    expect: Option<&str>,
    actor: Actor,
) -> Stamped {
    let mut c = Command::new(
        KindName::parse(kind).unwrap(),
        "Update",
        &CommandKey::parse(key).unwrap(),
    );
    for (path, text) in args {
        c = c.arg(path, text);
    }
    if let Some(id) = record {
        c = c.on(id);
    }
    c.what.expect = expect.and_then(fs_kernel_interfaces::module::RevisionToken::from_wire_text);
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
    pub fn run(&self, key: &str, args: &[(&str, &str)]) -> Result<Applied, Refusal> {
        let handler = Parts::handlers(&self.host).get(key).expect("a handler");
        rt().block_on(handler.run(
            &self.unit,
            &stamped(key, "ContactProfile", args, Actor::Person),
        ))
    }
    /// A word on one record, with the revision the caller saw (`None`: none sent).
    pub fn run_on(
        &self,
        key: &str,
        record: &str,
        expect: Option<&str>,
    ) -> Result<Applied, Refusal> {
        self.run_on_with(key, record, expect, &[])
    }
    pub fn run_on_with(
        &self,
        key: &str,
        record: &str,
        expect: Option<&str>,
        args: &[(&str, &str)],
    ) -> Result<Applied, Refusal> {
        let handler = Parts::handlers(&self.host).get(key).expect("a handler");
        let asked = stamped_on(
            key,
            "ContactProfile",
            args,
            Some(record),
            expect,
            Actor::Person,
        );
        rt().block_on(handler.run(&self.unit, &asked))
    }
    pub fn revision(&self, id: &str) -> String {
        rt().block_on(self.unit.scoped(&self.kind.kind).get(id))
            .unwrap()
            .unwrap()
            .revision
    }
    pub fn profile(&self, name: &str) -> String {
        self.run("profile.create", &[("name", name)])
            .expect("a create")
            .record
    }
    pub fn describes(&self, id: &str) -> Vec<String> {
        let got = rt()
            .block_on(self.unit.scoped(&self.kind.kind).get(id))
            .unwrap()
            .unwrap();
        got.fields.get("describes").cloned().unwrap_or_default()
    }
}

pub fn refused(r: Result<Applied, Refusal>) -> String {
    let e = r.expect_err("a refusal");
    format!("{e:?}")
}

pub fn describing(w: &World, name: &str, account: &str) -> String {
    let id = w.profile(name);
    let _ = rt()
        .block_on(
            w.unit
                .scoped(&w.kind.kind)
                .write(vec![fs_record_words::Write::on(
                    &id,
                    &w.revision(&id),
                    fs_record_words::WriteKind::Update({
                        let mut f = fs_record_words::Fields::new();
                        f.insert("describes".into(), vec![account.to_owned()]);
                        f
                    }),
                )]),
        )
        .expect("describes");
    id
}

/// The sheet of the module with the projection `names` the S4 sheet will declare (the tool does not write the key yet).
fn with_projections() -> String {
    let mut sheet: serde_json::Value = serde_json::from_str(COMMANDS).expect("the sheet");
    sheet["projections"] = serde_json::json!({
        "names": {
            "words": [NAMES_GET, NAMES_FIND],
            "kinds": [
                {"kind": "profile", "fields": ["name", "describes", "actorKind"]},
                {"kind": "people", "fields": ["actorKind"]},
            ],
        }
    });
    sheet.to_string()
}

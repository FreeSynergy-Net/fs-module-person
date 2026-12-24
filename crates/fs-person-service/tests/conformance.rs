//! The conformance suite of the contract `module_v1` (crate `fs-kernel-module`, level 1) against the real service of this module over the
//! sample data. It holds rule 11c in particular: every row whose `may` lists `person.update` or `person.delete` (both declare
//! `expect: required`) carries a non-empty `revision`.
//!
//! Pattern: Template Method (the rules are the suite's; this file is the fixture: client, declared forms and commands from the
//! catalog files, one valid call). A rule the fixture cannot set up is skipped by the suite, never passed.
#![cfg(unix)]

mod at_support;
mod common;

use common::{seeded, serve_service};
use fs_kernel_interfaces::formsource_capnp::form_source;
use fs_kernel_module::conformance::run_conformance;
use fs_kernel_module::{
    CommandKind, DeclaredCommand, DeclaredForm, FormSourceFixture, ModuleCatalog, Sample, Verify,
};
use fs_kernel_types::CheckedName as _;
use fs_person_service::{COMMAND_CREATE, COMMAND_PROFILE_CREATE, FORM_ROWS, PROVIDER};
use serde_json::Value;
use tokio::task::LocalSet;

/// The profile "describes me" of the sample: the record the single-record form is read for.
const FIRST: &str = "urn:uuid:01900000-0000-7000-8000-000000000001";

struct Person {
    client: form_source::Client,
}

fn commands_json() -> &'static str {
    include_str!("../../../catalog/commands.json")
}

impl FormSourceFixture for Person {
    fn client(&self) -> form_source::Client {
        self.client.clone()
    }

    fn level(&self) -> u32 {
        fs_person_service::LEVEL
    }

    fn provider(&self) -> Option<&str> {
        Some(PROVIDER)
    }

    fn forms(&self) -> Vec<DeclaredForm> {
        let file: Value =
            serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
        // `forms.json` lists a form once per type of its source (`Profile`, then `Person`); the profiles are read here, so the first
        // entry of a key counts (the suite reads without a source type and would read the second as the same form).
        let mut seen = std::collections::BTreeSet::new();
        file.as_array()
            .unwrap()
            .iter()
            .filter(|f| seen.insert(f["name"].as_str().unwrap().to_owned()))
            .map(|f| {
                let key = format!(
                    "{}@{}",
                    f["name"].as_str().unwrap(),
                    f["version"].as_str().unwrap()
                );
                // `tiles` is served from the same projection as `rows` (the module sends the superset, the frontend chooses, see
                // `rows.rs`), so it carries `nicknames` too, which its entry in `forms.json` does not list: the fields of the
                // projection are declared here (card in CHECKLIST.md).
                let mut fields: Vec<String> =
                    f["fields"].as_object().unwrap().keys().cloned().collect();
                if f["name"] == "tiles" {
                    fields.push("nicknames".to_owned());
                }
                let mut form = DeclaredForm::new(&key, fields);
                form.scope = match f["name"].as_str().unwrap() {
                    // the AI settings of a record that is no AI actor: the form is walked on its empty page
                    "single-record" | "ai-settings" => FIRST.into(),
                    "ai-choices" => "transport".into(),
                    "rows" | "tiles" => "all".into(),
                    _ => String::new(),
                };
                form
            })
            .collect()
    }

    fn commands(&self) -> Vec<DeclaredCommand> {
        ModuleCatalog::parse(commands_json())
            .unwrap()
            .declared_commands(|key| {
                if key.as_str() == COMMAND_CREATE || key.as_str() == COMMAND_PROFILE_CREATE {
                    CommandKind::Set
                } else {
                    CommandKind::Record
                }
            })
    }

    /// Only the create: the suite sends no revision, so a call of an `expect: required` command (update, delete) is not a sample
    /// here; those are called with the revision of the row in `crud_expect.rs`.
    fn samples(&self) -> Vec<Sample> {
        let mut create = Sample::new(COMMAND_PROFILE_CREATE, "");
        create.args = vec![("name".into(), "Zed Conformance".into())];
        create.makes_record = true;
        create.verify = Verify::Value {
            form: FORM_ROWS.to_owned(),
            record: None,
            path: "label".into(),
            text: "Zed Conformance".into(),
        };
        vec![create]
    }
}

#[tokio::test(flavor = "current_thread")]
async fn the_suite_of_module_v1_passes_on_the_person_service() {
    let dir = tempfile::Builder::new().prefix("fs").tempdir().unwrap();
    LocalSet::new()
        .run_until(async {
            let service = common::open(seeded().await).await;
            let (socket, _stop) = serve_service(dir.path(), service).await;
            let source = fs_rpc::connect::<form_source::Client>(&at_support::at(&socket))
                .await
                .unwrap();
            let fixture = Person {
                client: source.client.clone(),
            };
            let report = run_conformance(&fixture).await;
            assert!(report.failures().is_empty(), "{:#?}", report.failures());
            assert!(report.checked() > 20, "{}", report.checked());
        })
        .await;
}

/// The suite is not vacuous for rule 11c: a fixture whose commands say `expect: required` on the commands of a row is the case, and
/// the declared file says so for exactly update, delete and the kind change (a mutation of the file would make the rule skip).
#[test]
fn the_declared_commands_make_rule_11c_run() {
    let required: Vec<String> = ModuleCatalog::parse(commands_json())
        .map(|catalog| catalog.declared_commands(|_| CommandKind::Record))
        .unwrap_or_default()
        .into_iter()
        .filter(|c| c.expect.is_required())
        .map(|c| c.key.as_str().to_owned())
        .collect();
    assert_eq!(
        required,
        ["person.update", "person.delete", "actor.kind.change"]
    );
}

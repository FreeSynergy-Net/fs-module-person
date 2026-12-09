//! The edit dialog of a host: every parameter of a profile command names the record field it sets (`Param.field`), and sending a
//! shown value back costs nothing.
//!
//! Pattern: Contract test (the declaration against `catalog/forms.json`) + Scenario test (against the real service).
#![cfg(unix)]

mod common;
#[macro_use]
mod crud_common;

use std::collections::BTreeSet;

use common::invoke;
use crud_common::{create, id_of};
use fs_module::{CommandKind, DeclaredCommand, read_commands};
use fs_person::{MeRepo, ProfileRepo};
use fs_person_service::COMMAND_UPDATE;
use serde_json::Value;

/// The profile commands of `catalog/commands.json` as the host reads them.
fn declared() -> Vec<DeclaredCommand> {
    read_commands(include_str!("../../../catalog/commands.json"), |_| {
        CommandKind::Record
    })
    .unwrap()
}

/// The field of the record a parameter sets, as the host reads it: the declared `field`, else its own name.
fn fact(p: &fs_module::Param) -> &str {
    p.field.as_deref().unwrap_or(&p.name)
}

#[test]
fn every_parameter_of_a_profile_command_names_a_field_the_record_form_serves() {
    // the host fills the edit dialog from the page of the chosen record: a parameter whose field that form lacks opens empty
    let forms: Value = serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
    let (name, version) = fs_person_service::FORM_RECORD.split_once('@').unwrap();
    let served: BTreeSet<&str> = forms
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["type"] == "Profile" && f["name"] == name && f["version"] == version)
        .expect("the record form of the profiles")["map"]["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f.as_str().unwrap())
        .collect();
    let read = declared();
    for key in ["person.profile.create", "person.update"] {
        let command = read.iter().find(|c| c.key == key).unwrap();
        assert!(!command.params.is_empty(), "{key}");
        for p in &command.params {
            assert!(
                served.contains(fact(p)),
                "{key}: {} sets {:?}, which {name}@{version} does not serve",
                p.name,
                fact(p)
            );
        }
    }
}

/// What each parameter of `person.update` declares it sets is where its value really lands: a `field` naming another field of the
/// record (phones for the e-mail) would fill the dialog with the wrong fact.
#[tokio::test(flavor = "current_thread")]
async fn each_parameter_writes_the_field_it_declares() {
    let declared = declared();
    let params = &declared
        .iter()
        .find(|c| c.key == COMMAND_UPDATE)
        .unwrap()
        .params;
    connected!(source, repo, {
        let made = create(source, &[("name", "Old Name")]).await;
        let id = id_of(&made.record);
        let values: Vec<(&str, String)> = params
            .iter()
            .map(|p| (p.name.as_str(), format!("value of {}", p.name)))
            .collect();
        let pairs: Vec<(&str, &str)> = values.iter().map(|(n, v)| (*n, v.as_str())).collect();
        let done = invoke(source, COMMAND_UPDATE, &made.record, &pairs).await;
        assert!(!done.failed, "{done:?}");
        let after = repo.get(id).await.unwrap().unwrap();
        for (p, (_, value)) in params.iter().zip(&values) {
            let field = fact(p);
            assert_eq!(
                after.values(field).unwrap_or_default(),
                [value.as_str()],
                "{} declares {field}",
                p.name
            );
        }
    });
}

/// A dialog filled through `field` shows one of several addresses and sends it back as it is: the parts of that address stay.
#[tokio::test(flavor = "current_thread")]
async fn the_shown_address_sent_back_keeps_its_parts() {
    connected!(source, repo, {
        let made = create(source, &[("name", "Old Name"), ("address", "placeholder")]).await;
        let id = id_of(&made.record);
        // an address in parts, made behind the service, as an import would have
        {
            use fs_objects::{By, Store, Write};
            let mut o = repo.0.get(id).await.unwrap().unwrap();
            let mut card = repo.get(id).await.unwrap().unwrap().card;
            let address = card.addresses.values_mut().next().unwrap();
            address.full = None;
            address.components = serde_json::from_value(serde_json::json!([
                { "kind": "name", "value": "Main Street" },
                { "kind": "locality", "value": "Town" }
            ]))
            .unwrap();
            o.content = card.to_value();
            let a = repo.me().await.unwrap().unwrap();
            let by = By::new(a.urn(), a.person_ref());
            repo.0
                .write_by(
                    &by,
                    vec![Write::Put {
                        object: o,
                        expect: None,
                    }],
                )
                .await
                .unwrap();
        }
        let before = repo.get(id).await.unwrap().unwrap();
        let shown = before.values("addresses").unwrap().remove(0);
        let done = invoke(source, COMMAND_UPDATE, &made.record, &[("address", &shown)]).await;
        assert!(!done.failed, "{done:?}");
        let after = repo.get(id).await.unwrap().unwrap();
        assert_eq!(after.card.addresses, before.card.addresses);
    });
}

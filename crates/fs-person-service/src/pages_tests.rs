//! Which form of the module answers: what is registered, and the rows against a clash of form keys between two types.
//!
//! Pattern: Contract test – `catalog/forms.json` is the declaration, the registry must agree with it.

use fs_kernel_interfaces::module::{PageQuery, ServedKey, TargetType};
use fs_kernel_interfaces::object::Keyed as _;
use fs_objects::TursoStore;
use std::sync::Arc;

use fs_person::{PROFILE, PersonStore};
use fs_person_ai::AiCatalogs;
use serde_json::Value;

use super::{served, served_forms};

/// The older minors that are served beside the file.
const OLDER: [(&str, &str); 2] = [(PROFILE, "rows@1.0.0"), (PROFILE, "single-record@1.2.0")];

/// The form served to a neighbour module only (the kind `PersonFacts`): a host draws it nowhere, so the file does not declare it.
const NEIGHBOURS: [(&str, &str); 1] = [("PersonFacts", "single-record@1.3.0")];

/// What must be served, as (type, `name@x.y.z`): the file in its order, then the older minors, then the forms of the neighbours.
fn wanted() -> Vec<(String, String)> {
    let file: Value = serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
    let text = |f: &Value, key: &str| f[key].as_str().unwrap().to_owned();
    let declared = file.as_array().unwrap().iter().map(|f| {
        let form = format!("{}@{}", text(f, "name"), text(f, "version"));
        (text(f, "type"), form)
    });
    let older = OLDER.map(|(t, f)| (t.to_owned(), f.to_owned()));
    let neighbours = NEIGHBOURS.map(|(t, f)| (t.to_owned(), f.to_owned()));
    declared.chain(older).chain(neighbours).collect()
}

fn catalogs() -> Arc<AiCatalogs> {
    Arc::new(AiCatalogs::shipped().unwrap())
}

fn keys() -> Vec<ServedKey> {
    let key = |(t, f): &(String, String)| ServedKey::new(TargetType::parse(t)?, f);
    wanted().iter().map(|w| key(w).unwrap()).collect()
}

#[test]
fn every_form_of_the_file_is_served_in_its_order_and_beside_it_only_the_older_minors() {
    let served = served_forms::<PersonStore<TursoStore>>(&catalogs());
    let served: Vec<ServedKey> = served.into_iter().map(|s| s.key).collect();
    assert_eq!(served, keys());
}

/// The key is (type, form): two types may serve one form key, but an asker that names no type must keep what it got before the
/// second type was appended, so the profile entry always comes first.
#[test]
fn where_two_types_share_a_form_key_the_profile_is_declared_first() {
    let keys = keys();
    let mut shared = 0;
    for (at, one) in keys.iter().enumerate() {
        for other in &keys[at + 1..] {
            // the forms of the neighbours are asked with their type, never without one
            let of_neighbours = NEIGHBOURS
                .iter()
                .any(|(t, _)| other.source_type().as_str() == *t);
            if one.same_form(other) && !of_neighbours {
                shared += 1;
                assert_eq!(
                    one.source_type().as_str(),
                    PROFILE,
                    "{one:?} before {other:?}"
                );
            }
        }
    }
    assert_eq!(
        shared, 2,
        "rows@1.1 and single-record@1.3 are shared with the persons"
    );
}

/// The two keys the persons once squatted below the profile forms are gone (`tiles@1.0`, `single-record@1.1`).
#[test]
fn the_squatted_person_keys_are_gone() {
    let served = served_forms::<PersonStore<TursoStore>>(&catalogs());
    for s in served {
        for gone in ["tiles@1.0.0", "single-record@1.1.0"] {
            let squat = ServedKey::new(s.key.source_type().clone(), gone).unwrap();
            assert!(!s.key.same_form(&squat), "{:?}", s.key);
        }
    }
}

/// Untyped asker: the profile forms, as before. Typed `Person`: the persons, with the same form key.
#[test]
fn an_untyped_ask_of_a_shared_key_is_answered_by_the_profile_a_person_ask_by_the_person() {
    let forms = served_forms::<PersonStore<TursoStore>>(&catalogs());
    for form in ["rows@1.1.0", "single-record@1.3.0"] {
        let mut q = PageQuery::default();
        form.clone_into(&mut q.form);
        assert_eq!(
            served(&forms, &q).unwrap().key.source_type().as_str(),
            PROFILE
        );
        let q = q.of_type(TargetType::parse("Person").unwrap());
        assert_eq!(
            served(&forms, &q).unwrap().key.source_type().as_str(),
            "Person"
        );
    }
}

#[test]
fn a_named_type_gets_its_own_form_or_nothing() {
    let forms = served_forms::<PersonStore<TursoStore>>(&catalogs());
    let ask = |form: &str, source: Option<&str>| {
        let mut q = PageQuery::default();
        form.clone_into(&mut q.form);
        if let Some(s) = source {
            q = q.of_type(TargetType::parse(s).unwrap());
        }
        served(&forms, &q).map(|s| s.key.source_type().as_str().to_owned())
    };
    for (kind, form) in wanted() {
        assert_eq!(ask(&form, Some(&kind)).unwrap(), kind);
        // an asker without a type keeps the first declared entry of the form: the profile where a key is shared
        let first = wanted().into_iter().find(|(_, f)| *f == form).unwrap().0;
        assert_eq!(ask(&form, None).unwrap(), first);
        let other = if kind == PROFILE { "Person" } else { PROFILE };
        if wanted().iter().any(|(t, f)| t == other && *f == form) {
            continue; // a shared key: the other type has its own entry
        }
        let refused = ask(&form, Some(other)).unwrap_err();
        assert_eq!(refused.kind().key(), "unknown-form", "{form} for {other}");
    }
}

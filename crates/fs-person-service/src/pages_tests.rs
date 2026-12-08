//! Which form of the module answers: what is registered, and the rows against a clash of form keys between two types.
//!
//! Pattern: Contract test – `catalog/forms.json` is the declaration, the registry must agree with it.

use fs_interfaces::forms::parse_key;
use fs_interfaces::module::{PageQuery, ServedKey, TargetType};
use fs_objects::TursoStore;
use fs_person::{PROFILE, PersonStore};
use serde_json::Value;

use super::{served, served_forms};

/// The older minors that are served beside the file.
const OLDER: [(&str, &str); 2] = [(PROFILE, "rows@1.0.0"), (PROFILE, "single-record@1.2.0")];

/// What must be served, as (type, `name@x.y.z`): the file in its order, then the older minors.
fn wanted() -> Vec<(String, String)> {
    let file: Value = serde_json::from_str(include_str!("../../../catalog/forms.json")).unwrap();
    let text = |f: &Value, key: &str| f[key].as_str().unwrap().to_owned();
    let declared = file.as_array().unwrap().iter().map(|f| {
        let form = format!("{}@{}", text(f, "name"), text(f, "version"));
        (text(f, "type"), form)
    });
    let older = OLDER.map(|(t, f)| (t.to_owned(), f.to_owned()));
    declared.chain(older).collect()
}

fn keys() -> Vec<ServedKey> {
    let key = |(t, f): &(String, String)| ServedKey::new(TargetType::parse(t)?, f);
    wanted().iter().map(|w| key(w).unwrap()).collect()
}

#[test]
fn every_form_of_the_file_is_served_in_its_order_and_beside_it_only_the_older_minors() {
    let served = served_forms::<PersonStore<TursoStore>>();
    let served: Vec<ServedKey> = served.into_iter().map(|s| s.key).collect();
    assert_eq!(served, keys());
}

/// The door passes no type on yet: a form served for two types would give the second one the records of the first.
#[test]
fn no_form_key_is_served_for_two_types() {
    let keys = keys();
    for (at, one) in keys.iter().enumerate() {
        for other in &keys[at + 1..] {
            assert!(!one.same_form(other), "{one:?} and {other:?}");
        }
    }
}

/// A frontend that asks an older minor of a profile form must never get persons: every profile key of a name lies above every
/// key of another type of that name.
#[test]
fn no_profile_form_key_is_below_another_types_key_of_the_same_name() {
    let all = wanted();
    let split = |form: &str| {
        let (name, v) = parse_key(form).unwrap();
        (name.to_owned(), (v.major, v.minor))
    };
    for (_, profile) in all.iter().filter(|(t, _)| t == PROFILE) {
        for (kind, other) in all.iter().filter(|(t, _)| t != PROFILE) {
            let ((name, mine), (taken, theirs)) = (split(profile), split(other));
            assert!(
                name != taken || mine > theirs,
                "{profile} of a profile is not above {other} of {kind}"
            );
        }
    }
}

#[test]
fn a_named_type_gets_its_own_form_or_nothing() {
    let forms = served_forms::<PersonStore<TursoStore>>();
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
        assert_eq!(ask(&form, None).unwrap(), kind);
        let other = if kind == PROFILE { "Person" } else { PROFILE };
        let refused = ask(&form, Some(other)).unwrap_err();
        assert_eq!(refused.kind, "unknown-form", "{form} for {other}");
    }
}

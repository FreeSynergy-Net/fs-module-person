//! The search of the persons through the module's own door: the wrapper cuts first and asks the leaf about what is left.
//!
//! Pattern: Scenario test over the in-process link.

use std::rc::Rc;
use std::sync::Arc;

use fs_kernel_interfaces::module::{Actor, ModuleRead as _, PageQuery, TargetType, Value};
use fs_kernel_interfaces::object::{ConditionSpec, Dispatch};
use fs_kernel_way::Caller;
use fs_person::SampleRepo;
use fs_rpc::Start;
use tokio::task::LocalSet;

use fs_kernel_types::{CheckedName as _, KindName};

use crate::{FORM_ROWS, Owner, PersonCore, build_over};

fn person_kind() -> KindName {
    KindName::parse("Person").expect("a kind")
}

fn search(text: &str) -> PageQuery {
    let mut spec = ConditionSpec::default();
    "people.name".clone_into(&mut spec.kind);
    spec.args = vec![Value::new("text", text)];
    let mut query = PageQuery::default();
    FORM_ROWS.clone_into(&mut query.form);
    query.source_type = TargetType::parse("Person");
    query.only(spec)
}

#[tokio::test(flavor = "current_thread")]
async fn the_persons_are_found_by_the_shown_name_and_no_contact_is() {
    LocalSet::new()
        .run_until(async {
            let me = Caller::made_up("1000", None);
            let start = Start::new(crate::test_data::unused_data(), |_: &Caller| Actor::Person)
                .with_self_caller(me.clone());
            let service = build_over(Arc::new(SampleRepo::new()), &start)
                .await
                .unwrap();
            let seat = service.guarded.ports().seat(&me, None).map(Rc::new);
            let over = service.guarded.linked(seat);
            let found = over.page(&person_kind(), search("amara")).await.unwrap();
            assert_eq!(
                found.records.len(),
                1,
                "the one person, not her contact cards"
            );
            // "John Q. Public" is a written-down contact: no person, never found
            let none = over.page(&person_kind(), search("john")).await.unwrap();
            assert_eq!(none.records.len(), 0);
            let repo = Arc::new(SampleRepo::new());
            let core = PersonCore::new(repo.clone(), Owner::read(&*repo).await.unwrap());
            assert!(core.filters_for(&search("x")).is_some());
            assert!(
                core.filters(FORM_ROWS).is_none(),
                "only the persons are searched here"
            );
        })
        .await;
}

//! What the module publishes to its neighbours: the kinds, and which record is of which.
//!
//! Pattern: Specification (`RecordKinds` of fs-rpc: the module's own knowledge of what kind a record is) over a snapshot of the
//! accounts the module knows. The kinds are `Person` (the record of a person, its account id) and `PersonFacts` (what the module
//! says about that person for a neighbour that decides on it: ONE record per person, its id the account id behind
//! [`FACTS_ID_PREFIX`]). A neighbour cannot send a command, so what `person.facts` answers is read as a record of this kind.
//! Deviation: `RecordKinds` is synchronous and a store is not, so the accounts are a snapshot taken by the module before it
//! answers a neighbour ([`Accounts::refresh`]); a record the snapshot does not hold has no kind and is not shown (fail closed).
//! A profile is never a person: its id is no account, so it is of no published kind.

use std::collections::BTreeSet;
use std::sync::{Arc, RwLock};

use fs_kernel_types::{BasicValue as _, CheckedName as _, KindName};
use fs_person::{Person, PersonRepo};
use fs_rpc::{KindSet, RecordKinds};

use crate::forms::{FACTS_ID_PREFIX, KIND_PERSON, KIND_PERSON_FACTS};

/// How many profiles one read of the store takes.
const BATCH: usize = 100;

/// The accounts of the persons the module knows, as the last [`refresh`](Self::refresh) saw them. Cloning shares the snapshot.
#[derive(Clone, Debug, Default)]
pub(crate) struct Accounts(Arc<RwLock<BTreeSet<String>>>);

impl Accounts {
    /// Read the persons of `repo` again.
    ///
    /// # Errors
    /// The store fails: the snapshot stays as it was.
    pub(crate) async fn refresh<R: PersonRepo + ?Sized>(&self, repo: &R) -> fs_objects::Result<()> {
        let known = Person::known(repo).await?;
        // One id names ONE record across the kinds: an account that is spelled like the id of a profile is no person here
        // (fail closed), whatever a card says it describes.
        let mut profiles = BTreeSet::new();
        loop {
            let batch = repo.page(profiles.len(), BATCH).await?;
            let read = batch.len();
            profiles.extend(batch.iter().map(|p| format!("urn:uuid:{}", p.id)));
            if read < BATCH {
                break;
            }
        }
        let accounts = known
            .iter()
            .map(|p| p.account().canonical())
            .filter(|a| !profiles.contains(a))
            .collect();
        // A poisoned lock still holds a set; it is replaced whole.
        *self
            .0
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = accounts;
        Ok(())
    }

    fn holds(&self, account: &str) -> bool {
        self.0
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains(account)
    }
}

/// Pattern: Specification - which record of the module is of which published kind.
#[derive(Clone, Debug)]
pub(crate) struct PersonKinds {
    accounts: Accounts,
    person: KindName,
    facts: KindName,
}

impl PersonKinds {
    pub(crate) fn new(accounts: Accounts) -> Self {
        let name = |k| KindName::parse(k).expect("the kind constants are well formed names");
        Self {
            accounts,
            person: name(KIND_PERSON),
            facts: name(KIND_PERSON_FACTS),
        }
    }

    /// The kinds the module publishes: the persons and what it says about them.
    pub(crate) fn published(&self) -> KindSet {
        KindSet::of([self.person.clone(), self.facts.clone()])
    }

    /// The snapshot, to refresh.
    pub(crate) fn accounts(&self) -> &Accounts {
        &self.accounts
    }
}

impl RecordKinds for PersonKinds {
    /// An id that is an account is a person; an id that is [`FACTS_ID_PREFIX`] and an account is its facts; an id that is
    /// both (an account that spells like a facts id) or none is of no kind: one id names ONE record.
    fn kind_of(&self, record: &str) -> Option<KindName> {
        let person = self.accounts.holds(record);
        let facts = record
            .strip_prefix(FACTS_ID_PREFIX)
            .is_some_and(|account| self.accounts.holds(account));
        match (person, facts) {
            (true, false) => Some(self.person.clone()),
            (false, true) => Some(self.facts.clone()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds_of(accounts: &[&str]) -> PersonKinds {
        let kinds = PersonKinds::new(Accounts::default());
        let set = accounts.iter().map(|a| (*a).to_owned()).collect();
        *kinds.accounts().0.write().unwrap() = set;
        kinds
    }

    #[test]
    fn a_person_and_its_facts_have_their_kinds_and_nothing_else_has_one() {
        let kinds = kinds_of(&["urn:uuid:a", "urn:uuid:b"]);
        let kind = |id: &str| kinds.kind_of(id).map(|k| k.to_string());
        assert_eq!(kind("urn:uuid:a").as_deref(), Some(KIND_PERSON));
        let facts = format!("{FACTS_ID_PREFIX}urn:uuid:b");
        assert_eq!(kind(&facts).as_deref(), Some(KIND_PERSON_FACTS));
        for none in [
            "",
            "urn:uuid:c",
            "facts:",
            "urn:uuid:a ",
            &format!("{FACTS_ID_PREFIX}urn:uuid:c"),
        ] {
            assert_eq!(kind(none), None, "{none:?}");
        }
    }

    #[test]
    fn an_id_that_is_both_is_of_no_kind() {
        let clash = format!("{FACTS_ID_PREFIX}urn:uuid:a");
        let kinds = kinds_of(&["urn:uuid:a", &clash]);
        assert_eq!(kinds.kind_of(&clash), None);
    }

    #[test]
    fn the_published_kinds_are_the_two() {
        let set = kinds_of(&[]).published();
        let names: Vec<String> = set.iter().map(ToString::to_string).collect();
        assert_eq!(names, [KIND_PERSON, KIND_PERSON_FACTS]);
    }
}

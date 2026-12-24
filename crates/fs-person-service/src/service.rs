//! The factory of the capability of one connection.
//!
//! Pattern: Factory – `PersonService` hands every connection the `FormSource` of the one `Guarded<Handled<PersonCore>>` (rights
//! asked by `PersonRules` before every change and every read, never by this file). Who the caller is comes from whoever makes the
//! connection (the system on a socket, the composition root in a linked program); a connection whose caller the system does not
//! tell is dropped by fs-rpc and reported to `refused`. The caller is admitted and typed (a person or a bot, by the ports the
//! composition root gave), never recorded: nothing a client sends names an actor, and the log has the anchor as the actor of its
//! birth. Deviation: none. This file chooses no source of "person or bot"; the service is built by `build.rs`.

use std::rc::Rc;

use fs_kernel_types::PersonRef;
use fs_person::PersonRepo;
use fs_rpc::handled::{Handled, ReadForms};
use fs_rpc::{Attested, Guarded, PerConnection, Ports, ReaderList};
use fs_kernel_way::{Caller, CallerError};

use crate::core::PersonCore;
use crate::forms::{FORM_RECORD, FORM_ROWS, KIND_PERSON};
use crate::search::NAME_LEAF;

/// The forms and the search leaf of the persons: what the read words answer from and what a proof is asked over.
fn people_forms() -> ReadForms {
    let mut forms = ReadForms::new(FORM_ROWS, FORM_RECORD);
    forms.search = Some(NAME_LEAF.to_owned());
    forms
}

/// The service: one repository behind one guarded core, one `FormSource` per connection.
pub struct PersonService<R: PersonRepo + 'static> {
    pub(crate) guarded: Guarded<Handled<PersonCore<R>>>,
    refused: Rc<dyn Fn(&CallerError)>,
    /// The anchor the store holds, set by `build.rs` after the birth and by nobody else.
    anchored: Option<PersonRef>,
}

impl<R: PersonRepo + 'static> PersonService<R> {
    /// Serve `core` behind the wrapper with `ports` (the one way `FormSource` leaves this module). It tells no composition root a
    /// "me" ([`build_over`](crate::build_over) does).
    ///
    /// # Panics
    /// Never in practice: the declared commands and the handlers are constants of this crate and are equal.
    pub fn guarding(
        core: PersonCore<R>,
        ports: Ports,
        refused: impl Fn(&CallerError) + 'static,
    ) -> Self {
        // What is published is named once, here; WHO may read it is named by [`readable_by`](Self::readable_by) (after this,
        // because `publishes` starts the door's list again).
        let kinds = core.kinds().clone();
        let guarded = Guarded::new(
            Handled::new(core).expect("declared = handled, a test of handler.rs holds it"),
            ports,
        )
        .publishes(kinds.published(), kinds);
        Self {
            guarded: guarded.readable(KIND_PERSON, &people_forms()),
            refused: Rc::new(refused),
            anchored: None,
        }
    }

    /// Let the door prove that its asker may see a person, for a neighbour module that redeems it. The proof passes the same
    /// read door as the record of a person (the rules of the owner); a person it does not show is proven to nobody. Without this
    /// call the module proves nothing.
    #[must_use]
    pub(crate) fn proving(self) -> Self {
        Self {
            guarded: self.guarded.provable(KIND_PERSON, &people_forms()),
            ..self
        }
    }

    /// The modules that may read what this module publishes (its kinds `Person` and `PersonFacts`); nobody else gets a read
    /// link, whatever it says it reads. Without this call nobody does. [`build_over`](crate::build_over) gives the list of
    /// `data/readers.toml` ([`shipped_readers`](crate::shipped_readers)).
    #[must_use]
    pub fn readable_by(self, readers: ReaderList) -> Self {
        Self {
            guarded: self.guarded.readable_by(readers),
            ..self
        }
    }

    /// The door for ONE peer the HOST has proven (`Attested::Module(provider)`: the seat of that module, held by the door to its
    /// profile `seat.<provider>` of `data/seats.toml`). THE wiring point of the module seat: the starter, which owns the
    /// connection, makes one such door per module that is linked or connected to this one and serves only that peer on it. Never
    /// give it to a door that also serves a person's window. Until the starter hands an attestation nobody calls this, so a
    /// seat-only command answers nobody (fail closed).
    #[must_use]
    pub fn attested_as(self, attested: Attested) -> Self {
        Self {
            guarded: self.guarded.with_attested(attested),
            ..self
        }
    }

    /// Tell `refused` when the system did not say who is on a connection.
    #[must_use]
    pub fn reporting(mut self, refused: impl Fn(&CallerError) + 'static) -> Self {
        self.refused = Rc::new(refused);
        self
    }

    /// The stored anchor, after the birth.
    pub(crate) fn born(mut self, me: PersonRef) -> Self {
        self.anchored = Some(me);
        self
    }

    // Read by the maker only.
    #[cfg_attr(not(feature = "maker"), allow(dead_code))]
    pub(crate) fn anchored(&self) -> Option<&PersonRef> {
        self.anchored.as_ref()
    }
}

impl<R: PersonRepo + 'static> PerConnection for PersonService<R> {
    fn bootstrap(&mut self, caller: &Caller) -> capnp::capability::Client {
        self.guarded.connect(caller).client
    }

    fn refused(&mut self, why: &CallerError) {
        (self.refused)(why);
    }
}

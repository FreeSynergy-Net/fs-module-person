//! The maker of the person module for a program that links it in.
//!
//! Pattern: Abstract Factory (`fs_rpc::Maker`, key = provider id) over the one [`build`]. It needs no module: it is the source of
//! persons, and a linked composition root learns who "me" is from [`Made::me`] of exactly this module. Deviation: none. The
//! catalog is compiled in from copies inside the crate (`data/`), each held byte for byte equal to the installed file by a test; the words (`data/texts/`) are packed from
//! `texts/` as the packaging step packs them, held by `tests/packed_texts.rs`.

use std::io;
use std::pin::Pin;

use capnp::capability::Client;
use fs_kernel_interfaces::object::Keyed;
use fs_kernel_types::PersonRef;
use fs_rpc::{Attested, CatalogFile, Made, Maker, Readable, ReaderList, Redeemable, Start};
use fs_kernel_way::{Caller};

use crate::build::build;
use crate::forms::PROVIDER;
use crate::service::PersonService;

/// The files an installed module has in its folder, with its packed words (installed below `texts/`). The list is generated.
const CATALOG: &[CatalogFile] = &include!("../data/catalog.rs");

/// The maker of the module `person` (always over its store, never over the sample data).
#[derive(Clone, Copy, Debug, Default)]
pub struct PersonMaker;

/// The entry point every linked module has at its lib root: what a generated program lists.
#[must_use]
pub fn maker() -> Box<dyn Maker> {
    Box::new(PersonMaker)
}

impl Keyed for PersonMaker {
    fn key(&self) -> &str {
        PROVIDER
    }
}

impl Maker for PersonMaker {
    fn needs(&self) -> &[&str] {
        &[]
    }

    fn catalog(&self) -> &'static [CatalogFile] {
        CATALOG
    }

    fn make(&self, start: Start) -> Pin<Box<dyn Future<Output = io::Result<Box<dyn Made>>> + '_>> {
        Box::pin(async move {
            let made: Box<dyn Made> = Box::new(build(&start).await?);
            Ok(made)
        })
    }
}

impl<R: fs_person::PersonRepo + 'static> Made for PersonService<R> {
    /// The connection of the WINDOW of the program: the guarded door of this module makes it (the program's attestation stands for
    /// this ONE connection; the door keeps its own). Without this the default refuses, and a linked window finds no person.
    fn window(&mut self, caller: &Caller, attested: Attested) -> Option<Client> {
        Made::window(&mut self.guarded, caller, attested)
    }

    /// The anchor the store holds, or nothing (a service that was not built by [`build`], or the sample data).
    fn me(&self) -> Option<PersonRef> {
        self.anchored().cloned()
    }

    /// The door of this module: a neighbour that needs `person` gets a redeem-only link to it and nothing else. It proves
    /// what [`build`] made provable (nothing over the sample data).
    fn redeemable(&self) -> Option<&dyn Redeemable> {
        Some(&self.guarded)
    }

    /// The door neighbours read the published kinds at (`Person`, `PersonFacts`); who gets a link is [`Made::readers`].
    fn readable(&self) -> Option<&dyn Readable> {
        Some(&self.guarded)
    }

    /// The modules that may read this one: the list of `data/readers.toml` (the group module); nobody else.
    fn readers(&self) -> &ReaderList {
        self.guarded.reader_list()
    }
}

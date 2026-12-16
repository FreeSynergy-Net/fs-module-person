//! `fs-person`: the person module of FreeSynergy. It knows the one person of this installation (the anchor) and the
//! profiles (contact cards, RFC 9553) that describe it or hang on nobody.
//!
//! Pattern: Repository – the ports [`MeRepo`] (reads and creates "me"), [`ProfileRepo`] (reads profiles) and both together
//! ([`PersonRepo`]); the stores behind them ([`StoreMe`], [`StoreProfiles`], [`PersonStore`], the sample data [`SampleRepo`])
//! are adapters that can be exchanged. [`StoreOwner`] hands the anchor to everybody
//! who needs the local owner. [`Row`] is a projection of a profile for the list.
//!
//! Profiles are written by [`ProfileWrite`] (make, change, delete a contact) and read by [`ProfileRepo`]. There is never a second person next to the anchor.

mod account;
mod anchor;
mod anchor_profiles;
mod catalog_file;
mod describe;
mod facts;
mod fields;
mod kind;
mod kind_write;
mod list;
mod marks;
mod owner;
mod person_repo;
mod person_store;
mod person_type;
mod persons;
mod preferred;
mod profile;
mod profile_patch;
mod profile_ports;
mod profile_steps;
mod profile_store;
mod profile_write;
mod profiles;
mod repo;
mod revision;
mod row;
mod sample;
mod sample_data;
mod shown;
mod shown_text;
mod store;
mod values;
mod written;

pub use account::{AccountFacts, AiAnswer};
pub use anchor::Anchor;
pub use catalog_file::{read_type_catalog, type_catalog_bytes, type_registry};
pub use describe::{DESCRIBES, PROFILE, PROGRAM, ProfileType};
pub use facts::facts_about;
pub use kind::{ActorKind, KIND_KEY, KIND_REASON_KEY, NotAKind};
pub use kind_write::KindWrite;
pub use list::{Listing, list_page, list_total};
pub use owner::StoreOwner;
pub use person_repo::PersonRepo;
pub use person_store::PersonStore;
pub use person_store::PersonStore as StoreMe;
pub use person_type::{NAME, PersonType};
pub use persons::{DisplayName, Naming, Person};
pub use preferred::{COLUMNS, preferred};
pub use profile::{CONTENT_TYPE, Profile, TYPE as PROFILE_TYPE, UNLISTED_KINDS};
pub use profile_store::StoreProfiles;
pub use profile_write::{NewProfile, ProfilePatch, ProfileWrite};
pub use profiles::ProfileRepo;
pub use repo::{Created, MeRepo};
pub use revision::RevisionWire;
pub use row::{Row, State};
pub use sample::SampleRepo;
pub use sample_data::{sample_anchor, sample_profiles};
pub use values::values_of;
pub use written::{Stale, Written};

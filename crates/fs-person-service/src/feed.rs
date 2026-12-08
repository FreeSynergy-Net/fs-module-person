//! What this module tells about a written change, for the feed of the contract.
//!
//! Pattern: Strategy (`fs_kernel_service_kit::feed::Describe`) – the record is the written object, there are no scopes. A change of
//! the profile that describes "me" changes the name of the person: it is a change of this module like any other, so a host that
//! holds a name reads it anew. Who may hear of it is asked by the door per subscriber. Deviation: none.

use std::collections::BTreeSet;
use std::convert::Infallible;

use fs_kernel_service_kit::change::Seen;
use fs_kernel_service_kit::feed::Describe;
use fs_objects::Activity;

pub(crate) struct Written;

impl Describe for Written {
    type Error = Infallible;

    async fn seen(&self, a: &Activity) -> Result<Seen, Infallible> {
        Ok(Seen {
            object: format!("urn:uuid:{}", a.object),
            undoes: None,
        })
    }

    async fn scopes(&self, _: &Activity) -> Result<BTreeSet<String>, Infallible> {
        Ok(BTreeSet::new())
    }
}

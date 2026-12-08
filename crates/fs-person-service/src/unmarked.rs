//! An older minor of a form, served beside the new one.
//!
//! Pattern: Decorator over a [`ServedForm`]. Deviation: none.

use fs_interfaces::forms::MARK_CHANNEL;
use fs_interfaces::module::{Page, PageQuery};
use fs_interfaces::object::{Keyed, Reply};
use fs_person::PersonRepo;

use crate::pages::ServedForm;
use crate::viewer::Viewer;

/// Pattern: Decorator – an older minor of a form, served beside the new one: the same page without the channel `mark`, which
/// that minor does not have. The catalog declares the newest minor only; a frontend that asks the older one is still answered.
pub(crate) struct Unmarked<F>(pub(crate) String, pub(crate) F);

impl<F: Send + Sync> Keyed for Unmarked<F> {
    fn key(&self) -> &str {
        &self.0
    }
}

impl<R: PersonRepo, F: ServedForm<R> + Send + Sync> ServedForm<R> for Unmarked<F> {
    fn page<'a>(
        &'a self,
        repo: &'a R,
        q: &'a PageQuery,
        viewer: &'a Viewer<'a>,
    ) -> Reply<'a, Page> {
        let newer = self.1.page(repo, q, viewer);
        Box::pin(async move {
            let mut page = newer.await?;
            for record in &mut page.records {
                record.values.retain(|v| v.path != MARK_CHANNEL);
            }
            Ok(page)
        })
    }
}

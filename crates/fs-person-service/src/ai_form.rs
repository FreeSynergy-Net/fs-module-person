//! The forms of the AI section: `ai-settings` (the settings of ONE AI actor, read; changed through its four commands) and
//! `ai-choices` (the names a catalog allows: the options of a command field).
//!
//! Pattern: Strategy (two more [`ServedForm`] objects) + Tell, don't ask – the form says what the actor has and what the holder may
//! run; it changes nothing (the four commands of `ai_change.rs` do, and they refuse every caller that is not the holder, so a
//! reader that is no holder sees the values and no command, and a rule path is added NOWHERE here). A record that is no AI actor
//! of this module, an unknown id and a card the asker may not name answer the SAME empty page. Deviation: none.

#![allow(clippy::result_large_err)] // `Refusal` is the one refusal type of the contract `ModuleCore`

use std::sync::Arc;

use fs_kernel_interfaces::module::{Page, PageQuery, RecordView, Refusal, Value};
use fs_kernel_interfaces::object::Reply;
use fs_person::PersonRepo;
use fs_person_ai::AiCatalogs;

use crate::ai_change::{
    COMMAND_AI_RENAME, COMMAND_AI_SET_MODEL, COMMAND_AI_SET_ROLE, COMMAND_AI_SET_TRANSPORT,
};
use crate::forms::{broken, refuse};
use crate::pages::{ServedForm, limit_of, place_of, profile_id};
use crate::viewer::Viewer;

/// The settings of one AI actor: the scope is the id of its record (`urn:uuid:...`).
pub(crate) struct AiSettingsForm;
/// The names of one catalog: the scope is the sort (`transport`, `model`, `role`).
pub(crate) struct AiChoicesForm(pub(crate) Arc<AiCatalogs>);

impl<R: PersonRepo> ServedForm<R> for AiSettingsForm {
    fn page<'a>(
        &'a self,
        repo: &'a R,
        q: &'a PageQuery,
        viewer: &'a Viewer<'a>,
    ) -> Reply<'a, Page> {
        Box::pin(settings_page(repo, &q.scope, viewer))
    }
}

impl<R: PersonRepo> ServedForm<R> for AiChoicesForm {
    fn page<'a>(&'a self, repo: &'a R, q: &'a PageQuery, _: &'a Viewer<'a>) -> Reply<'a, Page> {
        Box::pin(async move {
            // while the store has no "me" the first start reads every form once, with no scope: the empty page, never a refusal
            if self.0.names_of(&q.scope).is_none()
                && repo.me().await.map_err(|e| broken(&e))?.is_none()
            {
                let mut page = Page::default();
                page.total = Some(0);
                return Ok(page);
            }
            choices_page(&self.0, q)
        })
    }
}

/// The commands the holder runs on the settings, one per change.
const CHANGES: [&str; 4] = [
    COMMAND_AI_RENAME,
    COMMAND_AI_SET_TRANSPORT,
    COMMAND_AI_SET_MODEL,
    COMMAND_AI_SET_ROLE,
];

async fn settings_page<R: PersonRepo + ?Sized>(
    repo: &R,
    scope: &str,
    viewer: &Viewer<'_>,
) -> Result<Page, Refusal> {
    let mut page = Page::default();
    page.total = Some(0);
    let Some(id) = profile_id(scope) else {
        // while the store has no "me" the first start reads every form once: nothing exists to name, the answer is the empty page
        if repo.me().await.map_err(|e| broken(&e))?.is_none() {
            return Ok(page);
        }
        let why = "the scope of the AI settings is the id of the actor (urn:uuid:...)";
        return Err(refuse("unknown-scope", 404, why));
    };
    // a repository without the AI section (the sample data) has no AI actor to show; the real store always has it, so no test reaches this
    let Some(ai) = repo.ai() else {
        return Ok(page);
    };
    let Some(held) = ai.of(id).await.map_err(|e| broken(&e))? else {
        return Ok(page);
    };
    // the settings of an actor whose card is gone: the store removes both together, so a test cannot make this state; the answer is the same empty page
    let Some(card) = repo.get(id).await.map_err(|e| broken(&e))? else {
        return Ok(page);
    };
    if !viewer.may_name(&card) {
        return Ok(page);
    }
    let settings = &held.settings;
    let mut view = RecordView::default();
    view.id = format!("urn:uuid:{id}");
    view.values = vec![
        Value::new("name", &card.card.display_name()),
        Value::new("holder", &settings.holder.text()),
        Value::new("transport", settings.transport.as_str()),
        Value::new("model", settings.model.as_str()),
        Value::new("role", settings.role.as_str()),
    ];
    // only the holder is offered the changes (the commands refuse everybody else anyway)
    if viewer.is_account(settings.holder.account()) {
        view.may = CHANGES.map(str::to_owned).to_vec();
    }
    page.records = vec![view];
    page.total = Some(1);
    Ok(page)
}

fn choices_page(catalogs: &AiCatalogs, q: &PageQuery) -> Result<Page, Refusal> {
    let Some(names) = catalogs.names_of(&q.scope) else {
        let why = "the scope of the AI choices is a sort: transport, model or role";
        return Err(refuse("unknown-scope", 404, why));
    };
    let from = place_of(&q.cursor)?;
    let total = names.len();
    let mut page = Page::default();
    page.total = u64::try_from(total).ok();
    page.records = names
        .into_iter()
        .skip(from)
        .take(limit_of(q.limit))
        .map(|name| {
            let mut view = RecordView::default();
            name.clone_into(&mut view.id);
            view.values = vec![Value::new("label", name)];
            view
        })
        .collect();
    let end = from.saturating_add(page.records.len());
    if end < total {
        page.next = end.to_string();
    }
    Ok(page)
}

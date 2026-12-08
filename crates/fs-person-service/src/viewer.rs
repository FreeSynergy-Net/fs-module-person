//! The one asker of a page, as a form may ask about it.
//!
//! Pattern: Adapter – the rules of the module bound to the context of one read. A form that takes a value of one record onto
//! another asks here first, because the wrapper only screens the record it is handed, not the record the value came from.
//! Deviation: the time of the question is the clock of the system, as the wrapper's own default.

use std::time::{SystemTime, UNIX_EPOCH};

use fs_interfaces::module::{Ask, Context, READ_COMMAND, RightsRules};
use fs_person::{NAME, Profile};
use fs_types::Utc;

/// The rules and who asks.
pub(crate) struct Viewer<'a> {
    rules: &'a dyn RightsRules,
    cx: &'a Context,
}

impl<'a> Viewer<'a> {
    pub(crate) fn new(rules: &'a dyn RightsRules, cx: &'a Context) -> Self {
        Self { rules, cx }
    }

    /// Whether the asker may take the name of `profile`: may read that record, and neither its `label` nor its `name` is hidden.
    pub(crate) fn may_name(&self, profile: &Profile) -> bool {
        let id = format!("urn:uuid:{}", profile.id);
        // a clock before 1970 or beyond i64 asks about the start of time
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let at = Utc::from_millis(i64::try_from(since.as_millis()).unwrap_or_default());
        let read = Ask::new(self.cx, READ_COMMAND, Some(&id), at);
        self.rules.may(&read).is_allowed()
            && ["label", NAME]
                .iter()
                .all(|field| self.rules.hidden(self.cx, &id, field).is_none())
    }
}

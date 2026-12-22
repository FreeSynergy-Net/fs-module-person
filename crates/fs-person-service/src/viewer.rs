//! The one asker of a page, as a form may ask about it.
//!
//! Pattern: Adapter – the rules of the module bound to the context of one read. A form that takes a value of one record onto
//! another asks here first, because the wrapper only screens the record it is handed, not the record the value came from.
//! Deviation: the time of the question is the clock of the system, as the wrapper's own default.

use std::time::{SystemTime, UNIX_EPOCH};

use fs_kernel_interfaces::module::{Ask, Context, READ_COMMAND, RightsRules};
use fs_kernel_types::{Reference, Utc};
use fs_person::{NAME, Profile};

/// The rules and who asks.
pub(crate) struct Viewer<'a> {
    rules: &'a dyn RightsRules,
    cx: &'a Context,
}

impl<'a> Viewer<'a> {
    pub(crate) fn new(rules: &'a dyn RightsRules, cx: &'a Context) -> Self {
        Self { rules, cx }
    }

    /// Whether the asker is a neighbour's link and may read the record of the person `account` and its `name` is not hidden: for a neighbour that is the
    /// published kind `Person`, which is published whole (with the name of the person).
    pub(crate) fn may_show_person(&self, account: &str) -> bool {
        // Only a neighbour's link reads a person whole; for every other asker each card still counts by itself.
        if !crate::neighbours::from_neighbour(self.cx) {
            return false;
        }
        let at = Self::now();
        let read = Ask::new(self.cx, READ_COMMAND, Some(account), at);
        self.rules.decide(&read).granted().is_some()
            && self.rules.hidden(self.cx, account, NAME).is_none()
    }

    fn now() -> Utc {
        // a clock before 1970 or beyond i64 asks about the start of time
        let since = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        Utc::from_millis(i64::try_from(since.as_millis()).unwrap_or_default())
    }

    /// Whether the asker IS the person `account` (the holder of an AI actor): what an offered command depends on.
    pub(crate) fn is_account(&self, account: &Reference) -> bool {
        self.cx.person().id == *account
    }

    /// Whether the asker may take the name of `profile`: may read that record, and neither its `label` nor its `name` is hidden.
    pub(crate) fn may_name(&self, profile: &Profile) -> bool {
        let id = format!("urn:uuid:{}", profile.id);
        let read = Ask::new(self.cx, READ_COMMAND, Some(&id), Self::now());
        self.rules.decide(&read).granted().is_some()
            && ["label", NAME]
                .iter()
                .all(|field| self.rules.hidden(self.cx, &id, field).is_none())
    }
}

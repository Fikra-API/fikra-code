//! One-time notice about the daily cap on a free model.
//!
//! Currently unwired: nothing calls notice_for. It is kept because the text is
//! the corrected one, and wiring it is a one-liner when the surface exists.
//!
//! This used to say free-model prompts are stored and used for training. That
//! stopped being true: https://fikraapi.co.ke/privacy states free-model prompts
//! are not used for training, and the cap is what bounds usage instead. A CLI
//! that tells a developer the opposite of the privacy policy is worse than no
//! notice at all, so the text now matches the policy.

/// Marker written into `FIKRA_HOME` so the notice is shown once per install.
#[allow(dead_code)]
pub(crate) const NOTICE_MARKER: &str = "free_tier_notice_shown";

/// Models on the free tier. Matched by suffix so a dated build still counts.
#[allow(dead_code)]
pub(crate) fn is_free_tier(model: &str) -> bool {
    model.ends_with("-free") || model == "qwen3.8-27b-free"
}

/// The notice text, or `None` when it should not be shown.
#[allow(dead_code)]
pub(crate) fn notice_for(model: &str, already_shown: bool) -> Option<String> {
    if already_shown || !is_free_tier(model) {
        return None;
    }
    Some(format!(
        "You are on {model}, the free model: 200 requests and 2M tokens a day, \
         reset at 00:00 UTC. Prompts on the free model are not used for training. \
         For confidential code, switch with /model to a paid model and set \
         FIKRA_ZDR=true."
    ))
}

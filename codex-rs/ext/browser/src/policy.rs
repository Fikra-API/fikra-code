//! Origin policy: which sites the agent may open, and what it may do there.
//!
//! The rules come from `[browser_use]` in config (already merged across layers).
//! Anything not explicitly denied is allowed, which matches the existing schema:
//! `access = "deny"` blocks, omission permits.

use std::collections::BTreeMap;

use serde::Deserialize;

/// A rule for one origin (scheme + host + optional port).
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct OriginRule {
    pub(crate) access: Option<AllowDeny>,
    pub(crate) downloads: Option<AllowDeny>,
    pub(crate) uploads: Option<AllowDeny>,
    pub(crate) full_cdp_access: Option<AllowDeny>,
}

/// Mirrors the config's `allow` / `deny` requirement values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum AllowDeny {
    Allow,
    Deny,
}

impl AllowDeny {
    fn denies(self) -> bool {
        matches!(self, Self::Deny)
    }
}

/// The parsed `[browser_use]` table relevant to enforcement.
#[derive(Debug, Default, Clone, Deserialize)]
#[serde(default)]
pub(crate) struct BrowserUsePolicy {
    /// Kept for the session: whether the profile survives the thread.
    pub(crate) allow_history_access: Option<bool>,
    pub(crate) default_origin_policy: Option<OriginRule>,
    pub(crate) origins: Option<BTreeMap<String, OriginRule>>,
}

impl BrowserUsePolicy {
    /// Reads the policy from the fully merged config table.
    ///
    /// Returns `None` when the table is absent or malformed, which means
    /// "no restrictions": the feature itself is already gated separately.
    pub(crate) fn from_merged_config(merged: &toml::Value) -> Option<Self> {
        let table = merged.get("browser_use")?.clone();
        table.try_into().ok()
    }

    /// Whether the session profile should be kept after the thread ends.
    pub(crate) fn keep_history(&self) -> bool {
        self.allow_history_access.unwrap_or(false)
    }

    /// The rule that governs `origin`, if any.
    fn rule_for(&self, origin: &str) -> Option<&OriginRule> {
        if let Some(origins) = &self.origins
            && let Some(rule) = origins.get(origin)
        {
            return Some(rule);
        }
        self.default_origin_policy.as_ref()
    }

    /// Fails when navigation to `url` is denied.
    pub(crate) fn check_navigation(&self, url: &str) -> Result<(), String> {
        let origin = origin_of(url)?;
        if let Some(rule) = self.rule_for(&origin)
            && rule.access.is_some_and(AllowDeny::denies)
        {
            return Err(format!(
                "browser policy denies access to {origin}. Change \
                 [browser_use.origins.\"{origin}\"] access in config.toml to allow it."
            ));
        }
        Ok(())
    }

    /// Fails when the page is not allowed to start a download.
    ///
    /// A click that triggers a download is the common case: the page initiates
    /// it, so the policy is checked against the page's origin before the click
    /// is performed.
    pub(crate) fn check_download(&self, url: &str) -> Result<(), String> {
        let origin = origin_of(url)?;
        if let Some(rule) = self.rule_for(&origin)
            && rule.downloads.is_some_and(AllowDeny::denies)
        {
            return Err(format!(
                "browser policy denies downloads from {origin}. Change \
                 [browser_use.origins.\"{origin}\"] downloads in config.toml to allow them."
            ));
        }
        Ok(())
    }

    /// Fails when raw CDP evaluation is denied for `url`'s origin.
    pub(crate) fn check_full_cdp(&self, url: &str) -> Result<(), String> {
        let origin = origin_of(url)?;
        if let Some(rule) = self.rule_for(&origin)
            && rule.full_cdp_access.is_some_and(AllowDeny::denies)
        {
            return Err(format!(
                "browser policy denies full CDP access to {origin}"
            ));
        }
        Ok(())
    }
}

/// Reduces a URL to `scheme://host[:port]`, which is the key the config uses.
pub(crate) fn origin_of(url: &str) -> Result<String, String> {
    let parsed = url::Url::parse(url).map_err(|err| format!("not a valid URL: {err}"))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| format!("{url} has no host"))?;
    match parsed.port() {
        Some(port) => Ok(format!("{}://{}:{}", parsed.scheme(), host, port)),
        None => Ok(format!("{}://{}", parsed.scheme(), host)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn policy(toml_text: &str) -> BrowserUsePolicy {
        let value: toml::Value = toml::from_str(toml_text).expect("valid toml");
        BrowserUsePolicy::from_merged_config(&value).expect("policy parses")
    }

    #[test]
    fn missing_table_means_no_policy() {
        let value: toml::Value = toml::from_str("model = \"x\"").expect("toml");
        assert!(BrowserUsePolicy::from_merged_config(&value).is_none());
    }

    #[test]
    fn origin_denial_blocks_navigation_and_names_the_key() {
        let policy = policy(
            r#"
            [browser_use.origins."https://example.com"]
            access = "deny"
            "#,
        );
        let error = policy
            .check_navigation("https://example.com/page")
            .expect_err("should be denied");
        assert!(error.contains("https://example.com"), "{error}");
        assert!(error.contains("browser_use.origins"), "{error}");
    }

    #[test]
    fn unlisted_origin_is_allowed() {
        let policy = policy(
            r#"
            [browser_use.origins."https://example.com"]
            access = "deny"
            "#,
        );
        policy
            .check_navigation("https://other.test/")
            .expect("allowed");
    }

    #[test]
    fn default_policy_applies_when_origin_is_not_listed() {
        let policy = policy(
            r#"
            [browser_use.default_origin_policy]
            access = "deny"
            "#,
        );
        policy.check_navigation("https://anywhere.test/").expect_err("denied");
    }

    #[test]
    fn history_access_is_opt_in() {
        assert!(!policy("[browser_use]").keep_history());
        assert!(policy("[browser_use]\nallow_history_access = true").keep_history());
    }

    #[test]
    fn origins_include_non_default_ports() {
        assert_eq!(
            origin_of("http://localhost:3000/a/b").unwrap(),
            "http://localhost:3000"
        );
        assert_eq!(origin_of("https://x.test/p").unwrap(), "https://x.test");
    }

    #[test]
    fn downloads_can_be_denied_independently_of_browsing() {
        let policy = policy(
            r#"
            [browser_use.origins."https://files.test"]
            access = "allow"
            downloads = "deny"
            "#,
        );
        policy.check_navigation("https://files.test/a").expect("browsing ok");
        let error = policy.check_download("https://files.test/a").expect_err("denied");
        assert!(error.contains("downloads"), "{error}");
    }

    #[test]
    fn downloads_are_allowed_by_default() {
        let policy = policy(
            r#"
            [browser_use.origins."https://files.test"]
            downloads = "deny"
            "#,
        );
        // Browsing the site is still fine; so is downloading from elsewhere.
        policy.check_navigation("https://files.test/").expect("browsing allowed");
        policy
            .check_download("https://other.test/x")
            .expect("not listed, allowed");
    }

    #[test]
    fn full_cdp_denial_is_separate_from_access() {
        let policy = policy(
            r#"
            [browser_use.origins."https://example.com"]
            access = "allow"
            full_cdp_access = "deny"
            "#,
        );
        policy.check_navigation("https://example.com/").expect("navigation ok");
        policy
            .check_full_cdp("https://example.com/")
            .expect_err("cdp denied");
    }
}

//! Fluent-based localization (ADR-0004).
//!
//! All desktop UI strings live in the workspace `locales/*.ftl` files and are
//! compiled into this crate with `include_str!`, so localization has no
//! runtime file dependency and works from any install layout. Rules:
//!
//! * M0 ships **en** (default) and **id** end to end; the remaining seed
//!   locales are added in M8 (tech_debt #9, `docs/tech_debt.md`).
//! * Messages that need runtime values (`{$id}`, `{$pid}`, …) are formatted
//!   **on the Rust side** with [`Translator::message_with`] and handed to the
//!   frontend as finished strings. The frontend bundle only receives static
//!   keys ([`STATIC_KEYS`]) — a value containing `{$…}` never crosses the
//!   boundary.
//! * Key parity between `en.ftl` and every other locale is enforced by unit
//!   tests here and by `.github/scripts/check_i18n.sh` in CI.
//!
//! The CLI prints plain English diagnostic output for M0 (decision D-009 in
//! `docs/decision.md`); this module exists for UI strings.

use std::collections::HashMap;

use fluent::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

use crate::error::{CoreError, Result};
use crate::service::{PortProtocol, ServiceKind, ServiceState};

/// Default locale (ADR-0004).
pub const LOCALE_EN: &str = "en";
/// Fully reviewed locale shipped in M0 (Bahasa Indonesia).
pub const LOCALE_ID: &str = "id";
pub const LOCALE_ES: &str = "es";
pub const LOCALE_FR: &str = "fr";
pub const LOCALE_DE: &str = "de";
pub const LOCALE_PT_BR: &str = "pt-BR";
pub const LOCALE_ZH_CN: &str = "zh-CN";
pub const LOCALE_RU: &str = "ru";
pub const LOCALE_JA: &str = "ja";
pub const LOCALE_KO: &str = "ko";
pub const LOCALE_AR: &str = "ar";
pub const LOCALE_HI: &str = "hi";

/// Locales that ship with M0. Order = switcher order.
/// en (default) and id were written for M0 and unit-reviewed; the remaining
/// ten are machine-drafted and pending native review (tech_debt #9).
pub const SUPPORTED_LOCALES: &[&str] = &[
    LOCALE_EN,
    LOCALE_ID,
    LOCALE_ES,
    LOCALE_FR,
    LOCALE_DE,
    LOCALE_PT_BR,
    LOCALE_ZH_CN,
    LOCALE_RU,
    LOCALE_JA,
    LOCALE_KO,
    LOCALE_AR,
    LOCALE_HI,
];

/// Returns `true` when `locale` is shipped and selectable.
pub fn is_supported(locale: &str) -> bool {
    SUPPORTED_LOCALES.contains(&locale)
}

const FTL_EN: &str = include_str!("../../../locales/en.ftl");
const FTL_ID: &str = include_str!("../../../locales/id.ftl");
const FTL_ES: &str = include_str!("../../../locales/es.ftl");
const FTL_FR: &str = include_str!("../../../locales/fr.ftl");
const FTL_DE: &str = include_str!("../../../locales/de.ftl");
const FTL_PT_BR: &str = include_str!("../../../locales/pt-BR.ftl");
const FTL_ZH_CN: &str = include_str!("../../../locales/zh-CN.ftl");
const FTL_RU: &str = include_str!("../../../locales/ru.ftl");
const FTL_JA: &str = include_str!("../../../locales/ja.ftl");
const FTL_KO: &str = include_str!("../../../locales/ko.ftl");
const FTL_AR: &str = include_str!("../../../locales/ar.ftl");
const FTL_HI: &str = include_str!("../../../locales/hi.ftl");

fn ftl_source(locale: &str) -> &'static str {
    match locale {
        LOCALE_ID => FTL_ID,
        LOCALE_ES => FTL_ES,
        LOCALE_FR => FTL_FR,
        LOCALE_DE => FTL_DE,
        LOCALE_PT_BR => FTL_PT_BR,
        LOCALE_ZH_CN => FTL_ZH_CN,
        LOCALE_RU => FTL_RU,
        LOCALE_JA => FTL_JA,
        LOCALE_KO => FTL_KO,
        LOCALE_AR => FTL_AR,
        LOCALE_HI => FTL_HI,
        _ => FTL_EN,
    }
}

/// Every message key that exists in every locale file. CI and unit tests
/// enforce that the files and this list stay in sync.
pub const ALL_KEYS: &[&str] = &[
    "app-title",
    "win-title",
    "tab-dashboard",
    "tab-config",
    "tab-install",
    "tab-plugins",
    "tab-about",
    "tabs-disabled-tooltip",
    "tabs-disabled-label",
    "demo-banner",
    "dash-stack-line",
    "dash-no-stack-title",
    "dash-no-stack-hint",
    "dash-services-title",
    "card-state-label",
    "card-pid-label",
    "card-ports-label",
    "card-no-control-hint",
    "port-free",
    "port-in-use",
    "state-stopped",
    "state-starting",
    "state-running",
    "state-stopping",
    "state-crashed",
    "state-unknown",
    "state-disabled",
    "kind-web-server",
    "kind-database",
    "kind-php-runtime",
    "kind-cache",
    "kind-quick-app",
    "kind-tool",
    "kind-other",
    "proto-tcp",
    "proto-udp",
    "btn-start",
    "btn-stop",
    "btn-restart",
    "msg-action-failed",
    "msg-already-running",
    "msg-not-running",
    "msg-no-process",
    "msg-not-installed",
    "msg-runtime-deferred",
    "msg-started",
    "msg-stopped",
    "msg-restarted",
    "msg-no-service",
    "msg-stack-error",
    "msg-unsupported-action",
    "card-deferred-hint",
    "events-title",
    "events-empty",
    "locale-label",
    "locale-name-en",
    "locale-name-id",
    "locale-name-es",
    "locale-name-fr",
    "locale-name-de",
    "locale-name-pt-br",
    "locale-name-zh-cn",
    "locale-name-ru",
    "locale-name-ja",
    "locale-name-ko",
    "locale-name-ar",
    "locale-name-hi",
    "footer-version",
    "about-title",
    "about-about-heading",
    "about-license-heading",
    "about-donate-heading",
    "about-back",
    "tray-show",
    "tray-quit",
];

/// Keys with **no** placeholders — safe to ship to the frontend as a bundle.
/// The other keys (`dash.stack.line`, `msg.*`, `footer.version`) are formatted
/// on the Rust side.
pub const STATIC_KEYS: &[&str] = &[
    "app-title",
    "win-title",
    "tab-dashboard",
    "tab-config",
    "tab-install",
    "tab-plugins",
    "tab-about",
    "tabs-disabled-tooltip",
    "tabs-disabled-label",
    "demo-banner",
    "dash-no-stack-title",
    "dash-no-stack-hint",
    "dash-services-title",
    "card-state-label",
    "card-pid-label",
    "card-ports-label",
    "port-free",
    "port-in-use",
    "card-no-control-hint",
    "events-title",
    "events-empty",
    "state-stopped",
    "state-starting",
    "state-running",
    "state-stopping",
    "state-crashed",
    "state-unknown",
    "state-disabled",
    "kind-web-server",
    "kind-database",
    "kind-php-runtime",
    "kind-cache",
    "kind-quick-app",
    "kind-tool",
    "kind-other",
    "proto-tcp",
    "proto-udp",
    "btn-start",
    "btn-stop",
    "btn-restart",
    "locale-label",
    "locale-name-en",
    "locale-name-id",
    "locale-name-es",
    "locale-name-fr",
    "locale-name-de",
    "locale-name-pt-br",
    "locale-name-zh-cn",
    "locale-name-ru",
    "locale-name-ja",
    "locale-name-ko",
    "locale-name-ar",
    "locale-name-hi",
    "about-title",
    "about-about-heading",
    "about-license-heading",
    "about-donate-heading",
    "about-back",
    "tray-show",
    "tray-quit",
];

/// Translation-key helper: `ServiceState` -> `state-crashed` style keys.
pub fn state_key(state: ServiceState) -> String {
    format!("state-{state}")
}

/// Translation-key helper: `ServiceKind` -> `kind-web-server` style keys.
pub fn kind_key(kind: ServiceKind) -> String {
    format!("kind-{kind}")
}

/// Translation-key helper: `PortProtocol` -> `proto-tcp` style keys.
pub fn proto_key(protocol: PortProtocol) -> String {
    format!("proto-{protocol}")
}

/// Resolves UI strings for one locale. Cheap to build (two tiny files), so a
/// fresh instance is created per call instead of being shared across threads.
pub struct Translator {
    locale: String,
    primary: FluentBundle<FluentResource>,
    fallback: FluentBundle<FluentResource>,
}

impl Translator {
    /// Build a translator. Unknown locales are rejected with
    /// [`CoreError::InvalidLocale`] — callers decide the fallback (the app
    /// shell falls back to `en`).
    pub fn new(locale: &str) -> Result<Self> {
        if !is_supported(locale) {
            return Err(CoreError::InvalidLocale {
                locale: locale.to_string(),
            });
        }
        let primary = build_bundle(locale)?;
        let fallback = build_bundle(LOCALE_EN)?;
        Ok(Self {
            locale: locale.to_string(),
            primary,
            fallback,
        })
    }

    /// The locale this translator renders.
    pub fn locale(&self) -> &str {
        &self.locale
    }

    /// Plain message without arguments.
    pub fn message(&self, key: &str) -> String {
        self.format(&self.primary, key, None)
            .or_else(|| self.format(&self.fallback, key, None))
            .unwrap_or_else(|| key.to_string())
    }

    /// Message with string arguments, e.g. `message_with("msg-started",
    /// &[("id", "apache".into()), ("pid", "4242".into())])`.
    pub fn message_with(&self, key: &str, args: &[(&str, String)]) -> String {
        let mut fargs = FluentArgs::new();
        for (name, value) in args {
            fargs.set(*name, FluentValue::from((*value).clone()));
        }
        self.format(&self.primary, key, Some(&fargs))
            .or_else(|| self.format(&self.fallback, key, Some(&fargs)))
            .unwrap_or_else(|| key.to_string())
    }

    fn format(
        &self,
        bundle: &FluentBundle<FluentResource>,
        key: &str,
        args: Option<&FluentArgs>,
    ) -> Option<String> {
        let message = bundle.get_message(key)?;
        let pattern = message.value()?;
        let mut errors = Vec::new();
        let rendered = bundle
            .format_pattern(pattern, args, &mut errors)
            .to_string();
        if rendered.is_empty() && !errors.is_empty() {
            return None;
        }
        Some(rendered)
    }
}

/// Resolve every [`STATIC_KEYS`] entry for `locale` into a plain string map
/// (sent to the webview as JSON). Dynamic keys are intentionally excluded.
pub fn bundle(locale: &str) -> Result<HashMap<String, String>> {
    let translator = Translator::new(locale)?;
    Ok(STATIC_KEYS
        .iter()
        .map(|key| ((*key).to_string(), translator.message(key)))
        .collect())
}

fn build_bundle(locale: &str) -> Result<FluentBundle<FluentResource>> {
    let resource = FluentResource::try_new(ftl_source(locale).to_string()).map_err(|errs| {
        CoreError::I18n(format!("locale `{locale}`: failed to parse FTL: {errs:?}"))
    })?;
    let langid: LanguageIdentifier = locale
        .parse()
        .map_err(|_| CoreError::I18n(format!("locale `{locale}`: invalid language id")))?;
    let mut bundle = FluentBundle::new(vec![langid]);
    // Plain-text consumers (terminal tray labels, HTML textContent) must not
    // receive Unicode isolating marks around interpolated values.
    bundle.set_use_isolating(false);
    bundle.add_resource(resource).map_err(|errs| {
        CoreError::I18n(format!(
            "locale `{locale}`: failed to register messages: {errs:?}"
        ))
    })?;
    Ok(bundle)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parse `key = value` lines (the FTL convention used in this repository:
    /// one message per line, no continuations).
    fn ftl_keys(source: &str) -> Vec<String> {
        let mut keys = Vec::new();
        for line in source.lines() {
            assert!(
                !line.starts_with(' ') && !line.starts_with('\t'),
                "multiline continuation found — this repo's FTL files are single-line: {line:?}"
            );
            let trimmed = line.trim_start();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let (key, _value) = trimmed
                .split_once('=')
                .unwrap_or_else(|| panic!("FTL line without '=': {line:?}"));
            keys.push(key.trim().to_string());
        }
        keys
    }

    #[test]
    fn en_and_id_have_identical_key_sets() {
        let en = ftl_keys(FTL_EN);
        let id = ftl_keys(FTL_ID);
        let mut en_sorted = en.clone();
        en_sorted.sort();
        let mut id_sorted = id.clone();
        id_sorted.sort();
        assert_eq!(en_sorted, id_sorted, "locales diverged");
    }

    #[test]
    fn files_match_the_documented_key_list() {
        let mut file_keys = ftl_keys(FTL_EN);
        file_keys.sort();
        let mut listed = ALL_KEYS.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        listed.sort();
        assert_eq!(file_keys, listed, "ALL_KEYS and en.ftl are out of sync");
    }

    #[test]
    fn every_key_resolves_in_every_locale() {
        for locale in SUPPORTED_LOCALES {
            let t = Translator::new(locale).unwrap();
            for key in ALL_KEYS {
                assert_ne!(&t.message(key), key, "missing key {key} in {locale}");
            }
        }
    }

    #[test]
    fn static_keys_contain_no_placeholders() {
        for locale in SUPPORTED_LOCALES {
            let t = Translator::new(locale).unwrap();
            for key in STATIC_KEYS {
                let value = t.message(key);
                assert!(
                    !value.contains("{$"),
                    "static key {key} in {locale} contains a placeholder: {value:?}"
                );
            }
        }
    }

    #[test]
    fn formats_placeholders() {
        let t = Translator::new(LOCALE_EN).unwrap();
        let s = t.message_with(
            "msg-started",
            &[("id", "apache".to_string()), ("pid", "4242".to_string())],
        );
        assert!(s.contains("apache") && s.contains("4242"), "{s}");

        let id = Translator::new(LOCALE_ID).unwrap();
        let s = id.message_with("msg-already-running", &[("id", "mysql".to_string())]);
        assert!(s.contains("mysql"), "{s}");
    }

    #[test]
    fn domain_enum_key_helpers() {
        assert_eq!(state_key(ServiceState::Running), "state-running");
        assert_eq!(kind_key(ServiceKind::PhpRuntime), "kind-php-runtime");
        assert_eq!(proto_key(PortProtocol::Udp), "proto-udp");
    }

    #[test]
    fn unsupported_locale_is_rejected() {
        assert!(matches!(
            Translator::new("xx-YY"),
            Err(CoreError::InvalidLocale { .. })
        ));
        assert!(!is_supported("xx-YY"));
    }

    #[test]
    fn bundle_covers_static_keys_only() {
        let map = bundle(LOCALE_ID).unwrap();
        assert_eq!(map.len(), STATIC_KEYS.len());
        assert!(!map.contains_key("msg-started"));
        assert_eq!(map.get("tab-dashboard").unwrap(), "Dasbor");
    }
}

//! The web panel's ad blocker, in two layers:
//!
//! - In the page (adblock.js, every system): hides ad containers and stops
//!   scripts, frames and pictures of the listed networks that pages insert.
//! - Before the request (the system's own webview, as Safari's content
//!   blockers do): macOS and Linux get a WebKit content rule list, Windows
//!   answers requests to the listed networks itself (WebView2 lets brausa see
//!   each request). Nothing is loaded, so nothing has to be hidden later.
//!
//! The idea follows the Search browser (github.com/driceroland/Search, MIT),
//! which blocks with a WebKit content rule list; list and code are brausa's.
//!
//! Elements the user hid on a site ("Ausblenden") are kept per site and put
//! into every page of that site as CSS (see webhide.js).

use std::collections::BTreeMap;

/// Ad and tracking networks. A request to one of them (or a subdomain) is
/// blocked unless the page itself belongs to it.
pub const HOSTS: &[&str] = &[
    // Advertising
    "doubleclick.net", "googlesyndication.com", "googleadservices.com", "adservice.google.com",
    "googletagservices.com", "pagead2.googlesyndication.com", "adnxs.com", "adsrvr.org",
    "amazon-adsystem.com", "criteo.com", "criteo.net", "taboola.com", "outbrain.com", "pubmatic.com",
    "rubiconproject.com", "openx.net", "casalemedia.com", "moatads.com", "adform.net", "smartadserver.com",
    "yieldlab.net", "teads.tv", "media.net", "adition.com", "serving-sys.com", "zemanta.com",
    "sharethrough.com", "bidswitch.net", "33across.com", "indexww.com", "lijit.com", "sovrn.com",
    "contextweb.com", "spotxchange.com", "spotx.tv", "springserve.com", "yieldmo.com", "triplelift.com",
    "3lift.com", "gumgum.com", "adkernel.com", "advertising.com", "adtech.de", "adtechus.com",
    "mathtag.com", "turn.com", "rlcdn.com", "bluekai.com", "exelator.com", "eyeota.net", "crwdcntrl.net",
    "demdex.net", "everesttech.net", "adsymptotic.com", "adhigh.net", "adscale.de", "adspirit.de",
    "ligatus.com", "plista.com", "stroeerdigitalmedia.de", "stroeerdigitalgroup.de", "emetriq.de",
    "theadex.com", "yieldscale.com", "adalliance.io", "ad-alliance.de", "adup-tech.com", "ad.yieldlab.net",
    "orbidder.otto.de", "seedtag.com", "onetag-sys.com", "smilewanted.com", "richaudience.com",
    "improvedigital.com", "360yield.com", "adyoulike.com", "omnitagjs.com", "mgid.com", "revcontent.com",
    "propellerads.com", "popads.net", "popcash.net", "adcash.com", "exoclick.com", "juicyads.com",
    "trafficjunky.net", "zedo.com", "undertone.com", "admixer.net", "adriver.ru", "yandexadexchange.net",
    "ads.yahoo.com", "adtechjp.com", "gemini.yahoo.com", "ads.linkedin.com", "ads.twitter.com",
    "ads-twitter.com", "static.ads-twitter.com", "ads.pinterest.com", "an.facebook.com",
    "adsafeprotected.com", "doubleverify.com", "imrworldwide.com", "flashtalking.com", "innovid.com",
    "adgrx.com", "adsco.re", "adzerk.net", "carbonads.net", "buysellads.com", "infolinks.com",
    "vidoomy.com", "primis.tech", "connatix.com", "aniview.com", "ad.gt", "adlightning.com",
    "confiant-integrations.net", "id5-sync.com", "liadm.com", "prebid.org", "agkn.com", "tapad.com",
    // Tracking and analytics
    "google-analytics.com", "googletagmanager.com", "analytics.google.com", "scorecardresearch.com",
    "quantserve.com", "quantcount.com", "hotjar.com", "hotjar.io", "mouseflow.com", "crazyegg.com",
    "fullstory.com", "luckyorange.com", "clarity.ms", "ioam.de", "xplosion.de", "chartbeat.com",
    "chartbeat.net", "parsely.com", "newrelic.com", "nr-data.net", "segment.io", "segment.com",
    "mixpanel.com", "amplitude.com", "heapanalytics.com", "kissmetrics.com", "optimizely.com",
    "branch.io", "app-measurement.com", "connect.facebook.net", "facebook.net", "pixel.facebook.com",
    "bat.bing.com", "analytics.twitter.com", "analytics.tiktok.com", "ads.tiktok.com", "snap.licdn.com",
    "px.ads.linkedin.com", "sc-static.net", "tr.snapchat.com", "ct.pinterest.com", "matomo.cloud",
    "statcounter.com", "histats.com", "addthis.com", "addtoany.com", "sharethis.com", "omtrdc.net",
    "2o7.net", "krxd.net", "outbrainimg.com", "taboolasyndication.com", "trustarc.com",
    "webtrekk.net", "wt-safetag.com", "etracker.com", "etracker.de", "econda-monitor.de", "wcfbc.net",
    "kameleoon.eu", "piwik.pro", "intercomcdn.com", "mc.yandex.ru",
];

/// Common ad containers, hidden on every page.
pub const HIDE_CSS: &[&str] = &[
    "[id^=\"google_ads\"]", "[id^=\"div-gpt-ad\"]", "ins.adsbygoogle", ".adsbygoogle", "[data-ad-slot]",
    "[class*=\"ad-banner\"]", "[class*=\"advert\"]", "[id*=\"taboola\"]", "[class*=\"taboola\"]",
    "[class*=\"outbrain\"]", "iframe[src*=\"doubleclick\"]", "iframe[src*=\"googlesyndication\"]",
    ".ad-container", ".ad-slot", ".sponsored-content", "[data-google-query-id]", "amp-ad", "amp-embed",
    "[id^=\"taboola-\"]", ".OUTBRAIN", "[data-testid=\"ad\"]",
];

/// Only plain host names (entries with a path are for the page layer).
fn hosts() -> impl Iterator<Item = &'static str> {
    HOSTS.iter().copied().filter(|h| !h.contains('/'))
}

#[cfg_attr(not(windows), allow(dead_code))]
fn under(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|rest| rest.ends_with('.'))
}

/// The listed network `host` belongs to, if any.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn listed(host: &str) -> Option<&'static str> {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    hosts().find(|d| under(&host, d))
}

/// Should a request for `url`, made by the page at `top`, be stopped?
/// Requests of a network's own pages (top on the same network) go through.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn blocks(url: &str, top: &str) -> bool {
    let host = |u: &str| tauri::Url::parse(u).ok().and_then(|u| u.host_str().map(str::to_ascii_lowercase));
    let Some(h) = host(url) else { return false };
    let Some(net) = listed(&h) else { return false };
    !host(top).is_some_and(|t| under(&t, net))
}

/// The rules as a WebKit content rule list (JSON), for macOS and Linux.
#[cfg_attr(windows, allow(dead_code))]
pub fn webkit_rules() -> String {
    let mut rules: Vec<serde_json::Value> = hosts()
        .map(|d| {
            serde_json::json!({
                "trigger": {
                    // The usual translation of an "||domain^" filter for WebKit.
                    "url-filter": format!("^[^:]+://+([^:/]+\\.)?{}[/:]", d.replace('.', "\\.")),
                    "load-type": ["third-party"]
                },
                "action": { "type": "block" }
            })
        })
        .collect();
    rules.push(serde_json::json!({
        "trigger": { "url-filter": ".*" },
        "action": { "type": "css-display-none", "selector": HIDE_CSS.join(", ") }
    }));
    serde_json::Value::Array(rules).to_string()
}

/// A short fingerprint of the rules: a changed list is compiled again.
#[cfg_attr(windows, allow(dead_code))]
pub fn rules_id() -> String {
    format!("brausa-shield-{:016x}", fnv(webkit_rules().as_bytes()))
}

/// FNV-1a, 64 bit (stable across runs, unlike the std hasher).
pub fn fnv(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3))
}

/// The page layer (adblock.js) with the lists filled in.
pub fn page_script() -> String {
    let hosts = serde_json::to_string(HOSTS).unwrap_or_else(|_| "[]".into());
    let css = serde_json::to_string(&HIDE_CSS.join(",")).unwrap_or_else(|_| "\"\"".into());
    include_str!("adblock.js").replace("__HOSTS__", &hosts).replace("__CSS__", &css)
}

/// Elements hidden by the user: per site (host name) a list of CSS selectors.
pub type Hidden = BTreeMap<String, Vec<String>>;

/// The hiding layer (webhide.js) with the user's rules filled in.
pub fn hide_script(hidden: &Hidden) -> String {
    let rules = serde_json::to_string(hidden).unwrap_or_else(|_| "{}".into());
    include_str!("webhide.js").replace("__RULES__", &rules)
}

// ---------------------------------------------------------------- before the request, per system

/// Installs the request layer into a freshly made panel webview.
pub fn install(webview: &tauri::Webview, store_dir: std::path::PathBuf) {
    #[cfg(target_os = "macos")]
    mac::install(webview);
    #[cfg(target_os = "linux")]
    linux::install(webview, store_dir);
    #[cfg(windows)]
    windows::install(webview);
    #[cfg(not(target_os = "linux"))]
    let _ = store_dir;
}

#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use objc2_foundation::NSString;

    /// Compiles the rule list (WebKit keeps it compiled on disk by its name) and adds it to
    /// the webview's content controller.
    pub fn install(webview: &tauri::Webview) {
        let json = super::webkit_rules();
        let id = super::rules_id();
        let _ = webview.with_webview(move |pv| unsafe {
            let ucc = pv.controller() as *mut AnyObject;
            let Some(ucc) = Retained::retain(ucc) else { return };
            let store: *mut AnyObject = msg_send![class!(WKContentRuleListStore), defaultStore];
            if store.is_null() {
                return;
            }
            let id = NSString::from_str(&id);
            let json = NSString::from_str(&json);
            let done = RcBlock::new(move |list: *mut AnyObject, _err: *mut AnyObject| {
                if !list.is_null() {
                    let _: () = msg_send![&*ucc, addContentRuleList: list];
                }
            });
            let _: () = msg_send![store, compileContentRuleListForIdentifier: &*id, encodedContentRuleList: &*json, completionHandler: &*done];
        });
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::ffi::CString;
    use std::ptr::null_mut;
    use webkit2gtk::glib::translate::ToGlibPtr;
    use webkit2gtk::{ffi, gio, glib, WebViewExt};

    /// Same rule format as macOS: WebKitGTK compiles it into `dir` and filters with it.
    /// (The Rust bindings leave the filter store out, so this goes through the C API.)
    pub fn install(webview: &tauri::Webview, dir: std::path::PathBuf) {
        let json = super::webkit_rules();
        let id = super::rules_id();
        let _ = webview.with_webview(move |pv| unsafe {
            let view = pv.inner();
            let Some(ucm) = view.user_content_manager() else { return };
            let _ = std::fs::create_dir_all(&dir);
            let (Ok(path), Ok(id)) = (CString::new(dir.to_string_lossy().as_bytes()), CString::new(id)) else { return };
            let store = ffi::webkit_user_content_filter_store_new(path.as_ptr());
            if store.is_null() {
                return;
            }
            let bytes = glib::Bytes::from_owned(json.into_bytes());
            // The manager stays alive until the filter is in (released in `saved`).
            let ucm: *mut ffi::WebKitUserContentManager = ucm.to_glib_full();
            ffi::webkit_user_content_filter_store_save(store, id.as_ptr(), ToGlibPtr::<*const glib::ffi::GBytes>::to_glib_none(&bytes).0 as *mut glib::ffi::GBytes, null_mut(), Some(saved), ucm as glib::ffi::gpointer);
        });
    }

    unsafe extern "C" fn saved(store: *mut glib::gobject_ffi::GObject, res: *mut gio::ffi::GAsyncResult, data: glib::ffi::gpointer) {
        let ucm = data as *mut ffi::WebKitUserContentManager;
        let mut err = null_mut();
        let filter = ffi::webkit_user_content_filter_store_save_finish(store as *mut ffi::WebKitUserContentFilterStore, res, &mut err);
        if !filter.is_null() {
            ffi::webkit_user_content_manager_add_filter(ucm, filter);
            ffi::webkit_user_content_filter_unref(filter);
        }
        if !err.is_null() {
            glib::ffi::g_error_free(err);
        }
        glib::gobject_ffi::g_object_unref(ucm as *mut glib::gobject_ffi::GObject);
        glib::gobject_ffi::g_object_unref(store);
    }
}

#[cfg(windows)]
mod windows {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2, ICoreWebView2_2, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL,
    };
    use webview2_com::{take_pwstr, WebResourceRequestedEventHandler};
    use windows_core::{Interface, HSTRING, PWSTR};

    fn source(core: &ICoreWebView2) -> String {
        let mut p = PWSTR::null();
        unsafe { core.Source(&mut p) }.map(|_| take_pwstr(p)).unwrap_or_default()
    }

    /// WebView2 shows brausa every request; those to a listed network get an empty 403.
    pub fn install(webview: &tauri::Webview) {
        let _ = webview.with_webview(|pv| unsafe {
            let Ok(core) = pv.controller().CoreWebView2() else { return };
            let Ok(env) = core.cast::<ICoreWebView2_2>().and_then(|c| c.Environment()) else { return };
            if core.AddWebResourceRequestedFilter(&HSTRING::from("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL).is_err() {
                return;
            }
            let page = core.clone();
            let mut token = 0i64;
            let _ = core.add_WebResourceRequested(
                &WebResourceRequestedEventHandler::create(Box::new(move |_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let req = args.Request()?;
                    let mut uri = PWSTR::null();
                    req.Uri(&mut uri)?;
                    let uri = take_pwstr(uri);
                    if super::blocks(&uri, &source(&page)) {
                        let resp = env.CreateWebResourceResponse(None, 403, &HSTRING::from("Blocked"), &HSTRING::new())?;
                        args.SetResponse(&resp)?;
                    }
                    Ok(())
                })),
                &mut token,
            );
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_networks_and_subdomains() {
        assert_eq!(listed("doubleclick.net"), Some("doubleclick.net"));
        assert_eq!(listed("stats.g.doubleclick.net"), Some("doubleclick.net"));
        assert_eq!(listed("notdoubleclick.net"), None);
        assert_eq!(listed("example.org"), None);
    }

    #[test]
    fn blocks_third_party_only() {
        assert!(blocks("https://securepubads.g.doubleclick.net/tag/js/gpt.js", "https://www.spiegel.de/"));
        assert!(!blocks("https://www.spiegel.de/app.js", "https://www.spiegel.de/"));
        // A network's own pages still work.
        assert!(!blocks("https://www.taboola.com/logo.png", "https://www.taboola.com/about"));
        assert!(!blocks("not a url", "https://a.de/"));
    }

    #[test]
    fn rule_list_is_valid_webkit_json() {
        let v: serde_json::Value = serde_json::from_str(&webkit_rules()).unwrap();
        let rules = v.as_array().unwrap();
        assert_eq!(rules.len(), hosts().count() + 1);
        let f = rules[0]["trigger"]["url-filter"].as_str().unwrap();
        assert_eq!(f, "^[^:]+://+([^:/]+\\.)?doubleclick\\.net[/:]");
        // WebKit's filters know no alternation.
        assert!(rules.iter().all(|r| !r["trigger"]["url-filter"].as_str().unwrap().contains('|')));
        assert_eq!(rules.last().unwrap()["action"]["type"], "css-display-none");
    }

    #[test]
    fn scripts_get_their_data() {
        let s = page_script();
        assert!(!s.contains("__HOSTS__") && !s.contains("__CSS__") && s.contains("doubleclick.net"));
        let mut h = Hidden::new();
        h.insert("example.org".into(), vec!["#cookie-banner".into()]);
        let s = hide_script(&h);
        assert!(!s.contains("__RULES__") && s.contains("#cookie-banner"));
        assert_ne!(rules_id(), "");
    }
}

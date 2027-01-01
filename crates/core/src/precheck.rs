//! Pre-submission checks. Rules live in data files under `rules/`, so the
//! community can update them without touching code.

use serde::{Deserialize, Serialize};

use crate::store;

pub const RULES_VERSION: &str = "2027.01.01";

const SHORT_DESCRIPTION_RULES: &str = include_str!("../../../rules/short_description.json");

#[derive(Debug, Clone, Deserialize)]
struct RuleFile {
    rules: Vec<LengthRule>,
}

#[derive(Debug, Clone, Deserialize)]
struct LengthRule {
    store: String,
    #[serde(default)]
    min: Option<usize>,
    max: usize,
    #[serde(default)]
    no_punctuation: bool,
    rule_zh: String,
    rule_en: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Pass,
    Warn,
    Fail,
    Skip,
}

#[derive(Debug, Clone, Serialize)]
pub struct CheckResult {
    pub store: String,
    pub store_zh: String,
    pub store_en: String,
    pub rule_zh: String,
    pub rule_en: String,
    pub count: usize,
    pub level: Level,
    pub message_zh: String,
    pub message_en: String,
}

fn rules() -> Vec<LengthRule> {
    serde_json::from_str::<RuleFile>(SHORT_DESCRIPTION_RULES)
        .expect("rules/short_description.json is valid")
        .rules
}

/// Counts characters the way the stores do: one per Unicode scalar,
/// so a Chinese character and a Latin letter both count as one.
pub fn char_count(text: &str) -> usize {
    text.trim().chars().count()
}

pub fn has_punctuation(text: &str) -> bool {
    const CJK: &str = "，。！？、；：“”‘’（）《》【】…—·～「」『』";
    text.chars()
        .any(|c| c.is_ascii_punctuation() || CJK.contains(c))
}

/// Checks a short description against every store's rule.
/// Pass `only` to check a subset of stores.
pub fn check_short_description(text: &str, only: Option<&[String]>) -> Vec<CheckResult> {
    let count = char_count(text);
    let punct = has_punctuation(text);
    let mut out = Vec::new();

    for rule in rules() {
        if let Some(only) = only {
            if !only.iter().any(|s| s == &rule.store) {
                continue;
            }
        }
        let Some(s) = store::find(&rule.store) else {
            continue;
        };
        let (level, zh, en) = if count > rule.max {
            (
                Level::Fail,
                format!("{count} 字，超过 {} 字", rule.max),
                format!("{count} chars, over the {} limit", rule.max),
            )
        } else if rule.min.is_some_and(|m| count < m) {
            let m = rule.min.unwrap_or_default();
            (
                Level::Fail,
                format!("{count} 字，少于 {m} 字"),
                format!("{count} chars, under the {m} minimum"),
            )
        } else if rule.no_punctuation && punct {
            (
                Level::Fail,
                "不能有标点".to_string(),
                "Punctuation is not allowed".to_string(),
            )
        } else {
            (
                Level::Pass,
                format!("{count} 字 · 通过"),
                format!("{count} chars · pass"),
            )
        };
        out.push(CheckResult {
            store: rule.store.clone(),
            store_zh: s.name_zh.to_string(),
            store_en: s.name_en.to_string(),
            rule_zh: rule.rule_zh,
            rule_en: rule.rule_en,
            count,
            level,
            message_zh: zh,
            message_en: en,
        });
    }

    // Stores with no known rule are reported as skipped, never as passed.
    if only.is_none() {
        if let Some(s) = store::find("tencent") {
            out.push(CheckResult {
                store: s.id.to_string(),
                store_zh: s.name_zh.to_string(),
                store_en: s.name_en.to_string(),
                rule_zh: "待核实".to_string(),
                rule_en: "Unverified".to_string(),
                count,
                level: Level::Skip,
                message_zh: "规则未知，不检查".to_string(),
                message_en: "Rule unknown, not checked".to_string(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level_for(text: &str, store: &str) -> Level {
        check_short_description(text, None)
            .into_iter()
            .find(|r| r.store == store)
            .unwrap()
            .level
    }

    #[test]
    fn oppo_rejects_punctuation_and_length() {
        assert_eq!(level_for("随手记账三秒记一笔", "oppo"), Level::Pass);
        assert_eq!(level_for("随手记账，三秒记一笔", "oppo"), Level::Fail);
        assert_eq!(
            level_for("随手记账三秒记一笔还能看月度报表", "oppo"),
            Level::Fail
        );
    }

    #[test]
    fn vivo_has_a_minimum() {
        assert_eq!(level_for("记账", "vivo"), Level::Fail);
        assert_eq!(level_for("随手记账三秒", "vivo"), Level::Pass);
    }

    #[test]
    fn unknown_rule_is_skipped() {
        assert_eq!(level_for("随手记账", "tencent"), Level::Skip);
    }

    #[test]
    fn counts_cjk_as_one() {
        assert_eq!(char_count("轻记账 app"), 7);
    }
}

// ---------- install packages ----------

use crate::apps::App;
use crate::package::{same_fingerprint, Kind, PackageInfo};

/// Which package kinds a store takes, best first.
pub fn accepted_kinds(store_id: &str) -> &'static [Kind] {
    match store_id {
        "huawei_harmony" => &[Kind::App],
        "app_store" => &[Kind::Ipa],
        "google_play" => &[Kind::Aab, Kind::Apk],
        "huawei_android" | "appgallery_global" => &[Kind::Apk, Kind::Aab],
        "mac_app_store" => &[Kind::Pkg],
        "microsoft" => &[Kind::Msixbundle, Kind::Msix, Kind::Appx],
        "honor" | "xiaomi" | "oppo" | "vivo" | "meizu" | "samsung" | "amazon" | "rustore" => &[Kind::Apk],
        _ => &[],
    }
}

fn result(
    s: &store::Store,
    rule: (&str, &str),
    level: Level,
    msg: (String, String),
) -> CheckResult {
    CheckResult {
        store: s.id.to_string(),
        store_zh: s.name_zh.to_string(),
        store_en: s.name_en.to_string(),
        rule_zh: rule.0.to_string(),
        rule_en: rule.1.to_string(),
        count: 0,
        level,
        message_zh: msg.0,
        message_en: msg.1,
    }
}

/// Checks the install packages of a release against each store:
/// right file type, package name, version higher than the store's, and the
/// same signing certificate the app was confirmed with.
/// `store_versions` is each store's current version code, when known.
pub fn check_packages(
    app: &App,
    packages: &[PackageInfo],
    stores: &[String],
    store_versions: &std::collections::BTreeMap<String, i64>,
) -> Vec<CheckResult> {
    let mut out = vec![];
    for id in stores {
        let Some(s) = store::find(id) else { continue };
        let kinds = accepted_kinds(id);
        const FILE: (&str, &str) = ("安装包", "Package");
        if kinds.is_empty() {
            out.push(result(
                &s,
                FILE,
                Level::Skip,
                (
                    "这家商店的安装包格式暂不检查".into(),
                    "This store's package format isn't checked yet".into(),
                ),
            ));
            continue;
        }
        // Match the selected app before applying the channel's format preference.
        // If every file is foreign, keep the mismatch diagnostic for manual checks.
        // Microsoft Store IDs are not package identities, so only a live query can verify them.
        let expected = app.package_for(id).filter(|_| id != "microsoft");
        let pick = |identity: Option<&str>| {
            kinds.iter().find_map(|kind| {
                packages.iter().find(|p| p.kind == *kind && identity.is_none_or(|name| p.package == name))
            })
        };
        let Some(p) = pick(expected).or_else(|| pick(None)) else {
            let want = kinds
                .iter()
                .map(|k| format!("{k:?}").to_uppercase().replace("APP", ".app"))
                .collect::<Vec<_>>()
                .join(" / ");
            out.push(result(
                &s,
                FILE,
                Level::Fail,
                (
                    format!("缺少这家商店要的安装包（{want}）"),
                    format!("No package this store takes ({want})"),
                ),
            ));
            continue;
        };
        let note = if id == "google_play" && p.kind == Kind::Apk {
            ("；新应用必须用 AAB", "; new apps must use an AAB")
        } else {
            ("", "")
        };
        out.push(result(
            &s,
            FILE,
            Level::Pass,
            (
                format!("{}{}", p.file_name, note.0),
                format!("{}{}", p.file_name, note.1),
            ),
        ));

        const PKG: (&str, &str) = ("包名", "Package name");
        match app.package_for(id) {
            None => out.push(result(
                &s,
                PKG,
                Level::Skip,
                (
                    format!("应用还没填这家商店的包名；安装包里是 {}", p.package),
                    format!(
                        "The app has no package name for this store; the package has {}",
                        p.package
                    ),
                ),
            )),
            Some(_) if id == "microsoft" => out.push(result(&s, PKG, Level::Skip, (p.package.clone(), p.package.clone()))),
            Some(want) if want == p.package => {
                out.push(result(&s, PKG, Level::Pass, (p.package.clone(), p.package.clone())))
            }
            Some(want) => out.push(result(
                &s,
                PKG,
                Level::Fail,
                (
                    format!("安装包是 {}，这个应用在这家商店是 {want}", p.package),
                    format!(
                        "The package is {}, but this app is {want} in this store",
                        p.package
                    ),
                ),
            )),
        }

        const VER: (&str, &str) = ("版本号", "Version code");
        match (p.version_code, store_versions.get(id)) {
            (None, _) if p.build_version.is_some() || p.kind.platform() == "windows" => out.push(result(
                &s,
                VER,
                Level::Skip,
                (
                    p.build_version.clone().unwrap_or_default(),
                    p.build_version.clone().unwrap_or_default(),
                ),
            )),
            (None, _) => out.push(result(
                &s,
                VER,
                Level::Fail,
                (
                    "读不到版本号".into(),
                    "No version code in the package".into(),
                ),
            )),
            (Some(_), None) => out.push(result(
                &s,
                VER,
                Level::Skip,
                (
                    "还不知道商店里的版本，刷新状态后再比较".into(),
                    "The store's version is unknown; refresh status to compare".into(),
                ),
            )),
            (Some(v), Some(&live)) if v > live => out.push(result(
                &s,
                VER,
                Level::Pass,
                (
                    format!("{v}，高于商店里的 {live}"),
                    format!("{v}, higher than the store's {live}"),
                ),
            )),
            (Some(v), Some(&live)) => out.push(result(
                &s,
                VER,
                Level::Fail,
                (
                    format!("{v} 不高于商店里的 {live}，商店会拒收"),
                    format!("{v} is not higher than the store's {live}; the store will refuse it"),
                ),
            )),
        }

        const SIG: (&str, &str) = ("签名", "Signing");
        match p.kind {
            Kind::Apk | Kind::Aab | Kind::Ipa => {
                let platform = p.kind.platform();
                match (&p.cert_sha256, app.signing.get(platform)) {
                    (Some(fp), _) if crate::signing::public_test_certificate(fp) => out.push(result(
                        &s,
                        SIG,
                        Level::Fail,
                        ("不可使用公开测试证书发布".into(), "Public test signing certificate".into()),
                    )),
                    (None, _) => out.push(result(
                        &s,
                        SIG,
                        Level::Fail,
                        ("安装包没有签名".into(), "The package is not signed".into()),
                    )),
                    (Some(_), None) => out.push(result(
                        &s,
                        SIG,
                        Level::Skip,
                        (
                            "还没记录这个应用的签名，确认无误后可以设为这个应用的签名".into(),
                            "No signature recorded for this app yet; confirm it and save it as the app's signature".into(),
                        ),
                    )),
                    (Some(have), Some(want)) if same_fingerprint(have, want) => out.push(result(
                        &s,
                        SIG,
                        Level::Pass,
                        (
                            "和这个应用记录的签名一致".into(),
                            "Matches the app's recorded signature".into(),
                        ),
                    )),
                    (Some(_), Some(_)) => out.push(result(
                        &s,
                        SIG,
                        Level::Fail,
                        (
                            "签名和这个应用记录的不一样，商店会拒收更新".into(),
                            "Signed with a different certificate than the app's; the store will refuse the update".into(),
                        ),
                    )),
                }
            }
            _ => {}
        }
        if let Some(pr) = &p.profile {
            const PROF: (&str, &str) = ("描述文件", "Provisioning profile");
            if pr.expired {
                out.push(result(
                    &s,
                    PROF,
                    Level::Fail,
                    (
                        format!("已于 {} 过期", pr.expires),
                        format!("Expired {}", pr.expires),
                    ),
                ));
            } else if pr.kind != "app_store" {
                out.push(result(&s, PROF, Level::Fail, (
                    format!("是 {} 描述文件，App Store 需要 App Store 发布描述文件", pr.kind),
                    format!("This is a {} profile; the App Store needs an App Store distribution profile", pr.kind),
                )));
            } else {
                out.push(result(
                    &s,
                    PROF,
                    Level::Pass,
                    (
                        format!("{} · 到期 {}", pr.name, pr.expires),
                        format!("{} · expires {}", pr.name, pr.expires),
                    ),
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod package_tests {
    use super::*;
    use crate::package::Profile;

    fn pkg(kind: Kind, package: &str, code: i64, cert: Option<&str>) -> PackageInfo {
        PackageInfo {
            path: String::new(),
            file_name: format!("x.{kind:?}").to_lowercase(),
            kind,
            platform: kind.platform().into(),
            size: 1,
            sha256: String::new(),
            package: package.into(),
            app_name: None,
            version_name: None,
            build_version: None,
            version_code: Some(code),
            min_sdk: None,
            target_sdk: None,
            cert_sha256: cert.map(String::from),
            signing: vec![],
            profile: None,
            warnings: vec![],
        }
    }

    fn app() -> App {
        App {
            id: "a".into(),
            name: "Ledger".into(),
            icon: None,
            android_package: "com.example.ledger".into(),
            harmony_bundle: "com.example.ledger.hm".into(),
            ios_bundle_id: "com.example.ledger".into(),
            stores: vec![],
            store_ids: Default::default(),
            signing: [("android".to_string(), "AB:CD".to_string())].into(),
            ..Default::default()
        }
    }

    fn level(r: &[CheckResult], store: &str, rule: &str) -> Level {
        r.iter()
            .find(|c| c.store == store && c.rule_en == rule)
            .map(|c| c.level)
            .unwrap()
    }

    #[test]
    fn prefer_the_current_app_even_when_another_has_a_preferred_format() {
        let files = [
            pkg(Kind::Aab, "org.example.foreign", 30, None),
            pkg(Kind::Apk, "org.example.foreign", 30, None),
            pkg(Kind::Apk, "com.example.ledger", 12, None),
        ];
        let stores = ["google_play".into(), "oppo".into(), "tencent".into()];
        let rows = check_packages(&app(), &files, &stores, &Default::default());
        for id in ["google_play", "oppo"] {
            assert_eq!(level(&rows, id, "Package name"), Level::Pass);
        }
        assert_eq!(level(&rows, "tencent", "Package"), Level::Skip);
        assert!(accepted_kinds("unknown").is_empty());
    }

    #[test]
    fn package_checks() {
        let apk = pkg(Kind::Apk, "com.example.ledger", 182, Some("abcd"));
        let versions = [("oppo".to_string(), 181), ("vivo".to_string(), 182)].into();
        let stores: Vec<String> = ["oppo", "vivo", "xiaomi", "huawei_harmony", "google_play"]
            .map(String::from)
            .into();
        let r = check_packages(&app(), &[apk], &stores, &versions);
        assert_eq!(level(&r, "oppo", "Version code"), Level::Pass);
        assert_eq!(level(&r, "vivo", "Version code"), Level::Fail);
        assert_eq!(level(&r, "xiaomi", "Version code"), Level::Skip);
        assert_eq!(level(&r, "oppo", "Signing"), Level::Pass);
        assert_eq!(level(&r, "oppo", "Package name"), Level::Pass);
        assert_eq!(level(&r, "huawei_harmony", "Package"), Level::Fail);
        assert_eq!(level(&r, "google_play", "Package"), Level::Pass);

        let other = pkg(Kind::Apk, "com.other", 200, Some("ffff"));
        let r = check_packages(&app(), &[other], &["oppo".into()], &versions);
        assert_eq!(level(&r, "oppo", "Package name"), Level::Fail);
        assert_eq!(level(&r, "oppo", "Signing"), Level::Fail);
    }

    #[test]
    fn ios_profile() {
        let mut ipa = pkg(Kind::Ipa, "com.example.ledger", 5, Some("11"));
        ipa.profile = Some(Profile {
            name: "P".into(),
            team_id: "T".into(),
            kind: "ad_hoc".into(),
            expires: "2030".into(),
            expired: false,
        });
        let r = check_packages(&app(), &[ipa], &["app_store".into()], &Default::default());
        assert_eq!(level(&r, "app_store", "Provisioning profile"), Level::Fail);
        assert_eq!(level(&r, "app_store", "Signing"), Level::Skip);
    }
}

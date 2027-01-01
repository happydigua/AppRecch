//! Store registry: which stores exist and what their official APIs can do.
//!
//! Capabilities are stated honestly. `Unverified` means we have not found an
//! official source yet; the UI must show it as such, never guess.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Region {
    Mainland,
    Global,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Support {
    Yes,
    No,
    Unverified,
    NotApplicable,
}

#[derive(Debug, Clone, Serialize)]
pub struct Capabilities {
    pub upload_submit: Support,
    pub withdraw: Support,
    pub exact_status: Support,
    pub rejection_reason: Support,
    pub scheduled_release: Support,
    pub staged_rollout: Support,
}

#[derive(Debug, Clone, Serialize)]
pub struct Store {
    pub id: &'static str,
    pub name_zh: &'static str,
    pub name_en: &'static str,
    pub region: Region,
    /// What kind of credential the store's publishing API needs.
    pub credential_kind: &'static str,
    /// Store API information. Use `publishing` for actions implemented here.
    pub capabilities: Capabilities,
    pub publishing: Publishing,
    /// Notes shown next to the store, in both languages.
    pub note_zh: &'static str,
    pub note_en: &'static str,
    /// Supported in this release, or only planned.
    pub available: bool,
}

/// The desktop, CLI and MCP all expose the release engine's actual constraints.
/// Empty package kinds means that AppRecch cannot submit to this store.
#[derive(Debug, Clone, Serialize)]
pub struct Publishing {
    pub package_kinds: &'static [crate::package::Kind],
    pub scheduled: bool,
    pub listing_read: bool,
    pub listing_write: bool,
    pub media_write: bool,
    /// Can change a live listing and submit it without a new version.
    pub listing_update: bool,
    /// ...including its icon and screenshots.
    pub listing_update_media: bool,
}

fn publishing(id: &str) -> Publishing {
    Publishing {
        package_kinds: if crate::release::RELEASABLE.contains(&id) {
            crate::precheck::accepted_kinds(id)
        } else {
            &[]
        },
        scheduled: crate::release::supports_schedule(id),
        listing_read: crate::metadata::READABLE.contains(&id),
        listing_write: crate::metadata::SUPPORTED.contains(&id),
        media_write: crate::metadata::MEDIA_SUPPORTED.contains(&id),
        listing_update: crate::listing_update::supports(id),
        listing_update_media: crate::listing_update::supports_media(id),
    }
}

use Support::*;

const fn caps(
    upload_submit: Support,
    withdraw: Support,
    exact_status: Support,
    rejection_reason: Support,
    scheduled_release: Support,
    staged_rollout: Support,
) -> Capabilities {
    Capabilities {
        upload_submit,
        withdraw,
        exact_status,
        rejection_reason,
        scheduled_release,
        staged_rollout,
    }
}

/// All stores AppRecch knows about, supported first.
pub fn all() -> Vec<Store> {
    vec![
        Store {
            id: "huawei_harmony",
            publishing: publishing("huawei_harmony"),
            name_zh: "华为 鸿蒙",
            name_en: "Huawei HarmonyOS",
            region: Region::Mainland,
            credential_kind: "AGC API client",
            capabilities: caps(Yes, Yes, Yes, Yes, Yes, Yes),
            note_zh: "14 种状态码",
            note_en: "14 status codes",
            available: true,
        },
        Store {
            id: "huawei_android",
            publishing: publishing("huawei_android"),
            name_zh: "华为 安卓",
            name_en: "Huawei Android",
            region: Region::Mainland,
            credential_kind: "AGC API client",
            capabilities: caps(Yes, Unverified, Yes, Yes, Yes, Yes),
            note_zh: "",
            note_en: "",
            available: true,
        },
        Store {
            id: "honor",
            publishing: publishing("honor"),
            name_zh: "荣耀",
            name_en: "Honor",
            region: Region::Mainland,
            credential_kind: "client_id + secret",
            capabilities: caps(Yes, No, Yes, Yes, Yes, Yes),
            note_zh: "放量可暂停和取消",
            note_en: "Rollout can be paused and cancelled",
            available: true,
        },
        Store {
            id: "xiaomi",
            publishing: publishing("xiaomi"),
            name_zh: "小米",
            name_en: "Xiaomi",
            region: Region::Mainland,
            credential_kind: "email + private key + platform public key",
            capabilities: caps(Yes, No, No, No, Yes, No),
            note_zh: "接口只能查在架版本，查不到审核结果",
            note_en: "API only shows the live version, not review results",
            available: true,
        },
        Store {
            id: "oppo",
            publishing: publishing("oppo"),
            name_zh: "OPPO",
            name_en: "OPPO",
            region: Region::Mainland,
            credential_kind: "client_id + secret",
            capabilities: caps(Yes, No, Yes, Yes, Yes, No),
            note_zh: "每次发版要重传整套资料",
            note_en: "Every release re-uploads the full listing",
            available: true,
        },
        Store {
            id: "vivo",
            publishing: publishing("vivo"),
            name_zh: "vivo",
            name_en: "vivo",
            region: Region::Mainland,
            credential_kind: "access_key + secret",
            capabilities: caps(Yes, No, Yes, Unverified, Yes, Yes),
            note_zh: "传包即提审；后台每天最多撤回 3 次",
            note_en: "Upload submits for review; console allows 3 withdrawals a day",
            available: true,
        },
        Store {
            id: "tencent",
            publishing: publishing("tencent"),
            name_zh: "应用宝",
            name_en: "Tencent MyApp",
            region: Region::Mainland,
            credential_kind: "user_id + access_secret",
            capabilities: caps(Unverified, Unverified, Unverified, Unverified, Unverified, Unverified),
            note_zh: "仅查询，需应用宝 app ID。查询结果待核实，暂不支持提审",
            note_en: "Query only. Requires the MyApp app ID. Results unverified. Submission unavailable.",
            available: true,
        },
        Store {
            id: "meizu",
            publishing: publishing("meizu"),
            name_zh: "魅族应用商店",
            name_en: "Meizu App Store",
            region: Region::Mainland,
            credential_kind: "client_id + secret",
            capabilities: caps(Yes, No, Yes, No, No, No),
            note_zh: "仅支持 64 位包；首发需在后台创建；接口拿不到拒审原因",
            note_en: "64-bit APK only; create first release in console; API has no rejection reasons",
            available: true,
        },
        Store {
            id: "app_store",
            publishing: publishing("app_store"),
            name_zh: "App Store",
            name_en: "App Store",
            region: Region::Global,
            credential_kind: "API key (.p8)",
            capabilities: caps(Yes, Yes, Yes, No, Yes, Yes),
            note_zh: "苹果固定 7 天分阶段放量；接口拿不到拒审原因",
            note_en: "Apple's fixed 7-day phased release; the API has no rejection reasons",
            available: true,
        },
        Store {
            id: "google_play",
            publishing: publishing("google_play"),
            name_zh: "Google Play",
            name_en: "Google Play",
            region: Region::Global,
            credential_kind: "service account JSON",
            capabilities: caps(Yes, NotApplicable, Yes, No, Unverified, Yes),
            note_zh: "可用新发布覆盖；放量可暂停；接口拿不到拒审原因",
            note_en:
                "Replace with a new release; rollout can be halted; no rejection reasons via API",
            available: true,
        },
        global(
            "appgallery_global",
            "华为 AppGallery 海外",
            "Huawei AppGallery (global)",
            "AGC API client + site",
            caps(Yes, Unverified, Yes, Yes, Yes, Yes),
            "海外账号，按数据站点连接",
            "Overseas account, per data site",
        ),
        global(
            "mac_app_store",
            "Mac App Store",
            "Mac App Store",
            "API key (.p8)",
            caps(Yes, Yes, Yes, No, Yes, Yes),
            "和 App Store 共用凭据和 Bundle ID",
            "Shares App Store credentials and bundle ID",
        ),
        global(
            "samsung",
            "Samsung Galaxy Store",
            "Samsung Galaxy Store",
            "service account + private key",
            caps(Yes, Unverified, Yes, Unverified, Unverified, Unverified),
            "全球（含中国区）同一个 Seller Portal",
            "One Seller Portal for all regions",
        ),
        global(
            "microsoft",
            "Microsoft Store",
            "Microsoft Store",
            "Azure AD app",
            caps(Yes, Unverified, Yes, Yes, Unverified, Yes),
            "需填写 Store ID 并核对 MSIX、MSIXBundle 或 AppX 的包身份",
            "Match the Store ID to the MSIX, MSIXBundle or AppX package identity",
        ),
        global(
            "amazon",
            "Amazon Appstore",
            "Amazon Appstore",
            "security profile client ID + secret",
            caps(
                Yes, Unverified, Unverified, Unverified, Unverified, Unverified,
            ),
            "要填 Amazon App ID；状态按 Amazon 原文显示",
            "Needs the Amazon App ID; status shown as Amazon reports it",
        ),
        global(
            "rustore",
            "RuStore",
            "RuStore",
            "key ID + private key",
            caps(Yes, Unverified, Yes, Unverified, Yes, Yes),
            "",
            "",
        ),
        unsupported(
            "getapps",
            "小米 GetApps 海外",
            "Xiaomi GetApps (global)",
            "没有公开的发布接口，只能在后台手动发布",
            "No public publishing API; publish in the console",
        ),
        unsupported(
            "onestore",
            "ONE store",
            "ONE store",
            "没有公开的发布接口，只能在后台手动发布",
            "No public publishing API; publish in the console",
        ),
    ]
}

fn global(
    id: &'static str,
    name_zh: &'static str,
    name_en: &'static str,
    credential_kind: &'static str,
    capabilities: Capabilities,
    note_zh: &'static str,
    note_en: &'static str,
) -> Store {
    Store {
        id,
        publishing: publishing(id),
        name_zh,
        name_en,
        region: Region::Global,
        credential_kind,
        capabilities,
        note_zh,
        note_en,
        available: true,
    }
}

/// A store with no public publishing API: listed so developers know.
fn unsupported(
    id: &'static str,
    name_zh: &'static str,
    name_en: &'static str,
    note_zh: &'static str,
    note_en: &'static str,
) -> Store {
    Store {
        id,
        publishing: publishing(id),
        name_zh,
        name_en,
        region: Region::Global,
        credential_kind: "none",
        capabilities: caps(No, No, No, No, No, No),
        note_zh,
        note_en,
        available: false,
    }
}

pub fn find(id: &str) -> Option<Store> {
    all().into_iter().find(|s| s.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique() {
        let stores = all();
        let mut ids: Vec<_> = stores.iter().map(|s| s.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), stores.len());
    }

    #[test]
    fn every_available_store_has_credentials() {
        for s in all() {
            assert_eq!(
                s.available,
                crate::creds::set_for_store(s.id).is_some(),
                "{}",
                s.id
            );
        }
    }

    #[test]
    fn published_actions_match_the_release_engine_for_every_channel() {
        let stores = all();
        let available = stores.iter().filter(|s| !s.publishing.package_kinds.is_empty()).count();
        assert_eq!(available, crate::release::RELEASABLE.len());
        for store in stores {
            let submit = crate::release::RELEASABLE.contains(&store.id);
            assert_eq!(store.capabilities.upload_submit == Yes, submit, "{}", store.id);
            assert_eq!(!store.publishing.package_kinds.is_empty(), submit, "{}", store.id);
            if submit {
                assert!(store.available);
                assert_eq!(store.publishing.package_kinds, crate::precheck::accepted_kinds(store.id));
            }
            assert_eq!(store.publishing.scheduled, crate::release::supports_schedule(store.id));
        }
        let tencent = find("tencent").unwrap();
        assert!(tencent.available);
        assert_eq!(tencent.capabilities.exact_status, Unverified);
        assert_eq!(tencent.capabilities.upload_submit, Unverified);
    }

    #[test]
    fn find_known_store() {
        assert_eq!(find("oppo").unwrap().name_en, "OPPO");
        assert!(find("nope").is_none());
    }
}

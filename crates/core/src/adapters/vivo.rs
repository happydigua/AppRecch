//! vivo Open Platform publishing API.
//! Docs: https://dev.vivo.com.cn/documentCenter/doc/326

use serde_json::Value;

use super::sign::{hmac_sorted, unix_millis};
use super::*;
use crate::http::{Part, Request};

const API: &str = "https://developer-api.vivo.com.cn/router/rest";

pub struct Vivo {
    v: Values,
}

/// vivo uses `code` for the call and `subCode` for the business result;
/// both must be 0.
fn ok(r: &Response, what: &str) -> Result<Value> {
    let j = json_of(r, what)?;
    let msg = j["msg"].as_str().unwrap_or("").to_string();
    if r.status != 200 {
        return Err(StoreError::api(r.status, format!("{what}: {msg}")));
    }
    if j["code"].as_i64() != Some(0) {
        let code = str_of(&j["code"]).unwrap_or_default();
        return Err(StoreError::api(code, format!("{what}: {msg}")));
    }
    if let Some(sub) = str_of(&j["subCode"]) {
        if sub != "0" {
            return Err(StoreError::api(sub, format!("{what}: {msg}")));
        }
    }
    Ok(j["data"].clone())
}

fn status_of(audit: Option<i64>, sale: Option<i64>) -> (String, Option<Status>) {
    use Status::*;
    let audit_text = match audit {
        Some(1) => "草稿",
        Some(2) => "待审核",
        Some(3) => "审核通过",
        Some(4) => "审核不通过",
        Some(5) => "撤销审核",
        _ => "",
    };
    let sale_text = match sale {
        Some(0) => "待上架",
        Some(1) => "已上架",
        Some(2) => "已下架",
        _ => "",
    };
    let status = match (audit, sale) {
        (Some(1), _) => Some(Draft),
        (Some(2), _) => Some(InReview),
        (Some(3), Some(1)) => Some(Live),
        (Some(3), Some(2)) => Some(Withdrawn),
        (Some(3), _) => Some(Pending),
        (Some(4), _) => Some(Rejected),
        (Some(5), _) => Some(Withdrawn),
        _ => None,
    };
    let raw = [audit_text, sale_text]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("，");
    (raw, status)
}

impl Vivo {
    pub fn new(v: Values) -> Self {
        Vivo { v }
    }

    fn signed(&self, method: &str, mut p: Vec<(String, String)>) -> Vec<(String, String)> {
        for (k, v) in [
            ("method", method.to_string()),
            ("access_key", self.v["access_key"].clone()),
            ("timestamp", unix_millis().to_string()),
            ("format", "json".into()),
            ("v", "1.0".into()),
            ("sign_method", "hmac".into()),
            ("target_app_key", "developer".into()),
        ] {
            p.push((k.to_string(), v));
        }
        let sign = hmac_sorted(&p, "sign", &self.v["access_secret"]);
        p.push(("sign".into(), sign));
        p
    }
}

/// `yyyy-MM-dd HH:mm:ss` in China time.
fn vivo_time(unix: u64) -> String {
    crate::release::china_time(unix).replace('T', " ").trim_end_matches("+0800").to_string()
}

impl Adapter for Vivo {
    /// vivo has no token or "who am I" call, so credentials are only
    /// checked for real by a status query.
    fn verify(&self, _t: &dyn Transport) -> Result<Verified> {
        Ok(Verified::LocalOnly)
    }

    fn release_calls(&self, info: &PackageInfo, input: &ReleaseInput) -> Result<Vec<PlannedCall>> {
        let n = input.notes.chars().count();
        if !(5..=200).contains(&n) {
            return Err(StoreError::new(ErrorKind::Local, "vivo needs release notes of 5 to 200 characters"));
        }
        let mut submit = PlannedCall::new("submit", "POST", format!("{API} app.sync.update.app"))
            .param("packageName", &info.package)
            .param("versionCode", info.version_code.unwrap_or_default())
            .param("updateDesc", &input.notes)
            .param("compatibleDevice", "kept from the store when it says, else 1 (phone)");
        submit = match input.release_at {
            Some(at) => submit.param("onlineType", "2 (scheduled)").param("scheOnlineTime", vivo_time(at)),
            None => submit.param("onlineType", "1 (once approved)"),
        };
        let ri = input.review_info.normalized();
        if ri.has_account() {
            submit = submit.param("testAccount", &ri.account);
        }
        if let Some(rm) = ri.notes_text(200).map(|s| crate::apps::ReviewInfo::pad_bounded(&s, 10, 200)) {
            submit = submit.param("remark", rm);
        }
        Ok(vec![
            PlannedCall::new("upload", "POST", format!("{API} app.upload.apk.app")).param("packageName", &info.package).file(info),
            submit,
        ])
    }

    fn release(
        &self,
        t: &dyn Transport,
        info: &PackageInfo,
        input: &ReleaseInput,
        done: &mut dyn crate::release::Progress,
    ) -> std::result::Result<Option<String>, (String, StoreError)> {
        let md5 = md5_file(std::path::Path::new(&info.path)).map_err(|e| ("upload".to_string(), StoreError::new(ErrorKind::Local, e)))?;
        // The device setting the app already has, so an update doesn't change it.
        let form = self.signed("app.query.details", vec![("packageName".into(), info.package.clone())]);
        let d = ok(&send(t, &Request::post(API).form(form)).map_err(at("check"))?, "app.query.details").map_err(at("check"))?;
        let device = int_of(&d["compatibleDevice"]).unwrap_or(1);

        // Every field except the file is signed.
        let fields = self.signed("app.upload.apk.app", vec![("packageName".into(), info.package.clone()), ("fileMd5".into(), md5.clone())]);
        let mut parts: Vec<Part> = fields.into_iter().map(|(k, v)| Part::text(&k, v)).collect();
        parts.push(Part::file("file", std::path::Path::new(&info.path), "application/vnd.android.package-archive"));
        let up = ok(&send(t, &Request::post(API).multipart(parts)).map_err(at("upload"))?, "app.upload.apk.app").map_err(at("upload"))?;
        let Some(serial) = str_of(&up["serialnumber"]) else {
            return Err(("upload".into(), StoreError::api("no_serial", "app.upload.apk.app: no serialnumber")));
        };
        done.complete("upload")?;

        let version = int_of(&up["versionCode"]).or(info.version_code).unwrap_or_default();
        let mut p = vec![
            ("packageName".to_string(), info.package.clone()),
            ("versionCode".into(), version.to_string()),
            ("apk".into(), serial.clone()),
            ("fileMd5".into(), str_of(&up["fileMd5"]).unwrap_or(md5)),
            ("compatibleDevice".into(), device.to_string()),
            ("updateDesc".into(), input.notes.clone()),
        ];
        match input.release_at {
            Some(at) => {
                p.push(("onlineType".into(), "2".into()));
                p.push(("scheOnlineTime".into(), vivo_time(at)));
            }
            None => p.push(("onlineType".into(), "1".into())),
        }
        let ri = input.review_info.normalized();
        if ri.has_account() {
            let pw = if ri.is_sms() && ri.password.is_empty() { &ri.access_code } else { &ri.password };
            let ta = serde_json::json!([{"testAccount": ri.account, "testPassword": pw}]).to_string();
            p.push(("testAccount".into(), ta));
        }
        let mut remark_parts: Vec<String> = vec![];
        if ri.is_sms() && !ri.access_code.is_empty() {
            remark_parts.push(format!("登录方式：短信验证码，验证码：{}", ri.access_code));
        } else if !ri.access_code.is_empty() {
            remark_parts.push(format!("附加口令/邀请码：{}", ri.access_code));
        }
        if !ri.notes.is_empty() {
            remark_parts.push(ri.notes.clone());
        }
        if !remark_parts.is_empty() {
            let rm = crate::apps::ReviewInfo::pad_bounded(&remark_parts.join("；"), 10, 200);
            p.push(("remark".into(), rm));
        }
        let form = self.signed("app.sync.update.app", p);
        ok(&send(t, &Request::post(API).form(form)).map_err(at("submit"))?, "app.sync.update.app").map_err(at("submit"))?;
        done.complete("submit")?;
        Ok(Some(serial))
    }

    fn get_listing(&self, t: &dyn Transport, package: &str) -> Result<crate::metadata::Listing> {
        let form = self.signed("app.query.details", vec![("packageName".into(), package.into())]);
        let d = ok(&send(t, &Request::post(API).form(form))?, "app.query.details")?;
        if d.is_null() {
            return Err(StoreError::new(ErrorKind::AppNotFound, package));
        }
        let mut out = crate::metadata::Listing::new();
        out.insert(
            "zh-CN".into(),
            crate::metadata::Text {
                name: str_of(&d["mainTitle"]),
                short_description: str_of(&d["simpleDesc"]).or_else(|| str_of(&d["brief"])),
                description: str_of(&d["detailDesc"]).or_else(|| str_of(&d["description"])),
                release_notes: str_of(&d["updateDesc"]),
            },
        );
        Ok(out)
    }

    fn query(
        &self,
        t: &dyn Transport,
        package: &str,
        _store_app_id: Option<&str>,
    ) -> Result<RemoteState> {
        let form = self.signed(
            "app.query.details",
            vec![("packageName".into(), package.into())],
        );
        let d = ok(
            &send(t, &Request::post(API).form(form))?,
            "app.query.details",
        )?;
        if d.is_null() {
            return Err(StoreError::new(ErrorKind::AppNotFound, package));
        }
        let (raw, status) = status_of(int_of(&d["status"]), int_of(&d["saleStatus"]));
        let reason = if status == Some(Status::Rejected) {
            str_of(&d["unPassReason"])
        } else {
            None
        };
        let mut screenshots: Vec<String> = vec![];
        for key in ["screenshots", "picUrls", "screenshot"] {
            if let Some(arr) = d[key].as_array() {
                for v in arr {
                    if let Some(u) = str_of(v).filter(|s| s.starts_with("http")) {
                        screenshots.push(u);
                    }
                }
            } else if let Some(s) = str_of(&d[key]) {
                for u in s.split(',').map(str::trim).filter(|u| u.starts_with("http")) {
                    screenshots.push(u.to_string());
                }
            }
            if !screenshots.is_empty() {
                break;
            }
        }
        let detail = StoreDetail {
            icon_url: str_of(&d["iconUrl"]).or_else(|| str_of(&d["icon"])),
            screenshots,
            short_description: str_of(&d["simpleDesc"]).or_else(|| str_of(&d["brief"])),
            description: str_of(&d["detailDesc"]).or_else(|| str_of(&d["description"])),
            release_notes: str_of(&d["updateDesc"]),
            privacy_url: str_of(&d["privacyPolicyUrl"]).or_else(|| str_of(&d["privacyUrl"])),
            icp_number: str_of(&d["icpNumber"]).or_else(|| str_of(&d["icpNo"])).or_else(|| str_of(&d["recordNo"])),
            ..Default::default()
        };
        Ok(RemoteState {
            app_id: str_of(&d["appId"]),
            app_name: str_of(&d["mainTitle"]),
            version_name: str_of(&d["versionName"]),
            version_code: int_of(&d["versionCode"]),
            status,
            raw_status: raw,
            reason,
            detail: (!detail.is_empty()).then_some(detail),
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{Body, MockTransport};

    #[test]
    fn approved_and_live() {
        let vault = testutil::vault(
            "vivo",
            &[("access_key", "ak"), ("access_secret", "as-secret")],
        );
        let t = MockTransport::new(|req| {
            let Body::Form(f) = &req.body else {
                panic!("form expected")
            };
            assert_eq!(req.param("method"), Some("app.query.details"));
            assert_eq!(
                hmac_sorted(f, "sign", "as-secret"),
                req.param("sign").unwrap()
            );
            MockTransport::ok(
                r#"{"code":0,"subCode":"0","msg":"成功","data":{"mainTitle":"示例","versionCode":"180","versionName":"1.8.0","status":3,"saleStatus":1}}"#,
            )
        });
        let s = query(&vault, &t, "vivo", "com.example.app").unwrap();
        assert_eq!(s.status, Some(Status::Live));
        assert_eq!(s.raw_status, "审核通过，已上架");
    }

    #[test]
    fn business_error() {
        let vault = testutil::vault(
            "vivo",
            &[("access_key", "ak"), ("access_secret", "as-secret")],
        );
        let t = MockTransport::new(|_| {
            MockTransport::ok(r#"{"code":0,"subCode":"10003","msg":"应用不存在"}"#)
        });
        let e = query(&vault, &t, "vivo", "com.nope").unwrap_err();
        assert_eq!(e.kind, ErrorKind::Api);
        assert_eq!(e.code.as_deref(), Some("10003"));
    }

    #[test]
    fn upload_then_update() {
        let v = testutil::vault("vivo", &[("access_key", "ak"), ("access_secret", "vs-secret")]);
        let info = testutil::package("v.apk", "com.example.app", 190);
        assert!(release_calls(&v, "vivo", &info, &testutil::input("vivo", "短")).is_err());
        let input = testutil::input("vivo", "修复了一些问题");
        let t = MockTransport::new(|req| {
            let m = req.param("method").unwrap_or("");
            assert!(req.param("sign").is_some());
            MockTransport::ok(match m {
                "app.query.details" => r#"{"code":0,"subCode":"0","data":{"compatibleDevice":2,"versionCode":180}}"#,
                "app.upload.apk.app" => {
                    assert!(req.param("fileMd5").is_some());
                    r#"{"code":0,"subCode":"0","data":{"serialnumber":"SN1","versionCode":190,"fileMd5":"aa"}}"#
                }
                "app.sync.update.app" => {
                    assert_eq!(req.param("apk"), Some("SN1"));
                    assert_eq!(req.param("compatibleDevice"), Some("2"));
                    assert_eq!(req.param("onlineType"), Some("1"));
                    r#"{"code":0,"subCode":"0","msg":"ok"}"#
                }
                _ => panic!("{m}"),
            })
        });
        let mut done = vec![];
        assert_eq!(release(&v, &t, "vivo", &info, &input, &mut done).unwrap().as_deref(), Some("SN1"));
        t.lose_final_reply(|wire,progress|release(&v, wire, "vivo", &info, &input, progress));
        assert_eq!(done, ["upload", "submit"]);
        let reqs = t.requests.lock().unwrap();
        assert!(reqs.iter().all(|r| r.param("access_secret").is_none()));
    }

    #[test]
    fn schedule_format() {
        assert_eq!(vivo_time(1_704_070_861), "2024-01-01 09:01:01");
    }
}

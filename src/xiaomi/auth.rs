use chrono::Utc;
use rand::Rng;
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

const ACCOUNT_HOST: &str = "https://account.xiaomi.com";
const IDENTITY_HOST: &str = "https://account.xiaomi.com/identity";
const SID_HEALTH: &str = "miothealth";
const UA: &str = "MiFit/3.59.0 (Linux; U; Android 9; zh_CN; MI 8 Build/PKQ1.180729.001) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/80 Mobile Safari/537.36";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XiaomiSession {
    pub user_id: String,
    pub cuser_id: String,
    pub pass_token: String,
    pub ssecurity: String,
    pub service_token: String,
    pub region: String,
    pub updated_at: String,
}

#[derive(Clone)]
pub struct PendingTwoFactor {
    pub client: Client,
    pub context: String,
    pub flag: i64,
    pub method: String,
    pub hint: String,
    pub region: String,
    pub device_id: String,
    pub user_id: String,
}

pub enum LoginOutcome {
    Authenticated(XiaomiSession),
    TwoFactorPending(PendingTwoFactor),
}

#[derive(Debug, Error)]
pub enum XiaomiAuthError {
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("json parse error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("captcha required")]
    CaptchaRequired { captcha_url: String },
    #[error("xiaomi login failed (code {code}): {message}")]
    Rejected { code: i64, message: String },
    #[error("missing expected field in xiaomi response: {0}")]
    MissingField(&'static str),
}

fn parse_xiaomi_json(raw: &str) -> Result<Value, XiaomiAuthError> {
    let trimmed = raw.find('{').map_or(raw, |idx| &raw[idx..]);
    Ok(serde_json::from_str(trimmed)?)
}

fn random_device_id() -> String {
    const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut rng = rand::thread_rng();
    (0..16)
        .map(|_| {
            let idx = rng.gen_range(0..CHARS.len());
            CHARS[idx] as char
        })
        .collect()
}

fn identity_ua(device_id: &str, user_id: &str) -> String {
    format!(
        "Android-10-3.59.0-MI8-Xiaomi-{device_id}-{user_id} APP/com.mi.health APPV/359000 Platform/Android Region/SG L/en_US"
    )
}

pub fn md5_upper(password: &str) -> String {
    format!("{:X}", md5::compute(password.as_bytes()))
}

async fn exchange_sts_location(client: &Client, location: &str) -> Result<String, XiaomiAuthError> {
    let resp = client.get(location).header("User-Agent", UA).send().await?;

    for header in resp.headers().get_all(reqwest::header::SET_COOKIE) {
        if let Ok(text) = header.to_str()
            && let Some(rest) = text.strip_prefix("serviceToken=")
            && let Some(token) = rest.split(';').next()
            && !token.is_empty()
        {
            return Ok(token.to_string());
        }
    }
    Err(XiaomiAuthError::MissingField("serviceToken cookie"))
}

fn extract_query_param(url: &str, key: &str) -> Option<String> {
    let query = url.split('?').nth(1)?;
    for pair in query.split('&') {
        let mut parts = pair.splitn(2, '=');
        if parts.next() == Some(key)
            && let Some(val) = parts.next()
        {
            return Some(val.to_string());
        }
    }
    None
}

async fn start_2fa(
    client: Client,
    notification_url: &str,
    region: &str,
    device_id: String,
) -> Result<PendingTwoFactor, XiaomiAuthError> {
    let full_url = if notification_url.starts_with("http") {
        notification_url.to_string()
    } else {
        format!("{ACCOUNT_HOST}{notification_url}")
    };
    let context = extract_query_param(&full_url, "context").unwrap_or_default();
    let user_id = extract_query_param(&full_url, "userId").unwrap_or_default();
    let ua = identity_ua(&device_id, &user_id);

    let _ = client
        .get(&full_url)
        .header("User-Agent", &ua)
        .header("Referer", format!("{ACCOUNT_HOST}/"))
        .send()
        .await?;

    let list_text = client
        .get(format!("{IDENTITY_HOST}/list"))
        .header("User-Agent", &ua)
        .header("Referer", format!("{ACCOUNT_HOST}/"))
        .query(&[
            ("sid", SID_HEALTH),
            ("supportedMask", "0"),
            ("_locale", "en_US"),
            ("context", context.as_str()),
        ])
        .send()
        .await?
        .text()
        .await?;
    let idata = parse_xiaomi_json(&list_text)?;
    let flag = idata.get("flag").and_then(Value::as_i64).unwrap_or(8);
    let method = if flag == 8 { "Email" } else { "Phone" }.to_string();

    let _ = client
        .get(format!("{IDENTITY_HOST}/auth/verify{method}"))
        .header("User-Agent", &ua)
        .header("Referer", format!("{ACCOUNT_HOST}/"))
        .query(&[("_flag", flag.to_string()), ("_json", "true".to_string())])
        .send()
        .await?;

    let ticket_url = if method == "Email" {
        format!("{IDENTITY_HOST}/auth/sendEmailTicket")
    } else {
        format!("{IDENTITY_HOST}/auth/sendPhoneTicket")
    };
    let ticket_resp = client
        .post(&ticket_url)
        .header("User-Agent", &ua)
        .header("Referer", format!("{ACCOUNT_HOST}/"))
        .form(&[("retry", "0"), ("icode", ""), ("_json", "true")])
        .send()
        .await?;
    let ticket_body = ticket_resp.text().await.unwrap_or_default();
    tracing::info!("2FA sendTicket ({method}): {ticket_body}");

    let hint = ["mask", "notification", "email", "phone", "address"]
        .iter()
        .find_map(|k| idata.get(*k).and_then(Value::as_str))
        .unwrap_or("")
        .to_string();

    Ok(PendingTwoFactor {
        client,
        context,
        flag,
        method,
        hint,
        region: region.to_lowercase(),
        device_id,
        user_id,
    })
}

pub async fn finish_2fa(
    pending: &PendingTwoFactor,
    code: &str,
) -> Result<XiaomiSession, XiaomiAuthError> {
    let ua = identity_ua(&pending.device_id, &pending.user_id);
    let dc = Utc::now().timestamp_millis().to_string();
    let flag_str = pending.flag.to_string();

    let verify_resp = pending
        .client
        .post(format!("{IDENTITY_HOST}/auth/verify{}", pending.method))
        .header("User-Agent", &ua)
        .header("Referer", format!("{ACCOUNT_HOST}/"))
        .query(&[
            ("_dc", dc.as_str()),
            ("_flag", flag_str.as_str()),
            ("_json", "true"),
            ("sid", SID_HEALTH),
            ("context", pending.context.as_str()),
        ])
        .form(&[
            ("_flag", flag_str.as_str()),
            ("ticket", code.trim()),
            ("trust", "false"),
            ("_json", "true"),
        ])
        .send()
        .await?;

    let header_loc = verify_resp
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);
    let verify_text = verify_resp.text().await?;
    let vresp = parse_xiaomi_json(&verify_text).unwrap_or(Value::Null);

    let loc = vresp
        .get("location")
        .and_then(Value::as_str)
        .map(ToString::to_string)
        .or(header_loc);

    let Some(loc_url) = loc else {
        let err_code = vresp.get("code").and_then(Value::as_i64).unwrap_or(-1);
        let msg = vresp
            .get("desc")
            .or_else(|| vresp.get("tips"))
            .and_then(Value::as_str)
            .unwrap_or("2FA code verification failed")
            .to_string();
        return Err(XiaomiAuthError::Rejected {
            code: err_code,
            message: msg,
        });
    };

    let mut captured_ssecurity: Option<String> = None;
    let mut captured_pass_token: Option<String> = None;
    let mut captured_service_token: Option<String> = None;
    let mut captured_cuser_id: Option<String> = None;
    let mut captured_user_id: Option<String> = None;

    let mut current_loc = if loc_url.starts_with("http") {
        loc_url
    } else {
        format!("{ACCOUNT_HOST}{loc_url}")
    };
    for _ in 0..8 {
        let resp = pending
            .client
            .get(&current_loc)
            .header("User-Agent", UA)
            .send()
            .await?;

        if let Some(pragma) = resp
            .headers()
            .get("extension-pragma")
            .and_then(|v| v.to_str().ok())
            && let Ok(pj) = serde_json::from_str::<Value>(pragma)
            && let Some(sec) = pj.get("ssecurity").and_then(Value::as_str)
        {
            captured_ssecurity = Some(sec.to_string());
        }

        for header in resp.headers().get_all(reqwest::header::SET_COOKIE) {
            if let Ok(text) = header.to_str()
                && let Some((k, rest)) = text.split_once('=')
                && let Some(val) = rest.split(';').next()
                && !val.is_empty()
                && val != "EXPIRED"
            {
                match k.trim() {
                    "passToken" => captured_pass_token = Some(val.to_string()),
                    "serviceToken" => captured_service_token = Some(val.to_string()),
                    "cUserId" => captured_cuser_id = Some(val.to_string()),
                    "userId" => captured_user_id = Some(val.to_string()),
                    _ => {}
                }
            }
        }

        if let Some(next) = resp
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
        {
            current_loc = if next.starts_with("http") {
                next.to_string()
            } else {
                format!("{ACCOUNT_HOST}{next}")
            };
        } else {
            break;
        }
    }

    if let (Some(ssecurity), Some(service_token)) =
        (captured_ssecurity.clone(), captured_service_token.clone())
    {
        return Ok(XiaomiSession {
            user_id: captured_user_id.unwrap_or_else(|| pending.user_id.clone()),
            cuser_id: captured_cuser_id.unwrap_or_default(),
            pass_token: captured_pass_token.unwrap_or_default(),
            ssecurity,
            service_token,
            region: pending.region.clone(),
            updated_at: Utc::now().to_rfc3339(),
        });
    }

    let login_text = pending
        .client
        .get(format!(
            "{ACCOUNT_HOST}/pass/serviceLogin?sid={SID_HEALTH}&_json=true"
        ))
        .header("User-Agent", UA)
        .send()
        .await?
        .text()
        .await?;
    let payload = parse_xiaomi_json(&login_text)?;
    tracing::info!(
        "post-2FA serviceLogin keys: {:?}",
        payload.as_object().map(|m| m.keys().collect::<Vec<_>>())
    );
    let res_code = payload.get("code").and_then(Value::as_i64).unwrap_or(-1);
    if res_code != 0 {
        let message = payload
            .get("desc")
            .and_then(Value::as_str)
            .unwrap_or("post-2FA login failed")
            .to_string();
        return Err(XiaomiAuthError::Rejected {
            code: res_code,
            message,
        });
    }

    let ssecurity = payload
        .get("ssecurity")
        .and_then(Value::as_str)
        .ok_or(XiaomiAuthError::MissingField("ssecurity"))?
        .to_string();
    let pass_token = payload
        .get("passToken")
        .and_then(Value::as_str)
        .ok_or(XiaomiAuthError::MissingField("passToken"))?
        .to_string();
    let cuser_id = payload
        .get("cUserId")
        .and_then(Value::as_str)
        .ok_or(XiaomiAuthError::MissingField("cUserId"))?
        .to_string();
    let user_id = payload
        .get("userId")
        .map(|v| v.to_string().trim_matches('"').to_string())
        .ok_or(XiaomiAuthError::MissingField("userId"))?;
    let sts_loc = payload
        .get("location")
        .and_then(Value::as_str)
        .ok_or(XiaomiAuthError::MissingField("location"))?;

    let service_token = exchange_sts_location(&pending.client, sts_loc).await?;

    Ok(XiaomiSession {
        user_id,
        cuser_id,
        pass_token,
        ssecurity,
        service_token,
        region: pending.region.clone(),
        updated_at: Utc::now().to_rfc3339(),
    })
}

pub async fn login_with_password(
    username: &str,
    password: &str,
    region: &str,
    captcha_code: Option<&str>,
) -> Result<LoginOutcome, XiaomiAuthError> {
    let device_id = random_device_id();
    let client = Client::builder()
        .cookie_store(true)
        .redirect(reqwest::redirect::Policy::none())
        .build()?;

    let init_url = format!("{ACCOUNT_HOST}/pass/serviceLogin?sid={SID_HEALTH}&_json=true");
    let init_text = client
        .get(&init_url)
        .header("User-Agent", UA)
        .send()
        .await?
        .text()
        .await?;
    let init = parse_xiaomi_json(&init_text)?;

    let sign = init
        .get("_sign")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let qs = init
        .get("qs")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let callback = init
        .get("callback")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    let hash = md5_upper(password);
    let mut form = vec![
        ("user", username.to_string()),
        ("hash", hash),
        ("sid", SID_HEALTH.to_string()),
        ("_sign", sign),
        ("qs", qs),
        ("callback", callback),
        ("_json", "true".to_string()),
    ];
    if let Some(code) = captcha_code.filter(|c| !c.trim().is_empty()) {
        form.push(("captCode", code.trim().to_string()));
    }

    let auth_text = client
        .post(format!("{ACCOUNT_HOST}/pass/serviceLoginAuth2"))
        .header("User-Agent", UA)
        .form(&form)
        .send()
        .await?
        .text()
        .await?;
    let auth = parse_xiaomi_json(&auth_text)?;

    let code = auth.get("code").and_then(Value::as_i64).unwrap_or(-1);
    if code == 87001 {
        let captcha_url = auth
            .get("captchaUrl")
            .and_then(Value::as_str)
            .map(|u| {
                if u.starts_with("http") {
                    u.to_string()
                } else {
                    format!("{ACCOUNT_HOST}{u}")
                }
            })
            .unwrap_or_default();
        return Err(XiaomiAuthError::CaptchaRequired { captcha_url });
    }
    if let Some(notif) = auth
        .get("notificationUrl")
        .and_then(Value::as_str)
        .filter(|u| !u.is_empty())
    {
        let pending = start_2fa(client, notif, region, device_id).await?;
        return Ok(LoginOutcome::TwoFactorPending(pending));
    }
    if code != 0 {
        let message = auth
            .get("desc")
            .or_else(|| auth.get("description"))
            .and_then(Value::as_str)
            .unwrap_or("unknown error")
            .to_string();
        return Err(XiaomiAuthError::Rejected { code, message });
    }

    let ssecurity = auth
        .get("ssecurity")
        .and_then(Value::as_str)
        .ok_or(XiaomiAuthError::MissingField("ssecurity"))?
        .to_string();
    let pass_token = auth
        .get("passToken")
        .and_then(Value::as_str)
        .ok_or(XiaomiAuthError::MissingField("passToken"))?
        .to_string();
    let cuser_id = auth
        .get("cUserId")
        .and_then(Value::as_str)
        .ok_or(XiaomiAuthError::MissingField("cUserId"))?
        .to_string();
    let user_id = auth
        .get("userId")
        .map(|v| v.to_string().trim_matches('"').to_string())
        .ok_or(XiaomiAuthError::MissingField("userId"))?;
    let location = auth
        .get("location")
        .and_then(Value::as_str)
        .ok_or(XiaomiAuthError::MissingField("location"))?;

    let service_token = exchange_sts_location(&client, location).await?;

    Ok(LoginOutcome::Authenticated(XiaomiSession {
        user_id,
        cuser_id,
        pass_token,
        ssecurity,
        service_token,
        region: region.to_lowercase(),
        updated_at: Utc::now().to_rfc3339(),
    }))
}

pub async fn refresh_with_pass_token(
    session: &XiaomiSession,
) -> Result<XiaomiSession, XiaomiAuthError> {
    let client = Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .build()?;

    let cookie = format!(
        "userId={}; passToken={}; cUserId={}",
        session.user_id, session.pass_token, session.cuser_id
    );
    let url = format!("{ACCOUNT_HOST}/pass/serviceLogin?sid={SID_HEALTH}&_json=true");
    let text = client
        .get(&url)
        .header("User-Agent", UA)
        .header("Cookie", cookie)
        .send()
        .await?
        .text()
        .await?;
    let payload = parse_xiaomi_json(&text)?;

    let code = payload.get("code").and_then(Value::as_i64).unwrap_or(-1);
    if code != 0 {
        let message = payload
            .get("desc")
            .or_else(|| payload.get("description"))
            .and_then(Value::as_str)
            .unwrap_or("refresh rejected")
            .to_string();
        return Err(XiaomiAuthError::Rejected { code, message });
    }

    let ssecurity = payload
        .get("ssecurity")
        .and_then(Value::as_str)
        .ok_or(XiaomiAuthError::MissingField("ssecurity"))?
        .to_string();
    let location = payload
        .get("location")
        .and_then(Value::as_str)
        .ok_or(XiaomiAuthError::MissingField("location"))?;
    let pass_token = payload
        .get("passToken")
        .and_then(Value::as_str)
        .map_or_else(|| session.pass_token.clone(), ToString::to_string);

    let service_token = exchange_sts_location(&client, location).await?;

    Ok(XiaomiSession {
        user_id: session.user_id.clone(),
        cuser_id: session.cuser_id.clone(),
        pass_token,
        ssecurity,
        service_token,
        region: session.region.clone(),
        updated_at: Utc::now().to_rfc3339(),
    })
}

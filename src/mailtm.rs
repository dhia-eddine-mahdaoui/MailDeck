//! The only network boundary for the inbox. Never follow message-supplied URLs.
use reqwest::{Method, StatusCode, blocking::Client, redirect::Policy};
use serde_json::{Value, json};
use std::{io::Read, time::Duration};

pub const MAX: usize = 10 * 1024 * 1024;
type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "Unexpected response from Mail.tm. Try again later.";
const NETWORK: &str = "Could not reach Mail.tm over HTTPS. Check your connection and try again.";
const LIMIT: &str = "Message exceeds MailDeck’s 10 MiB import limit.";
const EXPIRED: &str = "Mailbox authentication expired.";
const BASE: &str = "https://api.mail.tm";

pub struct Letter {
    pub id: String,
    pub subject: String,
    pub from: String,
    pub date: String,
    pub size: usize,
}

pub trait Provider: Send {
    fn address(&self) -> &str;
    fn list(&mut self) -> Result<Vec<Letter>>;
    fn source(&mut self, id: &str) -> Result<Vec<u8>>;
    fn delete(&mut self) -> Result<()>;
}
struct MailTm {
    client: Client,
    address: String,
    password: String,
    id: String,
    token: String,
}

fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn members(v: &Value) -> Result<&Vec<Value>> {
    v["hydra:member"]
        .as_array()
        .or_else(|| v["member"].as_array())
        .or_else(|| v.as_array())
        .ok_or(INVALID)
}
fn domain(v: &Value) -> Result<&str> {
    members(v)?
        .iter()
        .filter(|d| d["isActive"] == true && d["isPrivate"] != true)
        .filter_map(|d| d["domain"].as_str())
        .find(|s| {
            s.len() < 254
                && s.contains('.')
                && s.split('.').all(|label| {
                    !label.is_empty()
                        && label.len() <= 63
                        && label
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                })
        })
        .ok_or("No active Mail.tm domain is available. Try again later.")
}
fn text(v: &Value) -> String {
    v.as_str()
        .unwrap_or_default()
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
        })
        .take(180)
        .collect()
}
fn letters(v: &Value) -> Result<Vec<Letter>> {
    let mut rows = vec![];
    for item in members(v)?.iter().take(30) {
        if item["isDeleted"] == true {
            continue;
        }
        let id = item["id"]
            .as_str()
            .filter(|id| valid_id(id))
            .ok_or(INVALID)?;
        let subject = text(&item["subject"]);
        rows.push(Letter {
            id: id.into(),
            subject: if subject.trim().is_empty() {
                "(No subject)".into()
            } else {
                subject
            },
            from: text(&item["from"]["address"]),
            date: text(&item["createdAt"]),
            size: item["size"].as_u64().unwrap_or_default() as usize,
        });
    }
    Ok(rows)
}
fn raw(mut v: Value) -> Result<Vec<u8>> {
    let Value::String(data) = v["data"].take() else {
        return Err(INVALID);
    };
    if data.len() > MAX {
        return Err(LIMIT);
    }
    if !data.contains('\n') || !data.contains(':') {
        return Err("Mail.tm did not return a readable EML source.");
    }
    Ok(data.into_bytes())
}
fn random() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "Could not generate a private inbox credential.")?;
    Ok(format!("{:032x}", u128::from_le_bytes(bytes)))
}
impl MailTm {
    fn request(&self, method: Method, path: &str, login: bool, cap: usize) -> Result<Value> {
        let deleting = method == Method::DELETE;
        let mut req = self
            .client
            .request(method, format!("{BASE}{path}"))
            .header("Accept", "application/ld+json, application/json");
        if login {
            req = req.json(&json!({"address":self.address,"password":self.password}))
        } else if !self.token.is_empty() {
            req = req.bearer_auth(&self.token)
        }
        let response = req.send().map_err(|_| NETWORK)?;
        match response.status() {
            StatusCode::UNAUTHORIZED => return Err(EXPIRED),
            StatusCode::TOO_MANY_REQUESTS => {
                return Err("Mail.tm is rate limiting requests. Please wait a minute.");
            }
            StatusCode::NOT_FOUND if deleting => return Ok(Value::Null),
            StatusCode::NOT_FOUND => {
                return Err("Mailbox or message unavailable. Refresh the inbox.");
            }
            StatusCode::UNPROCESSABLE_ENTITY => {
                return Err("Mail.tm rejected the temporary address. Try creating another one.");
            }
            StatusCode::FORBIDDEN => {
                return Err(
                    "Mail.tm denied this request. Access may be restricted on your network.",
                );
            }
            code if !code.is_success() => return Err("Mail.tm is unavailable. Try again later."),
            _ => {}
        }
        if deleting {
            return Ok(Value::Null);
        }
        let mut bytes = Vec::new();
        response
            .take(cap as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| NETWORK)?;
        if bytes.len() > cap {
            return Err("Inbox response too large to process.");
        }
        serde_json::from_slice(&bytes).map_err(|_| INVALID)
    }
    fn login(&mut self) -> Result<()> {
        let v = self.request(Method::POST, "/token", true, 32 * 1024)?;
        self.token = v["token"]
            .as_str()
            .filter(|s| !s.is_empty() && s.len() < 16384)
            .ok_or(INVALID)?
            .into();
        Ok(())
    }
    fn authenticated(&mut self, method: Method, path: &str, cap: usize) -> Result<Value> {
        if self.token.is_empty() {
            self.login()?;
        }
        let result = self.request(method.clone(), path, false, cap);
        if matches!(result, Err(EXPIRED)) {
            self.login()?;
            self.request(method, path, false, cap)
        } else {
            result
        }
    }
}
pub fn create() -> Result<Box<dyn Provider>> {
    let client = Client::builder()
        .https_only(true)
        .redirect(Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(12))
        .user_agent(concat!("MailDeck/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| NETWORK)?;
    let mut api = MailTm {
        client,
        address: String::new(),
        password: random()?,
        id: String::new(),
        token: String::new(),
    };
    let domains = api.request(Method::GET, "/domains", false, 128 * 1024)?;
    api.address = format!("md{}@{}", &random()?[..22], domain(&domains)?);
    let account = api.request(Method::POST, "/accounts", true, 64 * 1024)?;
    api.id = account["id"]
        .as_str()
        .filter(|s| valid_id(s))
        .ok_or(INVALID)?
        .into();
    Ok(Box::new(api))
}
impl Provider for MailTm {
    fn address(&self) -> &str {
        &self.address
    }
    fn list(&mut self) -> Result<Vec<Letter>> {
        letters(&self.authenticated(Method::GET, "/messages?page=1", 2 * 1024 * 1024)?)
    }
    fn source(&mut self, id: &str) -> Result<Vec<u8>> {
        if !valid_id(id) {
            return Err(INVALID);
        }
        raw(self.authenticated(Method::GET, &format!("/sources/{id}"), MAX * 2 + 1024)?)
    }
    fn delete(&mut self) -> Result<()> {
        self.authenticated(Method::DELETE, &format!("/accounts/{}", self.id), 0)
            .map(|_| ())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_and_message_boundaries() {
        assert_eq!(domain(&json!({"hydra:member":[{"isActive":true,"domain":"no/test.example"},{"isPrivate":true,"isActive":true,"domain":"internal.invalid"},{"isActive":true,"domain":"test.example"}]})).unwrap(),"test.example");
        for id in ["", "..", "/foo", "?x", "a#", "https://example.org", "a%2fb"] {
            assert!(!valid_id(id));
        }
        let list=letters(&json!({"hydra:member":[{"id":"123","subject":"Hello\n\u{202e}there","downloadUrl":"https://example.invalid/","from":{"address":"test@example.invalid"}}]})).unwrap();
        assert_eq!(list[0].subject, "Hellothere");
        assert_eq!(list[0].from, "test@example.invalid");
        assert!(raw(json!({"downloadUrl":"https://example.invalid/"})).is_err());
    }
    #[test]
    fn preserves_delivered_mime() {
        let bytes =
            raw(json!({"data":"Subject: Test\r\nContent-Type: text/html\r\n\r\n<p>Hello</p>"}))
                .unwrap();
        let mail = crate::import::parse(bytes.clone(), true).unwrap();
        assert_eq!(mail.raw, bytes);
        assert_eq!(mail.html, "<p>Hello</p>");
    }
    #[test]
    #[ignore = "Creates and deletes one empty temporary Mail.tm inbox"]
    fn live_lifecycle() {
        let mut provider = create().unwrap();
        let result = provider.list();
        provider.delete().expect("temporary inbox deletion failed");
        assert!(result.is_ok(), "{:?}", result.err());
    }
}

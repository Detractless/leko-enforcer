//! The services a key can be for and the request shape of each. Two shapes cover them all:
//! OpenAI style (Bearer key, GET /models, POST /chat/completions) and the Anthropic style
//! (x-api-key, GET /models, POST /messages). The address a key is sent to is decided here and
//! nowhere else: one fixed https address per service, or the https address typed for "Other".

use crate::fail::Fail;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    OpenAi,
    Anthropic,
}

/// Where and how to talk to one service.
#[derive(Clone, Debug)]
pub struct Target {
    pub service: String,
    pub base: String,
    pub shape: Shape,
    /// The name of the size limit field in a chat request.
    pub limit_field: &'static str,
    /// A cheap address that refuses a bad key, for a service whose model list is public.
    pub key_check: Option<&'static str>,
    /// A model name that is missing from the list may still be one the service takes.
    pub lookup_one: bool,
}

/// The target of a service. `address` is only read for "other" and must be https. `test_base`
/// replaces the address once the real one passed its checks (the loopback test seam).
pub fn target(service: &str, address: Option<&str>, test_base: Option<&str>) -> Result<Target, Fail> {
    let (base, shape, limit_field, key_check, lookup_one) = match service {
        "openai" => ("https://api.openai.com/v1".to_string(), Shape::OpenAi, "max_completion_tokens", None, true),
        "anthropic" => ("https://api.anthropic.com/v1".to_string(), Shape::Anthropic, "max_tokens", None, true),
        "google" => ("https://generativelanguage.googleapis.com/v1beta/openai".to_string(), Shape::OpenAi, "max_tokens", None, false),
        "openrouter" => ("https://openrouter.ai/api/v1".to_string(), Shape::OpenAi, "max_tokens", Some("/key"), false),
        "other" => (other_address(address.unwrap_or(""))?, Shape::OpenAi, "max_tokens", None, false),
        _ => return Err(Fail::new("bad_request", "that service is not known")),
    };
    let base = test_base.map(str::to_string).unwrap_or(base);
    Ok(Target { service: service.to_string(), base, shape, limit_field, key_check, lookup_one })
}

/// An "Other" address: https, a host, no user name, no query. The slash at the end is dropped.
pub fn other_address(text: &str) -> Result<String, Fail> {
    let text = text.trim();
    let url = url::Url::parse(text).map_err(|_| Fail::new("bad_address", "that address is not an address"))?;
    if url.scheme() != "https" { return Err(Fail::new("not_https", "only https addresses are allowed")); }
    let clean = url.host_str().is_some() && url.username().is_empty() && url.password().is_none() && url.query().is_none() && url.fragment().is_none();
    if !clean { return Err(Fail::new("bad_address", "that address is not an address")); }
    Ok(text.trim_end_matches('/').to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_service_has_one_https_address_and_other_must_be_https() {
        for name in ["openai", "anthropic", "google", "openrouter"] {
            assert!(target(name, None, None).unwrap().base.starts_with("https://"), "{name}");
        }
        assert_eq!(target("other", Some(" https://models.example.com/v1/ "), None).unwrap().base, "https://models.example.com/v1");
        for (bad, why) in [("http://models.example.com/v1", "not_https"), ("ftp://x.com", "not_https"), ("https://user:pw@x.com/v1", "bad_address"),
            ("https://x.com/v1?k=1", "bad_address"), ("models.example.com", "bad_address"), ("", "bad_address")] {
            assert_eq!(target("other", Some(bad), None).unwrap_err().why, why, "{bad}");
        }
        // The test address replaces the base only after the typed address passed.
        assert!(target("other", Some("http://127.0.0.1:1"), Some("http://127.0.0.1:2")).is_err());
        assert_eq!(target("openai", None, Some("http://127.0.0.1:2")).unwrap().base, "http://127.0.0.1:2");
        assert!(target("nobody", None, None).is_err());
    }
}

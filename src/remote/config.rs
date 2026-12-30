/// Why a [`RemoteConfig`] was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// The endpoint is not an `https://` URL with a valid authority: an
    /// ASCII host using only letters, digits, hyphens and dots (use punycode
    /// for international names) or a well-formed bracketed IPv6 address, an
    /// optional numeric port from 0 to 65535, no embedded credentials, and no
    /// whitespace, control characters or forbidden authority characters
    /// (`%`, `\`, `<`, `>`, `^`, `|`).
    Endpoint,
    /// The model identifier is empty or contains whitespace or control characters.
    Model,
    /// The provider ID is empty or contains whitespace or control characters.
    ProviderId,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Endpoint => {
                "endpoint must be an https URL with a valid ASCII host or bracketed \
                 IPv6 address, an optional port from 0 to 65535, no embedded \
                 credentials, and no whitespace, control characters or forbidden \
                 authority characters"
            }
            Self::Model => "model identifier must be non-empty without whitespace",
            Self::ProviderId => "provider ID must be non-empty without whitespace",
        })
    }
}

impl std::error::Error for ConfigError {}

/// Host-supplied adapter configuration: endpoint and model identifier. It holds
/// no credential; credentials belong to the host's [`Transport`](super::Transport).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteConfig {
    pub(super) endpoint: String,
    pub(super) hostname: String,
    pub(super) model: String,
    pub(super) provider_id: Option<String>,
}

fn plain(s: &str) -> bool {
    !s.is_empty() && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}

impl RemoteConfig {
    /// `endpoint` is the full request URL (for example
    /// `https://api.typesafe.ai/v1/systemone`); `model` is the identifier sent
    /// on the wire, alias or version.
    pub fn new(endpoint: &str, model: &str) -> Result<Self, ConfigError> {
        if !plain(model) {
            return Err(ConfigError::Model);
        }
        let hostname = hostname(endpoint).ok_or(ConfigError::Endpoint)?;
        Ok(Self {
            endpoint: endpoint.into(),
            hostname,
            model: model.into(),
            provider_id: None,
        })
    }

    /// Overrides the registry ID, which defaults to `jev`, `openai` or
    /// `anthropic`. Use it to register two endpoints of one protocol.
    pub fn with_provider_id(mut self, id: &str) -> Result<Self, ConfigError> {
        if !plain(id) {
            return Err(ConfigError::ProviderId);
        }
        self.provider_id = Some(id.into());
        Ok(self)
    }

    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    pub fn model(&self) -> &str {
        &self.model
    }
}

/// Host text must be ASCII: letters, digits, hyphens and dots only.
/// International names must use their punycode form.
fn ascii_host(host: &str) -> bool {
    !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'.')
}

/// Validate the authority before extracting the hostname for the descriptor.
/// The transport still receives the original endpoint verbatim.
fn hostname(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    if !plain(url) {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    // Percent-encoding can hide credentials, whitespace or delimiters, and
    // this parser does not decode host text.
    if authority.contains(['@', '\\', '<', '>', '^', '|', '%']) {
        return None;
    }
    let (host, suffix) = if let Some(bracketed) = authority.strip_prefix('[') {
        let (address, suffix) = bracketed.split_once(']')?;
        address.parse::<std::net::Ipv6Addr>().ok()?;
        (address, suffix)
    } else {
        if authority.contains(['[', ']']) {
            return None;
        }
        let (host, suffix) = authority.split_at(authority.find(':').unwrap_or(authority.len()));
        if !ascii_host(host) {
            return None;
        }
        (host, suffix)
    };
    if !suffix.is_empty() {
        let port = suffix.strip_prefix(':')?;
        // Integer parsing alone accepts a leading plus sign.
        if !port.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        port.parse::<u16>().ok()?;
    }
    Some(host.to_ascii_lowercase())
}

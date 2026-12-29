/// Why a [`RemoteConfig`] was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// The endpoint is not an `https://` URL with a host, or it embeds
    /// credentials (`user:password@host`) or whitespace.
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
                "endpoint must be an https URL with a host and no embedded credentials"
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

/// The host name of an `https://` URL, or `None` for anything else, including
/// URLs with userinfo, no host, or whitespace.
fn hostname(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://")?;
    if !plain(url) {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    if authority.contains('@') {
        return None;
    }
    let host = match authority.strip_prefix('[') {
        Some(v6) => v6.split_once(']')?.0,
        None => authority.split(':').next()?,
    };
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

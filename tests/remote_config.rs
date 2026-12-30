//! Configuration validation, plus manifest checks that the default build
//! carries no runtime dependencies and `remote` adds only the JSON one.
//!
//! The manifest checks parse `Cargo.toml` directly. They deliberately do not
//! spawn `cargo`: a nested cargo inherits the outer run's package-cache lock
//! and, with `--offline`, fails on any dependency the outer job has not cached.

/// Returns the `key = value` entries of one top-level manifest table, with
/// comments and blank lines removed. Values in this manifest are single-line.
fn table(name: &str) -> Vec<(String, String)> {
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    let mut in_table = false;
    let mut found = false;
    let mut entries = Vec::new();
    for raw in manifest.lines() {
        let line = raw.trim();
        if line.starts_with('[') {
            in_table = line == format!("[{name}]");
            found |= in_table;
        } else if in_table && !line.is_empty() && !line.starts_with('#') {
            let (key, value) = line.split_once('=').expect("key = value entry");
            entries.push((key.trim().to_owned(), value.trim().to_owned()));
        }
    }
    assert!(found, "[{name}] table missing from Cargo.toml");
    entries
}

fn is_optional(value: &str) -> bool {
    let compact: String = value.chars().filter(|c| !c.is_whitespace()).collect();
    compact.starts_with('{')
        && (compact.contains(",optional=true,")
            || compact.contains(",optional=true}")
            || compact.contains("{optional=true"))
}

#[test]
fn default_dependency_tree_has_no_runtime_dependencies() {
    let deps = table("dependencies");
    assert!(!deps.is_empty(), "expected the optional serde_json entry");
    for (name, value) in &deps {
        assert!(is_optional(value), "`{name}` must be optional: {value}");
    }
    // Neither default nor `fake` may switch an optional dependency on.
    let features = table("features");
    for feature in ["default", "fake"] {
        let (_, value) = features
            .iter()
            .find(|(k, _)| k == feature)
            .unwrap_or_else(|| panic!("feature `{feature}` missing"));
        assert!(!value.contains("dep:"), "`{feature}` enables a dependency");
    }
    assert_eq!(
        features.iter().find(|(k, _)| k == "default").unwrap().1,
        "[]"
    );
}

#[test]
fn remote_feature_adds_only_the_json_dependency() {
    let deps = table("dependencies");
    let (_, json) = deps
        .iter()
        .find(|(k, _)| k == "serde_json")
        .expect("serde_json declared");
    assert!(is_optional(json), "serde_json must be optional: {json}");
    assert_eq!(deps.len(), 1, "no other runtime dependency: {deps:?}");
    let features = table("features");
    let (_, remote) = features
        .iter()
        .find(|(k, _)| k == "remote")
        .expect("remote feature");
    assert_eq!(remote, r#"["dep:serde_json"]"#);
}

#[cfg(feature = "remote")]
mod config {
    use inference_connectors::remote::*;
    use inference_connectors::*;

    #[test]
    fn endpoints() {
        for bad in [
            "",
            "http://models.example.test/v1",
            "ftp://models.example.test",
            "https://",
            "https:///v1",
            "https://user:secret@models.example.test/v1",
            "https://token@models.example.test/",
            "https://models.example.test:bad/v1",
            "https://models.example.test:/v1",
            "https://models.example.test:+443/",
            "https://models.example.test:65536/",
            "https://models.example.test:443:443/",
            "https://:443/",
            "https://[::1]extra/v1",
            "https://[::1]:65536/",
            "https://[not-ipv6]/",
            "https://[::1/",
            "https://::1/",
            "https://host]/",
            r"https://host\other/",
            "https://user%40host/",
            "https://models%2Eexample.test/",
            "https://münchen.example/v1",
            "https://例え.テスト/v1",
            "https://models_api.example.test/v1",
            "https://models .example.test/",
            "https://models.example.test/\n",
            "models.example.test",
        ] {
            assert_eq!(
                RemoteConfig::new(bad, "m"),
                Err(ConfigError::Endpoint),
                "{bad:?}"
            );
        }
        for ch in ['!', '$', '&', '\'', '(', ')', '*', '+', ',', ';', '='] {
            let url = format!("https://models{ch}example.test/v1");
            assert_eq!(
                RemoteConfig::new(&url, "m"),
                Err(ConfigError::Endpoint),
                "{url:?}"
            );
        }
        for (url, host) in [
            ("https://Models.Example.test/v1/x", "models.example.test"),
            ("https://xn--bcher-kva.example/v1", "xn--bcher-kva.example"),
            ("https://models.example.test:8443/v1", "models.example.test"),
            ("https://models.example.test", "models.example.test"),
            (
                "https://models.example.test?api-version=1",
                "models.example.test",
            ),
            ("https://[::1]:8443/v1", "::1"),
            ("https://[2001:DB8::1]?a=b", "2001:db8::1"),
            (
                "https://Models.Example.test:65535/v1?q=x:y",
                "models.example.test",
            ),
        ] {
            let c = RemoteConfig::new(url, "m").unwrap();
            assert_eq!(c.endpoint(), url);
            let p = RemoteProvider::openai(c, std::sync::Arc::new(Never));
            match p.descriptor().execution {
                ExecutionLocation::Remote { provider_hostname } => {
                    assert_eq!(provider_hostname, host)
                }
                ExecutionLocation::OnDevice => panic!(),
            }
        }
    }

    #[test]
    fn model_and_provider_id() {
        for bad in ["", " ", "a b", "a\n"] {
            assert_eq!(
                RemoteConfig::new("https://h.example.test", bad),
                Err(ConfigError::Model)
            );
            let c = RemoteConfig::new("https://h.example.test", "m").unwrap();
            assert_eq!(c.with_provider_id(bad), Err(ConfigError::ProviderId));
        }
        let c = RemoteConfig::new("https://h.example.test", "m").unwrap();
        assert_eq!(c.model(), "m");
        for (p, id) in [
            (RemoteProvider::jev as fn(_, _) -> _, "jev"),
            (RemoteProvider::openai, "openai"),
            (RemoteProvider::anthropic, "anthropic"),
        ] {
            let d = p(c.clone(), std::sync::Arc::new(Never)).descriptor();
            assert_eq!(d.identity.provider_id, id);
            assert_eq!(d.identity.model_id, "m");
        }
    }

    struct Never;
    impl Transport for Never {
        fn send(
            &self,
            _: TransportRequest,
        ) -> BoxFuture<'_, Result<TransportResponse, TransportError>> {
            Box::pin(std::future::pending())
        }
    }
}

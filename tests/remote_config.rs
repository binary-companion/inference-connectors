//! Configuration validation, plus a check that the default build carries no
//! runtime dependencies.
use std::process::Command;

fn cargo_tree(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO"))
        .args([
            "tree",
            "--edges",
            "normal",
            "--prefix",
            "none",
            "--locked",
            "--offline",
        ])
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("cargo tree runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn default_dependency_tree_has_no_runtime_dependencies() {
    let tree = cargo_tree(&[]);
    let lines: Vec<&str> = tree.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(lines.len(), 1, "only the crate itself:\n{tree}");
    assert!(lines[0].starts_with("inference-connectors "));
    // The fake feature adds nothing either.
    assert_eq!(cargo_tree(&["--features", "fake"]).lines().count(), 1);
}

#[test]
fn remote_feature_adds_only_the_json_dependency() {
    let tree = cargo_tree(&["--features", "remote"]);
    let direct: Vec<&str> = tree
        .lines()
        .filter(|l| l.starts_with("serde_json "))
        .collect();
    assert_eq!(direct.len(), 1, "{tree}");
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
    assert!(manifest.contains("optional = true"));
    assert!(manifest.contains(r#"remote = ["dep:serde_json"]"#));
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
        for (url, host) in [
            ("https://Models.Example.test/v1/x", "models.example.test"),
            ("https://models.example.test:8443/v1", "models.example.test"),
            ("https://models.example.test", "models.example.test"),
            (
                "https://models.example.test?api-version=1",
                "models.example.test",
            ),
            ("https://[::1]:8443/v1", "::1"),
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

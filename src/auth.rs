use base64::{engine::general_purpose::STANDARD, Engine};
use rand::RngCore;
use std::{
    collections::HashMap,
    fs,
    io::{self, Write},
    path::Path,
    sync::Arc,
};
use subtle::ConstantTimeEq;

// A configured controller secret takes precedence. Never put generated credentials
// on the command line, in the served assets, logs, or in a packaged default file.
pub fn load_token(dir: &Path, configured: &str) -> io::Result<Arc<str>> {
    let token = if !configured.is_empty() {
        configured.to_owned()
    } else {
        let path = dir.join("admin.token");
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        match opts.open(&path) {
            Ok(mut file) => {
                let mut raw = [0u8; 24];
                rand::rngs::OsRng.fill_bytes(&mut raw);
                let token = hex::encode(raw);
                writeln!(file, "{token}")?;
                file.sync_all()?;
                token
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    fs::set_permissions(&path, fs::Permissions::from_mode(0o600))?;
                }
                fs::read_to_string(path)?.trim_end().to_owned()
            }
            Err(e) => return Err(e),
        }
    };
    if token.len() < 16 || token.len() > 256 || !token.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(io::Error::new(io::ErrorKind::InvalidData,
            "admin.token or controller_secret must contain 16-256 printable non-space ASCII characters"));
    }
    Ok(token.into())
}

pub fn authorized(header: Option<&str>, token: &str) -> bool {
    let Some((scheme, value)) = header.and_then(|h| h.split_once(' ')) else {
        return false;
    };
    if token.is_empty() {
        return false;
    }
    if scheme.eq_ignore_ascii_case("bearer") {
        return bool::from(value.as_bytes().ct_eq(token.as_bytes()));
    }
    if scheme.eq_ignore_ascii_case("basic") {
        let Ok(raw) = STANDARD.decode(value) else {
            return false;
        };
        return raw
            .strip_prefix(b"admin:")
            .is_some_and(|v| bool::from(v.ct_eq(token.as_bytes())));
    }
    false
}

pub fn same_origin(headers: &HashMap<String, String>, method: &str) -> bool {
    if let Some(origin) = headers.get("origin") {
        return headers
            .get("host")
            .is_some_and(|host| origin == &format!("http://{host}"));
    }
    // Browsers automatically resend Basic credentials. Writes without Origin
    // are only accepted from explicit API clients carrying a Bearer token.
    matches!(method, "GET" | "HEAD")
        || headers
            .get("authorization")
            .and_then(|v| v.split_once(' '))
            .is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn require_correct_credentials() {
        let token = "test-only-local-token";
        assert!(!authorized(None, token));
        assert!(!authorized(Some("Bearer incorrect"), token));
        assert!(authorized(Some(&format!("Bearer {token}")), token));
        for user in ["admin", "other"] {
            let basic = format!("Basic {}", STANDARD.encode(format!("{user}:{token}")));
            assert_eq!(authorized(Some(&basic), token), user == "admin");
        }
    }

    #[test]
    fn restrict_browser_origins() {
        let mut h = HashMap::from([("host".into(), "router.local:9090".into())]);
        assert!(!same_origin(&h, "POST"));
        h.insert("origin".into(), "http://router.local:9090".into());
        assert!(same_origin(&h, "POST"));
        h.insert("origin".into(), "http://other.invalid".into());
        assert!(!same_origin(&h, "POST"));
        assert!(!same_origin(&h, "GET"));
    }

    #[test]
    fn persist_random_token_and_refuse_empty_file() {
        let dir = std::env::temp_dir().join(format!("rustclash-auth-{}", rand::random::<u64>()));
        fs::create_dir(&dir).unwrap();
        let first = load_token(&dir, "").unwrap();
        assert_eq!(first.len(), 48);
        assert_eq!(first, load_token(&dir, "").unwrap());
        let path = dir.join("admin.token");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        fs::write(&path, "").unwrap();
        assert!(load_token(&dir, "").is_err());
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}

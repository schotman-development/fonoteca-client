//! What is made of what a person types while signing in.

use opensubsonic::Auth;

/// The address to try for what was typed; None when nothing was.
pub fn server_address(typed: &str) -> Option<String> {
    let typed = typed.trim().trim_end_matches('/');
    if typed.is_empty() {
        None
    } else if typed.contains("://") {
        Some(typed.to_owned())
    } else {
        Some(format!("https://{typed}"))
    }
}

/// True when what is sent to the address can be read on the way.
pub fn is_unencrypted(address: &str) -> bool {
    address.to_ascii_lowercase().starts_with("http://")
}

/// None while the key is empty.
pub fn api_key_auth(key: &str) -> Option<Auth> {
    let key = key.trim();
    (!key.is_empty()).then(|| Auth::ApiKey(key.to_owned()))
}

/// None while either box is empty. A password keeps its spaces.
pub fn password_auth(username: &str, password: &str) -> Option<Auth> {
    let username = username.trim();
    (!username.is_empty() && !password.is_empty()).then(|| Auth::Password {
        username: username.to_owned(),
        password: password.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_gets_encryption_unless_it_says_otherwise() {
        assert_eq!(server_address("  "), None);
        assert_eq!(
            server_address(" music.example.org/ ").as_deref(),
            Some("https://music.example.org")
        );
        assert_eq!(
            server_address("HTTP://nas:4533").as_deref(),
            Some("HTTP://nas:4533")
        );
        assert!(is_unencrypted("HTTP://nas:4533"));
        assert!(!is_unencrypted("https://music.example.org"));
    }

    #[test]
    fn a_sign_in_needs_every_box_filled() {
        assert!(api_key_auth("  ").is_none());
        assert!(matches!(api_key_auth(" key "), Some(Auth::ApiKey(key)) if key == "key"));
        assert!(password_auth("ann", "").is_none());
        assert!(password_auth(" ", "secret").is_none());
        assert!(matches!(
            password_auth(" ann ", " secret "),
            Some(Auth::Password { username, password }) if username == "ann" && password == " secret "
        ));
    }
}

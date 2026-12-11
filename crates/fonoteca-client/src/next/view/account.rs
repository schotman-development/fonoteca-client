//! What the account page says.

/// Up to two initials of a name, for the avatar.
pub fn initials(name: &str) -> String {
    name.split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| word.chars().next())
        .take(2)
        .flat_map(char::to_uppercase)
        .collect()
}

/// Each fact's name and value; a fact with nothing to say is left out.
pub fn facts(
    server_name: &str,
    server_address: &str,
    roles: &str,
    listenbrainz_user: Option<&str>,
) -> Vec<(&'static str, String)> {
    let server = if server_name.is_empty() {
        server_address.to_owned()
    } else {
        format!("{server_name} at {server_address}")
    };
    [
        ("Server", server),
        ("Roles", roles.to_owned()),
        (
            "ListenBrainz",
            listenbrainz_user.unwrap_or("Not connected").to_owned(),
        ),
    ]
    .into_iter()
    .filter(|(_, value)| !value.is_empty())
    .collect()
}

/// `frees` is what signing out gives back of the disk, empty when nothing is downloaded.
pub fn sign_out_label(frees: &str) -> String {
    if frees.is_empty() {
        "Sign out".to_owned()
    } else {
        format!("Sign out and free {frees}")
    }
}

/// What is wrong with a new password typed twice, and whether it can be taken.
pub fn password_check(new: &str, repeated: &str) -> (&'static str, bool) {
    // Said only once the second is as long as the first, not while it is being typed.
    let differ = new != repeated && repeated.chars().count() >= new.chars().count();
    let problem = if differ { "The passwords differ." } else { "" };
    (problem, !new.is_empty() && new == repeated)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_password_is_taken_once_both_are_the_same() {
        assert_eq!(password_check("", ""), ("", false));
        assert_eq!(password_check("secret", "sec"), ("", false));
        assert_eq!(
            password_check("secret", "secreT"),
            ("The passwords differ.", false)
        );
        assert_eq!(password_check("secret", "secret"), ("", true));
    }

    #[test]
    fn initials_and_facts_say_what_there_is() {
        assert_eq!(initials("chris"), "C");
        assert_eq!(initials("anna.de vries"), "AD");
        assert_eq!(initials(""), "");
        assert_eq!(
            facts("", "https://m.example", "", None),
            [
                ("Server", "https://m.example".to_owned()),
                ("ListenBrainz", "Not connected".to_owned())
            ]
        );
        assert_eq!(sign_out_label(""), "Sign out");
        assert_eq!(sign_out_label("9.0 MB"), "Sign out and free 9.0 MB");
    }
}

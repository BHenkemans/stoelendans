use argon2::{Argon2, PasswordHasher, password_hash::SaltString};
use stoelendans_backend::accounts::Accounts;

fn hash(password: &str) -> String {
    let salt = SaltString::from_b64("c29tZXNhbHRzb21lc2FsdA").unwrap();
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .unwrap()
        .to_string()
}

#[test]
fn only_the_right_name_and_password_get_in() {
    let file = format!("bartjan:{}\n\nluuk:{}\n", hash("one"), hash("two"));
    let accounts = Accounts::parse(&file).unwrap();
    assert_eq!(accounts.check("bartjan", "one").as_deref(), Some("bartjan"));
    assert_eq!(accounts.check("bartjan", "two"), None);
    // Unknown names are checked against someone's hash; that must not let them in.
    assert_eq!(accounts.check("nobody", "one"), None);
    assert_eq!(accounts.check("nobody", "two"), None);
}

#[test]
fn a_broken_file_is_refused() {
    for file in [
        "",
        "\n\n",
        "bartjan",
        "bartjan:secret",
        &format!("a b:{}", hash("x")),
        &format!("a:{0}\na:{0}", hash("x")),
    ] {
        assert!(Accounts::parse(file).is_err(), "{file:?}");
    }
}

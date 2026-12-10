use crate::request::{Auth, KeyPlace, OAuthGrant};
use crate::vars::{Resolved, Value};

/// Secret values of the tests, none of which may show in `Debug` output.
const SECRETS: [&str; 4] = [
    "hunter2-pass",
    "tok-4711-abc",
    "key-0815-xyz",
    "cs-9999-def",
];

fn clean(text: &str) {
    for secret in SECRETS {
        assert!(!text.contains(secret), "{secret} in {text}");
    }
}

#[test]
fn a_resolved_text_shows_no_secret_it_holds() {
    let resolved = Resolved {
        text: format!("Authorization: Bearer {} for {}", SECRETS[1], SECRETS[0]),
        secrets: vec![SECRETS[1].to_owned(), SECRETS[0].to_owned()],
    };
    for shown in [format!("{resolved:?}"), format!("{resolved:#?}")] {
        clean(&shown);
        assert!(
            shown.contains("Authorization: Bearer *** for ***"),
            "{shown}"
        );
        assert!(shown.contains("Resolved"), "{shown}");
    }
}

#[test]
fn a_secret_value_shows_no_text_and_a_plain_one_does() {
    let shown = format!("{:?}", Value::secret(SECRETS[2]));
    clean(&shown);
    assert!(shown.contains("secret: true"), "{shown}");
    assert!(format!("{:?}", Value::plain("https://example.test")).contains("example.test"));
}

#[test]
fn no_auth_shows_its_password_token_key_or_client_secret() {
    let auths = [
        Auth::Basic {
            username: "bob".into(),
            password: SECRETS[0].into(),
        },
        Auth::Digest {
            username: "bob".into(),
            password: SECRETS[0].into(),
        },
        Auth::Bearer {
            token: SECRETS[1].into(),
        },
        Auth::ApiKey {
            name: "X-Api-Key".into(),
            value: SECRETS[2].into(),
            place: KeyPlace::Header,
        },
        Auth::OAuth2 {
            grant: OAuthGrant::AuthorizationCode,
            token_url: "https://id.example.test/token".into(),
            auth_url: "https://id.example.test/auth".into(),
            client_id: "app".into(),
            client_secret: SECRETS[3].into(),
            scope: "read".into(),
            redirect_uri: "http://127.0.0.1/cb".into(),
        },
    ];
    for auth in &auths {
        for shown in [format!("{auth:?}"), format!("{auth:#?}")] {
            clean(&shown);
            assert!(shown.contains("***"), "{shown}");
        }
    }
    // What is no secret stays readable.
    let basic = format!("{:?}", auths[0]);
    assert!(
        basic.starts_with("Basic") && basic.contains("bob"),
        "{basic}"
    );
    let oauth = format!("{:?}", auths[4]);
    assert!(oauth.contains("client_id: \"app\"") && oauth.contains("id.example.test/token"));
    // An empty secret is shown empty, so a missing password is told from a set one.
    let empty = Auth::Basic {
        username: "bob".into(),
        password: String::new(),
    };
    assert!(format!("{empty:?}").contains("password: \"\""));
    assert_eq!(format!("{:?}", Auth::None), "None");
}

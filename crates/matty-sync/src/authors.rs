//! Who a post says it is from, when that is not simply the person it is
//! stored under: webhooks post as the person who made them, and AI agents
//! can post through someone.

use matty_api::models::Post;

fn text<'a>(post: &'a Post, key: &str) -> Option<&'a str> {
    let text = post.props.get(key)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

/// Whether an incoming webhook or a slash command's integration sent `post`:
/// `props.from_webhook` is `"true"`.
pub fn from_webhook(post: &Post) -> bool {
    text(post, "from_webhook") == Some("true")
}

/// The name a webhook or a slash command's integration posts under
/// (`override_username`), as the server keeps it only where it allows
/// integrations to choose one.
pub fn webhook_name(post: &Post) -> Option<&str> {
    from_webhook(post)
        .then(|| text(post, "override_username"))
        .flatten()
}

/// The web address of the icon a webhook posted with (`override_icon_url`),
/// when the server kept one.
pub fn webhook_icon(post: &Post) -> Option<&str> {
    from_webhook(post)
        .then(|| text(post, "override_icon_url"))
        .flatten()
        .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn post(props: serde_json::Value) -> Post {
        serde_json::from_value(json!({"id": "p", "user_id": "ada", "props": props})).unwrap()
    }

    #[test]
    fn only_a_webhook_chooses_its_name_and_icon() {
        let icon = "https://ci.example.com/bot.png";
        let hooked = post(json!({
            "from_webhook": "true", "override_username": " ci-bot ", "override_icon_url": icon
        }));
        assert!(from_webhook(&hooked));
        assert_eq!(webhook_name(&hooked), Some("ci-bot"));
        assert_eq!(webhook_icon(&hooked), Some(icon));

        let forged = post(json!({"override_username": "ci-bot", "override_icon_url": icon}));
        assert!(!from_webhook(&forged));
        assert_eq!((webhook_name(&forged), webhook_icon(&forged)), (None, None));

        // Neither blank nor away from the web.
        for icon in [" ", "file:///etc/hosts"] {
            let plain = post(json!({
                "from_webhook": "true", "override_username": " ", "override_icon_url": icon
            }));
            assert!(from_webhook(&plain));
            assert_eq!((webhook_name(&plain), webhook_icon(&plain)), (None, None));
        }
    }
}

//! Invites to a team: the links people paste, and the addresses they type.

/// What an invite link the user pasted names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InviteLink {
    /// An invite for this server: its `id`.
    Invite(String),
    /// A link to another server, by host.
    OtherServer(String),
    /// Not an invite link.
    Invalid,
}

/// Reads a pasted invite link, such as
/// `https://chat.example.com/signup_user_complete/?id=…`, against the
/// shown server's address. A bare invite id is taken as it is.
pub fn invite_link(text: &str, server: &str) -> InviteLink {
    let text = text.trim();
    let bare = |id: &str| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric());
    if bare(text) {
        return InviteLink::Invite(text.to_owned());
    }
    let Ok(link) = url::Url::parse(text) else {
        return InviteLink::Invalid;
    };
    let id = link.query_pairs().find(|(key, _)| key == "id");
    let Some((_, id)) = id.filter(|(_, id)| bare(id)) else {
        return InviteLink::Invalid;
    };
    let host = link.host_str().unwrap_or_default();
    let server = url::Url::parse(server).ok();
    match server.as_ref().and_then(url::Url::host_str) {
        Some(server) if !host.eq_ignore_ascii_case(server) => {
            InviteLink::OtherServer(host.to_owned())
        }
        _ => InviteLink::Invite(id.into_owned()),
    }
}

/// The addresses in a comma or space separated list that look like email
/// addresses.
pub fn email_list(text: &str) -> Vec<String> {
    text.split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .map(str::trim)
        .filter(|part| {
            part.split_once('@')
                .is_some_and(|(user, host)| !user.is_empty() && host.contains('.'))
        })
        .map(str::to_owned)
        .collect()
}

/// The link that lets anyone who has it join a team, from the team's
/// `invite_id`.
pub fn link_for(server: &str, invite_id: &str) -> String {
    let server = server.trim_end_matches('/');
    format!("{server}/signup_user_complete/?id={invite_id}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_invites_take_only_addresses() {
        assert_eq!(
            email_list("ada@example.com, sam@example.org;bad, @x.y lena@host"),
            ["ada@example.com", "sam@example.org"]
        );
    }

    #[test]
    fn invite_links_name_their_invite_on_this_server() {
        let server = "https://chat.example.com";
        assert_eq!(
            invite_link(
                "https://chat.example.com/signup_user_complete/?id=abc123XYZ",
                server
            ),
            InviteLink::Invite("abc123XYZ".into())
        );
        assert_eq!(
            invite_link("  abc123  ", server),
            InviteLink::Invite("abc123".into()),
            "a bare invite id works too"
        );
        assert_eq!(
            invite_link(
                "https://other.example.org/signup_user_complete/?id=abc",
                server
            ),
            InviteLink::OtherServer("other.example.org".into())
        );
        assert_eq!(
            invite_link("https://chat.example.com/town-square", server),
            InviteLink::Invalid
        );
        assert_eq!(invite_link("not a link", server), InviteLink::Invalid);
    }
}

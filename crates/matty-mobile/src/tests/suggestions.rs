//! Suggestions while typing, over the demo workspace: it has no server, so
//! what the phone knows is all there is.

use super::App;
use crate::api::actions;
use crate::api::rows::{ChannelKind, CoreEvent};
use crate::api::suggestions::{SuggestionMark, ask_before_sending, suggestions_for};

fn values(channel: &str, before: &str) -> Vec<String> {
    let found = suggestions_for(channel.to_owned(), String::new(), before.to_owned());
    assert!(!found.waiting, "there is no server to wait for");
    found.rows.into_iter().map(|row| row.value).collect()
}

#[test]
fn a_word_finds_people_channels_and_emoji() {
    let app = App::open();
    let (channels, messages) = app.until(|event| match event {
        CoreEvent::Home {
            sections, messages, ..
        } if !messages.is_empty() => {
            let channels = sections.into_iter().flat_map(|section| section.channels);
            Some((channels.collect::<Vec<_>>(), messages))
        }
        _ => None,
    });
    let channel = channels
        .iter()
        .find(|row| row.kind == ChannelKind::Public)
        .unwrap();
    let id = channel.id.as_str();
    actions::open_channel(channel.id.clone());
    app.until(|event| match event {
        CoreEvent::Channel {
            id: channel, posts, ..
        } if channel == id && !posts.is_empty() => Some(()),
        _ => None,
    });

    assert_eq!(values(id, "Hi @pri"), ["@priya"]);
    assert_eq!(values(id, "@chan"), ["@channel"]);
    assert!(values(id, "@").len() <= 8);
    assert!(values(id, "@").ends_with(&["@here".into(), "@channel".into(), "@all".into()]));
    assert!(values(id, "`@pri").is_empty());
    assert!(values(id, "pri").is_empty());

    let mine = values(id, "~");
    assert!(mine.iter().all(|value| value.starts_with('~')), "{mine:?}");
    assert!(!mine.is_empty());

    assert_eq!(values(id, ":tada"), ["🎉"]);
    assert!(values(id, ":t").is_empty());
    let found = suggestions_for(id.to_owned(), String::new(), "@pri".to_owned());
    assert!(matches!(found.rows[0].mark, SuggestionMark::Person { .. }));

    // A direct message has no channel to notify.
    assert!(!values(&messages[0].id, "@").contains(&"@here".to_owned()));
    assert_eq!(ask_before_sending(id.to_owned(), "@channel".into()), None);
}

//! What a search can be finished with, and how one in a channel begins.

use jiff::{Span, civil::Date};
use matty_sync::search_terms::{Naming, Typed, typed};

use super::{Session, State, lock};
use crate::api::search::SearchSuggestion;

/// At most this many show at once, as on the desktop.
const SUGGESTIONS: usize = 6;

impl Session {
    pub fn search_suggestions(&self, terms: &str, today: Option<Date>) -> Vec<SearchSuggestion> {
        let Some(typed) = typed(terms) else {
            return Vec::new();
        };
        let found = match (typed.naming, today) {
            (Naming::Person, _) => lock(&self.state).people_called(&typed),
            (Naming::Channel, _) => lock(&self.state).channels_called(&typed),
            (Naming::Day, Some(today)) => days_called(&typed, today),
            (Naming::Day, None) => Vec::new(),
        };
        let before = &terms[..terms.len() - last_word(terms).len()];
        found
            .into_iter()
            .take(SUGGESTIONS)
            .map(|(name, title, about, user_id)| SearchSuggestion {
                terms: format!("{before}{}{name} ", typed.term),
                title,
                about,
                user_id,
            })
            .collect()
    }

    pub fn search_in(&self, channel_id: &str) -> String {
        let state = lock(&self.state);
        if let Some(archived) = state.archived.get(channel_id) {
            return format!("in:{} ", archived.name);
        }
        match state.channel(channel_id) {
            Some(channel) if matches!(channel.kind.as_str(), "O" | "P") => {
                format!("in:{} ", channel.name)
            }
            Some(channel) => (channel.dm_user.as_ref())
                .map_or_else(String::new, |user| format!("in:@{} ", user.username)),
            None => String::new(),
        }
    }
}

/// What goes in the search, what it is called, more about it, and whose
/// picture goes with it.
type Named = (String, String, String, Option<String>);

impl State {
    fn people_called(&self, typed: &Typed<'_>) -> Vec<Named> {
        let mut people: Vec<Named> = self
            .users
            .values()
            .filter(|user| user.delete_at == 0)
            .map(|user| (user, self.names.of(user)))
            .filter(|(user, name)| typed.suggests(&user.username, name))
            .map(|(user, name)| {
                let about = format!("@{}", user.username);
                (user.username.clone(), name, about, Some(user.id.clone()))
            })
            .collect();
        people.sort();
        people
    }

    fn channels_called(&self, typed: &Typed<'_>) -> Vec<Named> {
        self.sidebars
            .get(&self.team)
            .into_iter()
            .flat_map(|sections| sections.iter())
            .flat_map(|section| &section.channels)
            .filter(|channel| matches!(channel.kind.as_str(), "O" | "P"))
            .filter(|channel| typed.suggests(&channel.name, &channel.display_name))
            .map(|channel| {
                let about = format!("~{}", channel.name);
                (
                    channel.name.clone(),
                    channel.display_name.clone(),
                    about,
                    None,
                )
            })
            .collect()
    }
}

/// Today and the six days before it, by name or by date.
fn days_called(typed: &Typed<'_>, today: Date) -> Vec<Named> {
    let name = typed.name.to_lowercase();
    (0..7)
        .filter_map(|back| {
            let day = today.checked_sub(Span::new().days(back)).ok()?;
            let title = match back {
                0 => "Today".to_owned(),
                1 => "Yesterday".to_owned(),
                _ => day.strftime("%A").to_string(),
            };
            let date = day.to_string();
            let offered = date != name
                && (date.starts_with(&name) || title.to_lowercase().starts_with(&name));
            offered.then(|| (date.clone(), title, date, None))
        })
        .collect()
}

fn last_word(terms: &str) -> &str {
    terms.rsplit(char::is_whitespace).next().unwrap_or(terms)
}

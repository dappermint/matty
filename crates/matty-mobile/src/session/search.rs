//! What a search can be finished with, and how one in a channel begins.

use std::collections::HashSet;
use std::sync::Arc;

use jiff::{Span, civil::Date};
use matty_api::models::{FileInfo, Post};
use matty_sync::Command;
use matty_sync::search_terms::{Naming, Typed, typed};

use super::{Session, State, lock};
use crate::api::search::SearchSuggestion;

/// What the user searches for and what came of it.
#[derive(Default)]
pub struct Found {
    pub terms: String,
    all_teams: bool,
    time_zone_offset: i32,
    /// The page on its way. An answer to anything else is left alone.
    asked: Option<u32>,
    pub posts: Vec<Post>,
    pub files: Arc<[FileInfo]>,
    /// How many pages came, and whether the next one exists or failed.
    pub pages: u32,
    pub more: bool,
    pub more_failed: bool,
    pub problem: Option<String>,
}

impl Found {
    /// Whether an answer is to the page on its way.
    pub fn awaits(&self, terms: &str, page: u32, all_teams: bool) -> bool {
        (self.asked, self.terms.as_str(), self.all_teams) == (Some(page), terms, all_teams)
    }

    /// Takes in the page on its way.
    pub fn take(&mut self, posts: &[Post], files: Arc<[FileInfo]>, more: bool) {
        // Only the first page has them.
        if self.asked.take() == Some(0) {
            self.files = files;
        }
        // New messages move others to later pages, so some can come twice.
        let known: HashSet<&str> = self.posts.iter().map(|post| post.id.as_str()).collect();
        let new: Vec<Post> = (posts.iter())
            .filter(|post| !known.contains(post.id.as_str()))
            .cloned()
            .collect();
        self.posts.extend(new);
        self.pages += 1;
        self.more = more;
        self.more_failed = false;
        self.problem = None;
    }

    /// Whether what failed was the page on its way. What came before stays.
    pub fn fail(&mut self, terms: &str, page: u32, all_teams: bool, why: String) -> bool {
        let awaited = self.awaits(terms, page, all_teams);
        if awaited {
            self.asked = None;
            if page == 0 {
                self.problem = Some(why);
            } else {
                self.more_failed = true;
            }
        }
        awaited
    }
}

/// At most this many show at once, as on the desktop.
const SUGGESTIONS: usize = 6;

impl Session {
    pub fn search(&self, terms: String, time_zone_offset: i32, all_teams: bool) {
        let mut state = lock(&self.state);
        state.found = Found {
            terms,
            time_zone_offset,
            all_teams,
            ..Found::default()
        };
        self.ask_page(&mut state);
    }

    pub fn search_more(&self) {
        let mut state = lock(&self.state);
        if state.found.more && state.found.asked.is_none() {
            self.ask_page(&mut state);
        }
    }

    fn ask_page(&self, state: &mut State) {
        let team_id = state.team.clone();
        let found = &mut state.found;
        found.asked = Some(found.pages);
        self.send(Command::Search {
            team_id,
            terms: found.terms.clone(),
            time_zone_offset: found.time_zone_offset,
            page: found.pages,
            all_teams: found.all_teams,
        });
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    fn asks(terms: &str) -> Found {
        Found {
            terms: terms.to_owned(),
            asked: Some(0),
            ..Found::default()
        }
    }

    fn posts(ids: &[&str]) -> Vec<Post> {
        (ids.iter())
            .map(|id| Post {
                id: (*id).to_owned(),
                ..Post::default()
            })
            .collect()
    }

    #[test]
    fn a_later_page_that_fails_leaves_the_results() {
        let mut found = asks("lunch");
        found.take(&posts(&["a", "b"]), Arc::default(), true);
        found.asked = Some(1);
        assert!(found.fail("lunch", 1, false, "Busy.".into()));
        assert_eq!((found.posts.len(), found.pages), (2, 1));
        assert!(found.more && found.more_failed && found.problem.is_none());

        found.asked = Some(1);
        found.take(&posts(&["b", "c"]), Arc::default(), false);
        assert_eq!((found.posts.len(), found.pages), (3, 2));
        assert!(!found.more && !found.more_failed);
    }

    #[test]
    fn an_older_search_changes_nothing() {
        let mut found = asks("dinner");
        assert!(!found.fail("lunch", 0, false, "Busy.".into()));
        assert!(!found.fail("dinner", 0, true, "Busy.".into()), "all teams");
        assert!(!found.awaits("lunch", 0, false));
        assert!(found.problem.is_none());

        assert!(found.fail("dinner", 0, false, "Busy.".into()));
        assert_eq!(found.problem.as_deref(), Some("Busy."));
        found.asked = Some(0);
        found.take(&posts(&["a"]), Arc::default(), false);
        assert!(found.problem.is_none());
        assert!(!found.awaits("dinner", 0, false), "it was answered");
    }
}

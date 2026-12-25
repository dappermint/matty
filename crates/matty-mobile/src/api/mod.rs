//! What Dart sees: signing in to an [`account`], [`actions`] it can call, what
//! the user can change about themselves ([`you`]), slash [`commands`],
//! [`suggestions`] while they type, what [`integrations`] ask, help with a
//! [`search`] and the [`rows`] it draws.

pub mod account;
pub mod actions;
pub mod commands;
pub mod integrations;
pub mod rows;
pub mod search;
pub mod suggestions;
pub mod you;

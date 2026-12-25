//! Throwaway measurements for the win hunt (transcript area).
#![allow(clippy::all, missing_docs, dead_code, unused)]
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{
    Entity, Focusable as _, ScrollDelta, ScrollEvent, TestAppContext, TestDispatcher,
    VisualTestContext, point, px, size,
};
use matty_api::models::{FileInfo, Post, Reaction, User};
use matty_sync::{ChangeSet, Connection};

use super::MainWindow;
use super::switch_tests::launch;
use crate::live::tests::{change, channel, section};

const START: i64 = 1_700_000_000_000;

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.
}

const BODIES: [&str; 6] = [
    "Morning! The deploy finished, **all green** on staging. See [the run](https://ci.example.com/runs/4821) for details.",
    "I think we should wait for @cy before merging, since the change touches `crates/api/src/lib.rs` and a couple of other files that they know best.",
    "- first, the schema\n- then the backfill\n- then flip the flag\n\nAnyone against? :eyes:",
    "ok",
    "> we need the numbers by Friday\n\nWorking on it. The p99 went from 380 ms to 95 ms after the index landed, which is about what we expected from the prototype.",
    "```rust\nfn main() {\n    let x = compute(42);\n    println!(\"{x}\");\n}\n```\nthis is what I ran",
];

fn user(id: &str) -> User {
    User {
        id: id.into(),
        username: id.into(),
        first_name: format!("F{id}"),
        last_name: "Last".into(),
        ..Default::default()
    }
}
fn people(n: usize) -> Vec<User> {
    (0..n).map(|i| user(&format!("user{i}"))).collect()
}

fn post(id: usize) -> Post {
    Post {
        id: format!("post{id:022}"),
        channel_id: "town".into(),
        user_id: format!("user{}", (id / 3) % 20),
        message: BODIES[id % 6].into(),
        create_at: START + id as i64 * 60_000,
        ..Default::default()
    }
}
fn reaction(p: &Post, u: &str, e: &str) -> Reaction {
    Reaction {
        user_id: u.into(),
        post_id: p.id.clone(),
        emoji_name: e.into(),
        create_at: START,
        ..Default::default()
    }
}

pub(crate) fn real_text() -> TestAppContext {
    TestAppContext::build_with_text_system(
        TestDispatcher::new(0),
        None,
        Arc::new(gpui_renderer_wgpu::CosmicTextSystem::new("IBM Plex Sans")),
    )
}

struct S<'a> {
    view: Entity<MainWindow>,
    sender: async_channel::Sender<ChangeSet>,
    cx: &'a mut VisualTestContext,
}

impl<'a> S<'a> {
    fn new(cx: &'a mut TestAppContext, users: usize) -> Self {
        cx.update(|cx| cx.set_nested_view_caching(true));
        let (view, sender, cx) = launch(cx);
        cx.update(|_, cx| {
            let scrollbar = &mut gpui_kit::base::Theme::global_mut(cx).scrollbar;
            *scrollbar = scrollbar
                .clone()
                .with_motion(scrollbar.motion().with_idle(Duration::ZERO));
        });
        cx.simulate_resize(size(px(1500.), px(900.)));
        let mut s = Self { view, sender, cx };
        let mut us = people(users);
        us.push(user("me"));
        let chans: Vec<_> = (0..30)
            .map(|i| match i {
                0 => channel("town", "O", 0, 0),
                1 => channel("general", "O", 0, 0),
                _ => channel(&format!("c{i}"), "O", 0, 0),
            })
            .collect();
        s.send([
            ChangeSet::Connection(Connection::Loaded),
            change::users(us),
            change::sidebar("t1", [section("c1", chans)]),
            change::unreads(&["t1"]),
        ]);
        s.settle();
        s
    }
    fn send(&mut self, c: impl IntoIterator<Item = ChangeSet>) -> Duration {
        let t = Instant::now();
        for c in c {
            self.sender.try_send(c).unwrap();
        }
        self.cx.run_until_parked();
        t.elapsed()
    }
    fn settle(&mut self) {
        self.cx.run_until_parked();
        self.cx.executor().advance_clock(Duration::from_secs(8));
        self.cx.run_until_parked();
        self.cx.update(|w, cx| w.draw(cx).clear(cx));
        self.cx.run_until_parked();
    }
    fn posts(&self, p: &[Post]) -> ChangeSet {
        change::posts("town", p.to_vec())
    }
    fn show(&mut self, id: &'static str) -> Duration {
        let t = Instant::now();
        self.view
            .update_in(self.cx, |this, w, cx| this.show_channel(id.into(), w, cx));
        self.cx.run_until_parked();
        t.elapsed()
    }
    fn history(&mut self) {
        self.send([ChangeSet::History {
            channel_id: "town".into(),
            at_start: false,
            at_end: true,
            failed: false,
        }]);
    }
    /// Splits one change into live diff+view apply, and the frame after.
    fn split(&mut self, c: ChangeSet) -> (f64, f64) {
        let t = Instant::now();
        self.view
            .update_in(self.cx, |this, w, cx| this.apply(&c, w, cx));
        let a = ms(t.elapsed());
        (a, 0.)
    }
    fn draw(&mut self) -> f64 {
        let t = Instant::now();
        self.cx.update(|w, cx| w.draw(cx).clear(cx));
        ms(t.elapsed())
    }
}

fn min(v: &[f64]) -> f64 {
    v.iter().cloned().fold(f64::MAX, f64::min)
}
fn med(v: &[f64]) -> f64 {
    let mut v = v.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

const SIZES: [usize; 6] = [20, 60, 200, 600, 1000, 10000];

/// Live's own work for one change with N posts loaded, no window.
#[test]
fn hunt_live() {
    let mut cx = real_text();
    let mut s = S::new(&mut cx, 20);
    println!(
        "N | new post | reaction | edit | older page | same snapshot  (ms, window.apply: live diff + view update; then +frame)"
    );
    for n in SIZES {
        s.show("general");
        s.settle();
        s.show("town");
        let mut posts: Vec<Post> = (1000..1000 + n).map(post).collect();
        let c = s.posts(&posts);
        s.send([c]);
        s.history();
        s.settle();
        let mut cols: Vec<(Vec<f64>, Vec<f64>)> = vec![Default::default(); 5];
        let reps = if n >= 1000 { 5 } else { 15 };
        for r in 0..reps {
            let mut run = |s: &mut S, col: usize, posts: &[Post]| {
                let c = s.posts(posts);
                let t = Instant::now();
                s.view.update_in(s.cx, |this, w, cx| this.apply(&c, w, cx));
                let a = ms(t.elapsed());
                s.cx.run_until_parked();
                cols[col].0.push(a);
                cols[col].1.push(ms(t.elapsed()));
                s.settle();
            };
            let next = posts.len() + 1000;
            posts.push(post(next));
            run(&mut s, 0, &posts);
            let at = posts.len() - 3;
            let re = reaction(&posts[at], &format!("user{r}"), "tada");
            posts[at].metadata.reactions.push(re);
            run(&mut s, 1, &posts);
            posts[at].message.push_str(" edited");
            posts[at].edit_at = START;
            run(&mut s, 2, &posts);
            run(&mut s, 4, &posts);
        }
        for r in 0..3 {
            let first: usize = 1000 - 60 * (r + 1);
            let mut older: Vec<Post> = (first..first + 60).map(post).collect();
            older.extend(posts.iter().cloned());
            posts = older;
            let c = s.posts(&posts);
            let t = Instant::now();
            s.view.update_in(s.cx, |this, w, cx| this.apply(&c, w, cx));
            let a = ms(t.elapsed());
            s.cx.run_until_parked();
            cols[3].0.push(a);
            cols[3].1.push(ms(t.elapsed()));
            s.settle();
        }
        print!("{n}");
        for i in [0, 1, 2, 3, 4] {
            print!(" | {:.2} / {:.2}", med(&cols[i].0), med(&cols[i].1));
        }
        println!();
    }
}

/// Opening: first and from memory.
#[test]
fn hunt_open() {
    let mut cx = real_text();
    let mut s = S::new(&mut cx, 20);
    println!("N | first open (show + posts + frame) | cached reopen | frame alone");
    for n in SIZES {
        let (mut a, mut b, mut f) = (vec![], vec![], vec![]);
        for r in 0..5 {
            let posts: Vec<Post> = (r * 20000..r * 20000 + n).map(post).collect();
            let c = s.posts(&posts);
            s.show("general");
            let g = change::posts("general", Vec::<Post>::new());
            s.send([g]);
            s.settle();
            let t = Instant::now();
            s.show("town");
            s.send([c.clone()]);
            a.push(ms(t.elapsed()));
            s.settle();
            s.show("general");
            s.settle();
            let t = Instant::now();
            s.show("town");
            s.send([c.clone()]);
            b.push(ms(t.elapsed()));
            s.settle();
            f.push(s.draw());
        }
        println!(
            "{n} | {:.1} (first ever {:.1}) | {:.1} | {:.2}",
            med(&a),
            a[0],
            med(&b),
            med(&f)
        );
    }
}

fn join(id: usize) -> Post {
    let mut p = Post {
        id: format!("join{id:022}"),
        channel_id: "town".into(),
        user_id: format!("user{id}"),
        kind: "system_join_channel".into(),
        message: "x joined".into(),
        create_at: START + id as i64 * 1000,
        ..Default::default()
    };
    p.props
        .insert("username".into(), format!("user{id}").into());
    p
}

/// A run of joins on one day.
#[test]
fn hunt_joins() {
    let mut cx = real_text();
    let mut s = S::new(&mut cx, 3000);
    println!("joins loaded | one new join (apply ms / + frame) ");
    for n in [20usize, 60, 100, 200, 400, 600, 1200] {
        s.show("general");
        s.settle();
        s.show("town");
        let mut posts: Vec<Post> = (0..n).map(join).collect();
        let c = s.posts(&posts);
        let open = ms(s.send([c]));
        s.settle();
        let mut v = vec![];
        let mut w = vec![];
        for r in 0..3 {
            posts.push(join(n + r));
            posts.remove(0);
            let c = s.posts(&posts);
            let t = Instant::now();
            s.view.update_in(s.cx, |this, w, cx| this.apply(&c, w, cx));
            v.push(ms(t.elapsed()));
            s.cx.run_until_parked();
            w.push(ms(t.elapsed()));
            s.settle();
        }
        println!("{n} | open {open:.1} | {:.2} / {:.2}", med(&v), med(&w));
    }
}

/// Images landing one by one, each its own change.
#[test]
fn hunt_images() {
    let mut cx = real_text();
    let mut s = S::new(&mut cx, 20);
    let mut png = Vec::new();
    image::DynamicImage::new_rgb8(2, 2)
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    println!(
        "posts | images | all landed: apply total ms | apply+frames total ms (one wake each) | one batch"
    );
    for (n, every) in [(60usize, 6usize), (60, 1), (200, 1), (600, 6), (600, 1)] {
        for batch in [false, true] {
            s.show("general");
            s.settle();
            s.show("town");
            let tag = format!("{n}x{every}x{batch}");
            let posts: Vec<Post> = (0..n)
                .map(|i| {
                    let mut p = post(i);
                    if i % every == 0 {
                        p.metadata.files = vec![FileInfo {
                            id: format!("{tag}-{i}"),
                            name: "shot.png".into(),
                            extension: "png".into(),
                            mime_type: "image/png".into(),
                            width: 800,
                            height: 600,
                            has_preview_image: true,
                            ..Default::default()
                        }];
                    }
                    p
                })
                .collect();
            let c = s.posts(&posts);
            s.send([c]);
            s.settle();
            let mut apply = 0.;
            let t0 = Instant::now();
            let mut count = 0;
            let changes: Vec<ChangeSet> = (0..n)
                .filter(|i| i % every == 0)
                .map(|i| ChangeSet::Image {
                    file_id: format!("{tag}-{i}"),
                    size: matty_sync::ImageSize::Preview,
                    bytes: Arc::from(png.clone()),
                    content_type: "image/png".into(),
                })
                .collect();
            if batch {
                count = changes.len();
                let d = s.send(changes);
                println!("{n} | {count} | one batch {:.1}", ms(d));
            } else {
                for c in changes {
                    count += 1;
                    let t = Instant::now();
                    s.view.update_in(s.cx, |this, w, cx| this.apply(&c, w, cx));
                    apply += ms(t.elapsed());
                    s.cx.run_until_parked();
                }
                println!("{n} | {count} | {apply:.1} | {:.1}", ms(t0.elapsed()));
            }
            s.settle();
        }
    }
}

/// A channel whose member list is loaded.
#[test]
fn hunt_members() {
    let mut cx = real_text();
    let mut s = S::new(&mut cx, 10_000);
    println!("members loaded | one new post apply / +frame | presence of one member");
    for m in [0usize, 200, 1000, 5000, 10_000] {
        s.show("general");
        s.settle();
        s.show("town");
        let mut posts: Vec<Post> = (0..200).map(post).collect();
        let c = s.posts(&posts);
        s.send([c]);
        s.settle();
        if m > 0 {
            let t = Instant::now();
            s.send([ChangeSet::ChannelMembers {
                channel_id: "town".into(),
                users: Arc::from(people(m)),
                admins: Arc::from(vec!["user1".to_string()]),
            }]);
            print!("(list landed {:.1}) ", ms(t.elapsed()));
            s.settle();
        }
        let (mut v, mut w, mut p) = (vec![], vec![], vec![]);
        for r in 0..5 {
            posts.push(post(200 + r));
            let c = s.posts(&posts);
            let t = Instant::now();
            s.view.update_in(s.cx, |this, w, cx| this.apply(&c, w, cx));
            v.push(ms(t.elapsed()));
            s.cx.run_until_parked();
            w.push(ms(t.elapsed()));
            s.settle();
            let c = change::presence([crate::live::tests::status(
                "user3",
                if r % 2 == 0 { "online" } else { "away" },
            )]);
            let d = s.send([c]);
            p.push(ms(d));
            s.settle();
        }
        println!("{m} | {:.2} / {:.2} | {:.2}", med(&v), med(&w), med(&p));
    }
}

fn type_keys(s: &mut S, draft: &str) -> (f64, f64, f64) {
    let composer = s.view.update(s.cx, |this, cx| {
        this.channel.read(cx).composer_for_tests().clone()
    });
    s.cx.update(|w, cx| {
        let input = composer.read(cx).input().clone();
        input.read(cx).focus_handle(cx).focus(w, cx);
        composer.update(cx, |c, cx| {
            let end = c.value(cx).len();
            c.set_selection(0..end, cx);
            c.insert("", w, cx);
        });
    });
    s.cx.run_until_parked();
    let t = Instant::now();
    s.cx.update(|w, cx| composer.update(cx, |c, cx| c.insert(draft, w, cx)));
    s.cx.run_until_parked();
    let paste = ms(t.elapsed());
    s.settle();
    let mut v = vec![];
    for i in 0..21 {
        let t = Instant::now();
        s.cx.simulate_input(if i % 5 == 4 { " " } else { "a" });
        s.cx.run_until_parked();
        v.push(ms(t.elapsed()));
        if i % 7 == 6 {
            s.settle();
        }
    }
    (paste, med(&v), v.iter().cloned().fold(0., f64::max))
}

#[test]
fn hunt_keys() {
    let mut cx = real_text();
    let mut s = S::new(&mut cx, 20);
    println!("posts | draft | paste ms | key ms (median) | max");
    for n in [60usize, 600] {
        s.show("general");
        s.settle();
        s.show("town");
        let posts: Vec<Post> = (0..n).map(post).collect();
        let c = s.posts(&posts);
        s.send([c]);
        s.settle();
        for (name, draft) in drafts() {
            let (p, m, x) = type_keys(&mut s, &draft);
            println!("{n} | {name} {} | {p:.1} | {m:.2} | {x:.2}", draft.len());
        }
    }
}

fn drafts() -> Vec<(&'static str, String)> {
    let prose = |n: usize| {
        let w = "The quick brown fox jumps over the lazy dog and then some more words follow. ";
        let mut s = String::new();
        while s.len() < n {
            s.push_str(w);
            if s.len() % 5 == 0 {
                s.push_str("\n\n");
            }
        }
        s.truncate(n);
        s
    };
    let line = |n: usize| "word ".repeat(n / 5);
    let code = |n: usize| {
        let mut s = String::from("```rust\n");
        let mut i = 0;
        while s.len() < n {
            s.push_str(&format!("    let value_{i} = compute({i}); // note\n"));
            i += 1;
        }
        s.push_str("```\n");
        s
    };
    vec![
        ("empty", String::new()),
        ("prose", prose(2000)),
        ("prose", prose(8000)),
        ("prose", prose(16000)),
        ("one line", line(2000)),
        ("one line", line(8000)),
        ("one line", line(16000)),
        ("code", code(2000)),
        ("code", code(16000)),
        ("prose", prose(64000)),
    ]
}

fn huge() -> Vec<(&'static str, Post)> {
    let mk = |i: usize, m: String| Post {
        message: m,
        ..post(i)
    };
    let mut words = String::new();
    while words.len() < 16000 {
        words.push_str("Some words, *emphasis* and `code` in a long message with [links](https://example.com/a). ");
    }
    let mut paras = String::new();
    while paras.len() < 16000 {
        paras.push_str("A paragraph with *emphasis* and `code`, not that long.\n\n");
    }
    let table = |rows: usize, cols: usize| {
        let mut t = String::new();
        for r in 0..=rows {
            if r == 1 {
                t.push_str(&"|---".repeat(cols));
                t.push_str("|\n");
            }
            for c in 0..cols {
                t.push_str(&format!("| r{r}c{c} "));
            }
            t.push_str("|\n");
        }
        t
    };
    let code = |n: usize, lang: &str| {
        let mut s = format!("```{lang}\n");
        for i in 0..n {
            s.push_str(&format!("let v{i} = f({i});\n"));
        }
        s.push_str("```");
        s
    };
    let mut react = mk(6, "react".into());
    for i in 0..100 {
        let r = reaction(&react, &format!("user{}", i % 20), crate_emoji(i));
        react.metadata.reactions.push(r);
    }
    let mut react1 = mk(7, "react one".into());
    for i in 0..1000 {
        let r = reaction(&react1, &format!("user{i}"), "tada");
        react1.metadata.reactions.push(r);
    }
    vec![
        ("short", mk(0, "ok".into())),
        ("16k one paragraph", mk(1, words)),
        ("16k paragraphs", mk(2, paras)),
        ("table 100x5", mk(3, table(100, 5))),
        ("table 400x5", mk(4, table(400, 5))),
        ("code 200 rust", mk(5, code(200, "rust"))),
        ("code 2000 rust", mk(5, code(2000, "rust"))),
        ("code 2000 plain", mk(5, code(2000, ""))),
        ("100 reactions", react),
        ("1000x one reaction", react1),
        ("nested quotes", mk(8, format!("{} deep", ">".repeat(200)))),
        ("emphasis bomb", mk(9, "*a **b ".repeat(1000))),
        ("brackets bomb", mk(10, "[".repeat(8000))),
        ("2000 urls", mk(11, "https://a.io/x ".repeat(1000))),
        ("2000 mentions", mk(12, "@user1 ".repeat(2000))),
        ("2000 emoji", mk(13, ":smile: ".repeat(2000))),
    ]
}
fn crate_emoji(i: usize) -> &'static str {
    const E: [&str; 20] = [
        "tada", "smile", "eyes", "heart", "rocket", "fire", "wave", "ok_hand", "clap", "pray",
        "thinking", "joy", "sob", "rage", "100", "star", "zap", "bug", "bulb", "bell",
    ];
    // 100 chips need 100 names; repeat with custom names.
    if i < 20 {
        E[i]
    } else {
        Box::leak(format!("custom{i}").into_boxed_str())
    }
}

/// Very long messages: open, steady redraw, scroll frame, one event beside it.
#[test]
fn hunt_long() {
    let mut cx = real_text();
    let mut s = S::new(&mut cx, 1000);
    println!(
        "message | open (live+first frame) ms | settled redraw ms | scroll frame ms | event (new post) ms"
    );
    for (name, big) in huge() {
        s.show("general");
        s.settle();
        s.show("town");
        let mut posts: Vec<Post> = (0..20)
            .map(|i| Post {
                message: "ok".into(),
                id: format!("{name}-{i}"),
                create_at: START - 100_000 + i as i64,
                ..post(i)
            })
            .collect();
        posts.push(Post {
            id: format!("big-{name}"),
            create_at: START,
            ..big
        });
        let c = s.posts(&posts);
        let open = ms(s.send([c]));
        s.settle();
        let red: Vec<f64> = (0..7)
            .map(|_| {
                s.view.update_in(s.cx, |this, _, cx| {
                    this.channel.update(cx, |c, cx| c.redraw_for_hunt(cx));
                });
                let t = Instant::now();
                s.cx.run_until_parked();
                ms(t.elapsed())
            })
            .collect();
        let mut sc = vec![];
        for i in 0..14 {
            let t = Instant::now();
            s.cx.simulate_event(ScrollEvent {
                position: point(px(800.), px(400.)),
                delta: ScrollDelta::Pixels(point(px(0.), px(if i < 7 { 40. } else { -40. }))),
                ..Default::default()
            });
            s.cx.run_until_parked();
            sc.push(ms(t.elapsed()));
        }
        s.settle();
        let mut ev = vec![];
        for i in 0..5 {
            posts.push(Post {
                message: "ok".into(),
                id: format!("{name}-n{i}"),
                create_at: START + 10 + i,
                ..post(1)
            });
            let c = s.posts(&posts);
            ev.push(ms(s.send([c])));
            s.settle();
        }
        println!(
            "{name} | {open:.1} | {:.2} | {:.2} (max {:.2}) | {:.2}",
            med(&red),
            med(&sc),
            sc.iter().cloned().fold(0., f64::max),
            med(&ev)
        );
    }
}

/// A thread beside the channel.
#[test]
fn hunt_thread() {
    let mut cx = real_text();
    let mut s = S::new(&mut cx, 1000);
    println!("replies | open ms | new reply: apply / +frame ms | scroll frame");
    for n in [5usize, 50, 100, 500, 1000, 5000] {
        s.show("general");
        s.settle();
        s.show("town");
        let root = Post {
            id: format!("root{n}"),
            reply_count: n as i64,
            ..post(0)
        };
        let posts = vec![root.clone()];
        let c = s.posts(&posts);
        s.send([c]);
        s.settle();
        let id = root.id.clone();
        s.view
            .update_in(s.cx, |this, _, cx| this.open_thread(id.clone().into(), cx));
        s.cx.run_until_parked();
        let mut t: Vec<Post> = vec![root.clone()];
        t.extend((1..=n).map(|i| Post {
            root_id: root.id.clone(),
            id: format!("r{n}-{i}"),
            ..post(i)
        }));
        let open = ms(s.send([change::thread(root.id.clone(), t.clone())]));
        s.settle();
        let (mut a, mut b) = (vec![], vec![]);
        for i in 0..7 {
            t.push(Post {
                root_id: root.id.clone(),
                id: format!("r{n}-new{i}"),
                ..post(n + 1 + i)
            });
            let c = change::thread(root.id.clone(), t.clone());
            let at = Instant::now();
            s.view.update_in(s.cx, |this, w, cx| this.apply(&c, w, cx));
            a.push(ms(at.elapsed()));
            s.cx.run_until_parked();
            b.push(ms(at.elapsed()));
            s.settle();
        }
        let mut sc = vec![];
        for i in 0..10 {
            let at = Instant::now();
            s.cx.simulate_event(ScrollEvent {
                position: point(px(1350.), px(400.)),
                delta: ScrollDelta::Pixels(point(px(0.), px(if i < 5 { 60. } else { -60. }))),
                ..Default::default()
            });
            s.cx.run_until_parked();
            sc.push(ms(at.elapsed()));
        }
        println!(
            "{n} | {open:.1} | {:.2} / {:.2} | {:.2}",
            med(&a),
            med(&b),
            med(&sc)
        );
        s.settle();
    }
}

fn table(rows: usize, cols: usize, kind: usize) -> String {
    let mut t = String::new();
    for r in 0..=rows {
        if r == 1 {
            t.push_str(&"|---".repeat(cols));
            t.push_str("|\n");
        }
        for c in 0..cols {
            t.push_str(&match (kind, c) {
                (1, 0) => format!("| [run {r}](https://ci.example.com/{r}) "),
                (1, 1) => "| :white_check_mark: ".to_string(),
                _ => format!("| r{r}c{c} "),
            });
        }
        t.push_str("|\n");
    }
    t
}

#[test]
fn hunt_tables() {
    let mut cx = real_text();
    let mut s = S::new(&mut cx, 20);
    println!("message | chars | open ms | reopen ms | scroll frame ms median (max) | event ms");
    let case = |rows, cols, n, kind| {
        (
            format!(
                "{n} x table {rows}x{cols}{}",
                if kind == 1 { " links+emoji" } else { "" }
            ),
            n,
            table(rows, cols, kind),
        )
    };
    for (name, n, body) in [
        ("no table".to_string(), 1, "ok".to_string()),
        case(10, 4, 1, 0),
        case(20, 5, 1, 0),
        case(20, 5, 3, 0),
        case(20, 5, 1, 1),
        case(50, 5, 1, 0),
        case(100, 5, 1, 0),
        case(100, 5, 1, 1),
        case(200, 5, 1, 0),
        case(400, 5, 1, 0),
    ] {
        s.show("general");
        s.settle();
        s.show("town");
        let mut posts: Vec<Post> = (0..20)
            .map(|i| Post {
                message: "ok".into(),
                id: format!("{name}-{i}"),
                create_at: START - 100_000 + i as i64,
                ..post(i)
            })
            .collect();
        for k in 0..n {
            posts.push(Post {
                id: format!("big-{name}-{k}"),
                create_at: START + k as i64,
                message: body.clone(),
                ..post(1)
            });
        }
        let c = s.posts(&posts);
        let open = ms(s.send([c.clone()]));
        s.settle();
        s.show("general");
        s.settle();
        let t = Instant::now();
        s.show("town");
        s.send([c]);
        let reopen = ms(t.elapsed());
        s.settle();
        let mut sc = vec![];
        for i in 0..20 {
            let t = Instant::now();
            s.cx.simulate_event(ScrollEvent {
                position: point(px(800.), px(400.)),
                delta: ScrollDelta::Pixels(point(px(0.), px(if i < 10 { 20. } else { -20. }))),
                ..Default::default()
            });
            s.cx.run_until_parked();
            sc.push(ms(t.elapsed()));
        }
        s.settle();
        let mut ev = vec![];
        for i in 0..5 {
            posts.push(Post {
                message: "ok".into(),
                id: format!("{name}-n{i}"),
                create_at: START + 10 + i,
                ..post(1)
            });
            let c = s.posts(&posts);
            ev.push(ms(s.send([c])));
            s.settle();
        }
        println!(
            "{name} | {} | {open:.1} | {reopen:.1} | {:.2} ({:.2}) | {:.2}",
            body.len(),
            med(&sc),
            sc.iter().cloned().fold(0., f64::max),
            med(&ev)
        );
    }
}

/// Code blocks: opened, and opened again. HUNT_HL=1 logs the highlighter.
#[test]
fn hunt_code() {
    let mut cx = real_text();
    let mut s = S::new(&mut cx, 20);
    let rust = |n: usize| {
        (0..n)
            .map(|i| format!("let value{i} = compute({i}, \"text\"); // note\n"))
            .collect::<String>()
    };
    let json = |n: usize| {
        (0..n)
            .map(|i| format!("  \"key{i}\": {{ \"a\": {i}, \"b\": [1, 2, \"x\"] }},\n"))
            .collect::<String>()
    };
    let sh = |n: usize| {
        (0..n)
            .map(|i| format!("curl -s https://example.com/{i} | grep \"x\" > out{i}.txt\n"))
            .collect::<String>()
    };
    println!("code | bytes | open ms | reopen ms");
    for (lang, name, code) in [
        ("rust", "first ever, 1 line rust", rust(1)),
        ("rust", "10 rust", rust(10)),
        ("rust", "50 rust", rust(50)),
        ("rust", "350 rust", rust(350)),
        ("json", "10 json", json(10)),
        ("json", "350 json", json(350)),
        ("bash", "10 bash", sh(10)),
        ("bash", "300 bash", sh(300)),
        ("", "350 plain", rust(350)),
    ] {
        s.show("general");
        s.settle();
        s.show("town");
        let mut posts: Vec<Post> = (0..20)
            .map(|i| Post {
                message: "ok".into(),
                id: format!("{name}-{i}"),
                create_at: START - 100_000 + i as i64,
                ..post(i)
            })
            .collect();
        posts.push(Post {
            id: format!("big-{name}"),
            create_at: START,
            message: format!("```{lang}\n{code}```"),
            ..post(1)
        });
        let c = s.posts(&posts);
        let open = ms(s.send([c.clone()]));
        s.settle();
        s.show("general");
        s.settle();
        let t = Instant::now();
        s.show("town");
        s.send([c]);
        let reopen = ms(t.elapsed());
        s.settle();
        println!("{name} | {} | {open:.1} | {reopen:.1}", code.len());
    }
}

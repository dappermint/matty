# Matty on phones

Status: **proposed**, waiting for sign-off. Written 21 December 2026 against
`master` at c2239311.

This is the decision record and plan for Matty on iPhone, and later on
Android. It replaces the "phone layout phase" that #1153 left open. The full
investigation (the code audit, the GPUI platform review, the options and how
they scored) is in the pull request that added this file.

## 1. Decision

Matty's phone apps get **native user interfaces over the shared Rust core**.
The iPhone app is SwiftUI, with UIKit where SwiftUI falls short. The Android
app comes after iPhone 1.0 and is Jetpack Compose. Both call the same Rust
code (`matty-api`, `matty-store`, `matty-sync`, `matty-markdown` and a new
`matty-model`) through one UniFFI facade, `matty-mobile`.

The GPUI phone layout (`scripts/ios-sim` and the `gpui_kit::is_mobile()`
branches) is **frozen**: it is kept but gets no further work. It is not
deleted. Whether it lives on as an iPad or hardware-keyboard build is decided
at App Store 1.0.

The desktop app does not change. It stays GPUI and gpuicn.

## 2. Why

### What the spike shows

On a phone the GPUI build mounts the desktop `MainWindow` and hides parts of
it. It does not look like a phone app because it is not one:

- All 28 `is_mobile()` branches in `crates/` remove a desktop feature. None
  adds a phone pattern.
- There is no navigation stack. The sidebar is a full-width drawer over a
  channel that stays mounted (`main_window/layout.rs:37-58`), and back is a
  two-level if/else.
- The back swipe acts only when the swipe finishes. It does not follow the
  finger or let you cancel (`touch.rs:59-89`).
- A long press becomes a synthetic right click (`touch.rs:16-56`), so every
  menu is a desktop popover. There is no action sheet and no haptic.
- Sizes are desktop sizes: 14 pt text, 28 pt rows, gpuicn buttons of at most
  36 pt against the 44 pt minimum on iOS and 48 dp on Android.
- Settings and other dialogs are desktop modals, not sheets.
- No notifications, badge or push; `on_app_lifecycle` is not subscribed; the
  keyboard is never dismissed.

The first six could be fixed with a dedicated phone root in GPUI. The rest
could not, because of the platform layer under it.

### What GPUI cannot give a phone app today

The GPUI iOS backend (`vendor/gpui/crates/gpui_platform_ios`) is
experimental, about two months old and about 3,900 lines:

- No accessibility tree, so VoiceOver sees one Metal view.
- No Dynamic Type, no system alerts, no photo picker, share sheet or haptics.
- Text editing is not the system's: no edit menu, selection handles,
  dictation or Writing Tools as users know them.
- It owns `UIApplication::main` (`application.rs:70`), so native screens
  cannot be mixed in beside it.
- **There is no Android backend.**

A phone app needs all of that. Building it ourselves means carrying a growing
set of patches on an unstable upstream, a VoiceOver adapter nobody else is
writing, and a whole Android backend.

### Why native is affordable

The parts worth sharing already stand apart. `matty-api`, `matty-store`,
`matty-sync` and `matty-markdown` (about 36,000 lines) do not depend on GPUI
and already build for wasm. The sync engine's boundary is two channels:
`SyncHandle::send(Command)` in, `subscribe() -> Receiver<ChangeSet>` out.
`spawn_demo` gives an offline demo.

### Options considered

Scores are 1 to 10, higher is better (for risk, higher is safer), averaged
over a product-design review and an engineering review.

| Option | Native feel | Time to a good app | Maintainability | Risk |
|---|---|---|---|---|
| A. Dedicated phone root in GPUI, gpuicn phone components, GPUI patches, later a GPUI Android backend | 5 | 3.5 | 3.5 | 3 |
| B. Native shells over the Rust core, staged product-first (**chosen**) | 9 | 7.5 | 6.5 | 7 |
| C. Native chrome, GPUI draws only the message list | not possible: GPUI owns the app delegate, and the list is where native scrolling and VoiceOver matter most |
| D. Capacitor or PWA around `matty-web` | the same GPUI canvas with worse input and no accessibility |
| E. Crux framework | take the pattern, not the framework: `matty-sync` already has its shape |

## 3. Architecture

```
apps/ios      SwiftUI, UIKit where needed     apps/android   Compose, Material 3 (after iOS 1.0)
     │  generated Swift bindings                   │  generated Kotlin bindings
     └───────────────┬─────────────────────────────┘
crates/matty-mobile   UniFFI facade "MobileCore": curated, versioned
crates/matty-model    new, no GPUI: Live, view models, intents, markdown → RichDoc
matty-sync · matty-store · matty-api · matty-markdown · matty-notify (policy)   unchanged
crates/matty-app      GPUI desktop; also depends on matty-model
```

### 3.1 `matty-model`

A new crate with no dependency on `gpui`, `gpui-kit` or `gpuicn`, shared by
desktop and phone.

- `Live` moves here (`live.rs`, with `live/extras.rs` and `live/teams.rs`).
  `live/popout.rs` stays in `matty-app`; pop-outs are desktop-only.
- So do `transcript.rs`, the clock, i18n, emoji data, the routing decision in
  `links`, and the value types: `Post`, `ChannelModel`, `ChannelRow`,
  `Category`, `Presence`, `ThreadModel`, `SearchModel`, `ThreadsModel`,
  `UserProfile`, drafts and scheduled posts.
- `SharedString` becomes `Arc<str>` behind a `Str` alias, converted at the
  desktop's view boundary.
- `Live` is not GPUI-free today. It caches decoded `gpui_kit::Image`s
  (`live.rs:269`, `:275`, `:293`, `:636`, `:639` and more), uses
  `gpui_kit::ImageFormat`, sets globals, and `share_pictures` takes an App
  (`live.rs:4169`). The caches become byte or path caches in the model, each
  shell decodes, and the desktop gets a thin adapter. This is why extraction
  is budgeted at 6 to 8 weeks.
- **Intents.** `main_window.rs` builds `matty_sync::Command` values inline in
  about 147 places (`SendPost` alone at five). These become plain functions
  such as `intents::send(&Model, channel, draft) -> Result<Command, UserError>`
  that desktop and phone both call, so the two cannot drift.

### 3.2 `matty-mobile`

- A curated API of about 40 to 60 methods, never the raw 158 `Command` and 91
  `ChangeSet` variants: accounts and sign-in, navigation, actions, lifecycle
  (`set_foreground`, `catch_up`, `memory_warning`), push registration, and
  `route(link)`.
- Output is a render-ready snapshot per screen (Home, DMs, Channel, Thread,
  Activity, Search, You, badge) through observer callbacks, with stable ids
  for diffable updates. Snapshots carry localized strings, formatted times,
  counts, avatar paths, grouping and **accessibility labels built in Rust**,
  so every platform's screen reader reads the same text.
- Markdown: `render(body, ctx) -> RichDoc`, every Mattermost pass in Rust,
  mapped to `AttributedString` in Swift and `AnnotatedString` in Kotlin.
- A `demo` feature wraps `spawn_demo(demo.sqlite)`. An `nse` feature is a small
  read-only build for the Notification Service Extension, size-checked in CI.
- Tokens go through an injected `SecretStore` (Keychain, Android Keystore).
- Colors come from Rust. Type and spacing follow each platform's own scale
  (Dynamic Type, the Material 3 type scale), not the desktop's.
- Changes to the facade are additive. It exposes `api_version()`.

### 3.3 iPhone app (`apps/ios`)

XcodeGen `project.yml`, iOS 17 or later.

- A `TabView` of four tabs, each with its own `NavigationStack`. The back
  swipe, large titles and tap-to-pop come with it.
- The message list is a `UICollectionView` (compositional layout, diffable
  data source, `UIHostingConfiguration` cells). Bottom anchoring, prepending
  older posts without a jump, and jumping to the first unread are not
  reliable in a SwiftUI `List`, and this screen has to be the best one.
- The composer is a growing `UITextView` on `keyboardLayoutGuide`, so
  dictation, QuickType, the edit menu, image paste and Writing Tools work.
- Long press on a post opens a sheet with a quick-react row and actions, with
  a haptic. SwiftUI's `.contextMenu` cannot hold the react row.
- Everything else is plain SwiftUI: `.swipeActions`, `.refreshable`,
  `.searchable`, `presentationDetents`, `PhotosPicker`,
  `ASWebAuthenticationSession`, `sensoryFeedback`, `ShareLink`, QuickLook.
- Targets: the app, `MattyNotificationService`, later `MattyShare`. The bundle
  id moves from `dev.karyalabs.matty.spike` to `dev.karyalabs.matty`.

### 3.4 Android (after iOS 1.0)

The same facade through cargo-ndk and UniFFI's Kotlin bindings. Compose
Material 3: a `NavigationBar`, a `NavHost` per tab, predictive back,
`LazyColumn(reverseLayout = true)`, `ModalBottomSheet`, `SwipeToDismissBox`,
the Photo Picker, Custom Tabs for SSO and FCM. A navigation rail and
list-detail layout from 600 dp. No GPUI Android backend is ever needed.

### 3.5 Rules for the phone code

These keep two or three UI codebases manageable for a small team.

- **Logic lives in Rust.** Swift and Kotlin hold layout, navigation state and
  platform APIs only. Any decision over domain data (unread, grouping,
  permissions, mention matching, formatting, sorting, routing) belongs in
  `matty-model` with a Rust test.
- **Facade first.** A feature is a facade method, a snapshot field and a
  snapshot test over `demo.sqlite`; then a day or two of UI on each platform.
- **One source of strings.** Fluent `.ftl`, generated into `.xcstrings` and
  `strings.xml`.
- **The gpuicn rule covers GPUI surfaces.** The phone apps use platform
  components (see `AGENTS.md`).
- CI regenerates the bindings and fails on drift. A parity matrix is
  generated from the UniFFI metadata.

## 4. The phone app

### 4.1 Navigation

Four tabs, each with its own stack. Tapping the active tab pops to its root,
then scrolls to the top.

1. **Home.** Large title with the team name, collapsing on scroll; a search
   field; sections for Unreads (optional), Favorites, custom categories,
   Channels and the top five DMs. The server and team avatar at the leading
   edge opens the **server switcher** sheet (servers with their teams, mention
   counts, Add server). It replaces the desktop's team rail.
2. **DMs.** iMessage-style rows of 72 pt: avatar, presence, a one-line preview
   and the time.
3. **Activity.** Filter chips: All, Mentions, Threads, Reactions, Saved,
   Drafts (with scheduled). The tab badge is mentions plus unread followed
   threads.
4. **You.** Avatar and status, quick Do Not Disturb durations, Saved, Drafts
   and scheduled, then settings as grouped lists pushed one section at a time,
   Servers, Sign out.

Search is not a fifth tab: the field on Home pushes Search (recent searches,
jump to a channel or person, then message search with from:, in:, date and
has:file chips).

Pushed screens: Channel → Thread → Profile, and Channel → Channel info →
Members, Pinned, Files, Bookmarks, Notification preferences.

Sheets: New message, Browse channels, Server switcher, Emoji, Attachments,
Post actions, Custom status, Edit, Forward, Schedule.

### 4.2 Interactions

- **Channel.** Opens at the first unread with a "New messages" divider and a
  "Jump to latest" pill. Tapping the title pushes Channel info; the only
  header button is search in the channel. Swiping a post replies in its
  thread (check on a device that it does not fight the back swipe). A long
  press opens the actions sheet: the react row, then Reply, Copy, Copy link,
  Save, Mark unread, Follow, Remind, Edit, Pin, Forward, and Delete last.
  Tapping an image opens a full-screen viewer. A 44 pt "N replies" footer
  pushes the thread.
- **Lists.** Swipe from the leading edge for read and unread, from the
  trailing edge for Mute and Favorite. Long press for an action sheet. Pull to
  refresh.
- **Composer.** A + button (Photos, Camera, Files, GIF, formatting, Schedule,
  Priority), a field that grows to six lines, emoji, and Send, shown only
  when there is text. Autocomplete for @, ~, / and : is a full-width list of
  44 pt rows.
- **Links and notifications** open a full stack (tab, channel, thread), so
  back goes to the channel. Reduce Motion swaps slides for crossfades.

### 4.3 Sizes

Platform text styles (iOS Body 17 pt, Material 3 bodyLarge 16 sp). Touch
targets of at least 44 pt or 48 dp. Channel rows 52 pt, DM rows 72 pt, sheet
actions 56 pt, margins 16 pt. Nothing shrinks below these on a narrow phone;
items move into a menu instead.

### 4.4 Scope

- **Not on phones:** split view, pop-outs, peek, history buttons, the
  formatting bar (it moves into +), shortcut hints (kept on iPad with a
  hardware keyboard), hover toolbars and tooltips, resizable columns, the tray.
- **Later:** the theme builder and custom fonts, admin and integration
  screens, the emoji manager, transcript export.
- **From the first release:** threads, reactions, files and images, drafts,
  scheduled posts, saved posts, status, Do Not Disturb, priority and
  acknowledgement, several servers, search, mark unread, per-channel
  notification preferences.

### 4.5 Acceptance walk

`docs/journeys/first-minutes-mobile.md` (to be written in week 2), run
touch-only on a device and as an XCUITest against the demo build in CI:
add a server; sign in with MFA and code autofill; the notification prompt;
Home; a back swipe that follows the finger and can be cancelled; swipe to
reply; long press to react; upload a photo; Activity; search to a DM; status
and Do Not Disturb; switch server; open a thread cold from a notification.
Every target is at least 44 pt and every screen has a way back by swipe and
by button.

## 5. Roadmap

For one Rust engineer and one Swift engineer, ±30%.

| Phase | Weeks | Scope | Done when |
|---|---|---|---|
| 0. Walking skeleton | 1-2 | This record. `matty-mobile` with `open_demo`, a Home snapshot built from `ChangeSet`s, and `send`. XCFramework build, XcodeGen project, four tabs, the demo channel list, a pushed channel and sending. macOS CI job. Apple team, bundle id and push decision started. | **Go or no-go** on a simulator or device video: the back swipe follows the finger and cancels, VoiceOver reads the channel rows, a native long-press menu, a sent message comes back through a `ChangeSet`. The owner judges whether it feels like an iPhone app. If not, stop. |
| 1. `matty-model` | 3-10, beside phase 2 | Move `Live` (without pop-outs), the value types, transcript, i18n, emoji. `Str = Arc<str>`. The image caches redesigned. Send, react, mark read and follow moved into intents. `RichDoc`. Snapshots built from `Live`. | `cargo tree -p matty-model` has no gpui, gpui-kit or gpuicn. It builds for iOS, the iOS simulator, Android and wasm. Desktop CI is green and the desktop first-minutes walk passes unchanged. |
| 2. iPhone alpha: read and reply | 3-8 | Sign-in (password, MFA, Keychain). Home, DMs, the channel list with `RichDoc`, Thread, the composer with autocomplete, the long-press sheet, reactions, photo picker, image viewer, pause and resume. Real bundle id and signing. | Internal TestFlight. Walk steps 1-9 pass touch-only on a device. VoiceOver reads a channel and sends a reply. 2,000 demo posts scroll without dropped frames on a ProMotion phone. Dictation, autocorrect, paste and selection work in the composer. |
| 3. iPhone beta | 9-15 | Activity, Search, the server switcher, badges across servers, You, settings, drafts and scheduled. SSO through `ASWebAuthenticationSession`. A push proxy with Karya Labs APNs credentials, the Notification Service Extension, deep links. The remaining intents. | External TestFlight. Walk steps 10-12 pass. Push arrives within 5 seconds. SSO works against SAML and OpenID Connect test servers. The desktop walk still passes. |
| 4. App Store 1.0 and iPad | 16-19 | The rest of the first-release list, a share extension, iPad `NavigationSplitView` with keyboard shortcuts, an accessibility audit (VoiceOver, Dynamic Type to the largest sizes, Reduce Motion, contrast), crash reporting, privacy manifest, store listing. Decide the GPUI phone build's fate. | App Store approval. Crash-free sessions at 99.5% or more. |
| 5. Android | 10-12 after 1.0 | Compose on the same facade, FCM through the same proxy. | Play internal track. The walk passes with TalkBack. The facade needed only additive changes. |

Expected: internal TestFlight around week 8, external beta around weeks 15 to
17, App Store 1.0 around weeks 19 to 23, then Android.

## 6. Decisions for the owner

1. **Accept this record**, including scoping the gpuicn rule to GPUI
   surfaces. Declining means option A: iPhone only for months, no VoiceOver
   without an adapter of our own, and a GPUI fork for push.
2. **Push.** Mattermost's hosted push service only serves the official apps.
   Matty needs its own `mattermost-push-proxy` with APNs and FCM credentials,
   and each server's admin has to set `PushNotificationServer` to it. Without
   it, mentions arrive late whatever the UI is. Options: run the proxy, ship
   early builds without push on servers Karya Labs controls, or fall back to
   background refresh.
3. **SSO.** `ASWebAuthenticationSession` with the desktop-token flow and a
   Matty callback scheme (`mattermost://` belongs to the official app, see
   PLAN.md §6.6), or Mattermost's mobile flow, which needs each server to list
   the scheme in `NativeAppSettings.AppCustomURLSchemes`.
4. **People.** The plan assumes a Swift engineer, and a Kotlin one for
   Android. Without them it slips, or stays iPhone-only for about a year.
5. **iPad.** A native split view at 1.0 (recommended), or the frozen GPUI
   build as a desktop-class iPad app.
6. **Tabs.** Four with search on Home (recommended), or five with a Search
   tab.

## 7. Risks

- **Several UI codebases.** Mitigated by the rules in §3.5, the generated
  parity matrix, and starting Android only after iPhone 1.0.
- **Extracting the model costs more than it looks.** Budgeted at 6 to 8
  weeks; it runs beside the alpha in small PRs with desktop CI green.
- **The facade grows without limit.** It is reviewed like a public API and
  only grows additively.
- **Long channels.** Stable ids, the existing post window, and Instruments
  runs at 2,000 and 10,000 posts as an exit criterion.
- **Notification extension limits.** A dedicated `nse` build, size-checked in
  CI.
- **Lead times outside the team** for Apple, push and server admins. Start
  them in week 1.

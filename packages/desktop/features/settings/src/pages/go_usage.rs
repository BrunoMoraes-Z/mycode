//! OpenCode Go allowance on the connected OpenCode Go row in Settings -> Providers
//! (`packages/app/src/settings/providers/go-usage.tsx`, `opencode#68413`), and the isolated
//! fork's provider subscription meters (GitHub Copilot, ChatGPT) on their connected rows
//! (`.opencode/fork/usage.md`), both read from the same `GET /api/experimental/usage/limits`.

use std::collections::HashMap;

use opencode_kit::servers::ServerKey;
use opencode_ui::go_meter::{self, GoUsage};
use opencode_ui::palette::Pal;
use opencode_ui::subscription_meter::{self, Subscription};
use rune::{Align, El, EscapeBand, Key, KeyEvent, Side, Tx};

use crate::host::SettingsHost;
use crate::jobs::{SettingsJob, SettingsRequest};

pub const OVERLAY_ID: &str = "dialog.settings.go_usage";
const TRIGGER_KEY: &str = "settings-go-usage-trigger";
const SUBSCRIPTION_TRIGGER_PREFIX: &str = "settings-subscription-usage-";

/// Which usage popover is open on Providers. Both share [`OVERLAY_ID`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Popover {
    #[default]
    Closed,
    Go { view_all_active: bool },
    Subscription { provider: String },
}

pub enum Event {
    ToggleGo,
    ToggleSubscription(String),
    HoverViewAll,
    Close,
}

/// Per-server cached Go usage allowance, provider subscriptions, and popover state for
/// Settings -> Providers.
#[derive(Default)]
pub struct State {
    pub by_server: HashMap<ServerKey, GoUsage>,
    pub subscriptions: HashMap<ServerKey, Vec<Subscription>>,
    /// Monotonic per-server generation so stale in-flight replies from a prior account or
    /// sign-out are discarded (`opencode#68413`).
    pub generation: HashMap<ServerKey, u64>,
    pub popover: Popover,
}

/// The popover's transition. Returns whether an overlay opened (`Some(true)`) or closed
/// (`Some(false)`), for the caller to register with the host.
fn step(popover: &mut Popover, event: Event) -> Option<bool> {
    let was_open = *popover != Popover::Closed;
    let next = match (&*popover, event) {
        (Popover::Go { .. }, Event::ToggleGo) => Popover::Closed,
        (_, Event::ToggleGo) => Popover::Go { view_all_active: false },
        (Popover::Subscription { provider }, Event::ToggleSubscription(id)) if *provider == id => Popover::Closed,
        (_, Event::ToggleSubscription(provider)) => Popover::Subscription { provider },
        (Popover::Go { .. }, Event::HoverViewAll) => Popover::Go { view_all_active: true },
        (other, Event::HoverViewAll) => other.clone(),
        (_, Event::Close) => Popover::Closed,
    };
    let is_open = next != Popover::Closed;
    *popover = next;
    match (was_open, is_open) {
        (false, true) => Some(true),
        (true, false) => Some(false),
        _ => None,
    }
}

fn dispatch(host: &mut dyn SettingsHost, event: Event) {
    let anchor = match &event {
        Event::ToggleSubscription(provider) => subscription_trigger_key(provider),
        _ => TRIGGER_KEY.to_owned(),
    };
    match step(&mut host.settings_pages_mut().go_usage.popover, event) {
        Some(true) => host.on_overlay_opened(OVERLAY_ID, Some(anchor)),
        Some(false) => host.on_overlay_closed(OVERLAY_ID),
        None => {}
    }
}

fn subscription_trigger_key(provider: &str) -> String {
    format!("{SUBSCRIPTION_TRIGGER_PREFIX}{provider}")
}

fn open_trigger_key(popover: &Popover) -> String {
    match popover {
        Popover::Subscription { provider } => subscription_trigger_key(provider),
        Popover::Go { .. } | Popover::Closed => TRIGGER_KEY.to_owned(),
    }
}

/// Syncs `GET /api/experimental/usage/limits` for the active Settings server.
pub fn load(host: &mut dyn SettingsHost) {
    let key = host.settings_pages().server.key.clone();
    load_for(host, key);
}

fn load_for(host: &mut dyn SettingsHost, key: ServerKey) {
    let generation = {
        let g = host.settings_pages_mut().go_usage.generation.entry(key.clone()).or_insert(0);
        *g = g.wrapping_add(1);
        *g
    };
    let active_dir = host.active_session_directory();
    host.spawn_job(SettingsJob::ForServer {
        server: key.clone(),
        request: SettingsRequest::LoadGoUsage { key, active_dir, generation },
    });
}

/// Drops cached usage for `server`, bumps its generation to discard stale in-flight replies,
/// closes any open usage popover on `server`, and reloads while Settings -> Providers is open.
pub fn invalidate(host: &mut dyn SettingsHost, server: &ServerKey) {
    let viewing = host.settings_open()
        && host.settings_pages().page == super::Page::Providers
        && host.settings_pages().server.key == *server;
    let close_popover = host.settings_pages().go_usage.popover != Popover::Closed
        && host.settings_pages().server.key == *server;
    {
        let st = &mut host.settings_pages_mut().go_usage;
        st.by_server.remove(server);
        st.subscriptions.remove(server);
        if let Some(g) = st.generation.get_mut(server) {
            *g = g.wrapping_add(1);
        }
    }
    if close_popover {
        close(host);
    }
    if viewing {
        load_for(host, server.clone());
    }
}

/// Applies a completed `LoadGoUsage` reply if its generation still matches the latest request.
pub(crate) fn apply_loaded(
    host: &mut dyn SettingsHost,
    key: ServerKey,
    generation: u64,
    go: Option<GoUsage>,
    subscriptions: Vec<Subscription>,
) {
    let current = host.settings_pages().go_usage.generation.get(&key).copied().unwrap_or(0);
    if generation != current {
        return;
    }
    let gone = match &host.settings_pages().go_usage.popover {
        Popover::Closed => false,
        Popover::Go { .. } => go.is_none(),
        Popover::Subscription { provider } => !subscriptions.iter().any(|s| s.provider_id == *provider),
    };
    let close_popover = gone && host.settings_pages().server.key == key;
    let st = &mut host.settings_pages_mut().go_usage;
    match go {
        Some(go) => {
            st.by_server.insert(key.clone(), go);
        }
        None => {
            st.by_server.remove(&key);
        }
    }
    if subscriptions.is_empty() {
        st.subscriptions.remove(&key);
    } else {
        st.subscriptions.insert(key, subscriptions);
    }
    if close_popover {
        close(host);
    }
}

/// Closes the Settings usage popover if open.
pub fn close(host: &mut dyn SettingsHost) {
    dispatch(host, Event::Close);
}

fn toggle(host: &mut dyn SettingsHost, event: Event, tx: &mut Tx) {
    tx.instant();
    dispatch(host, event);
}

fn open_all(host: &mut dyn SettingsHost, tx: &mut Tx) {
    tx.instant();
    close(host);
    host.run_command("usage.view", tx);
}

/// Handles keyboard dismissal / selection while a Settings usage popover is open.
pub fn key(host: &mut dyn SettingsHost, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if !host.settings_open() {
        return false;
    }
    let popover = host.settings_pages().go_usage.popover.clone();
    match (&popover, &ev.key) {
        (Popover::Closed, _) => false,
        (_, Key::Escape) => {
            tx.instant();
            close(host);
            tx.focus(open_trigger_key(&popover), true);
            true
        }
        (Popover::Go { .. }, Key::Down | Key::Up | Key::Home | Key::End) => {
            tx.instant();
            dispatch(host, Event::HoverViewAll);
            true
        }
        (Popover::Go { .. }, Key::Enter) => {
            open_all(host, tx);
            true
        }
        (Popover::Go { .. }, Key::Text(t)) if t == " " => {
            open_all(host, tx);
            true
        }
        _ => false,
    }
}

/// The usage trigger for a connected provider row: the Go meter on `opencode-go`, a subscription
/// meter on a provider the server reports a subscription for.
pub fn trigger<H: SettingsHost + 'static>(s: &H, p: &Pal, provider: &str) -> Option<El> {
    if provider == "opencode-go" {
        return go_trigger(s, p);
    }
    subscription_trigger(s, p, provider)
}

/// Inline Go meter trigger rendered on the connected `opencode-go` row once an allowance is known.
/// While the Go popover is open, its dismiss scrim and anchored popover portal inline into
/// `opencode_ui::portal::POPOVERS` so they escape Settings' scrollport without separate overlay
/// layer rendering.
fn go_trigger<H: SettingsHost + 'static>(s: &H, p: &Pal) -> Option<El> {
    let key = &s.settings_pages().server.key;
    let go = s.settings_pages().go_usage.by_server.get(key)?;
    let view_all_active = match s.settings_pages().go_usage.popover {
        Popover::Go { view_all_active } => Some(view_all_active),
        _ => None,
    };
    let now_ms = s.now_minute_ms();
    let btn = go_meter::trigger::<H>(p, TRIGGER_KEY, go, now_ms, view_all_active.is_some(), |s: &mut H, tx: &mut Tx| {
        toggle(s, Event::ToggleGo, tx);
    });
    let Some(active) = view_all_active else {
        return Some(btn);
    };
    let surface = go_meter::popover::<H>(
        p,
        "settings-go-usage-popover",
        go,
        now_ms,
        active,
        |s: &mut H| dispatch(s, Event::HoverViewAll),
        |s: &mut H, tx: &mut Tx| open_all(s, tx),
    );
    Some(attach_popover::<H>(btn, surface, TRIGGER_KEY))
}

fn subscription_trigger<H: SettingsHost + 'static>(s: &H, p: &Pal, provider: &str) -> Option<El> {
    let key = &s.settings_pages().server.key;
    let sub = s.settings_pages().go_usage.subscriptions.get(key)?.iter().find(|s| s.provider_id == provider)?;
    let open = matches!(&s.settings_pages().go_usage.popover, Popover::Subscription { provider: open } if open == provider);
    let trigger_key = subscription_trigger_key(provider);
    let id = provider.to_owned();
    let btn = subscription_meter::trigger::<H>(p, &trigger_key, sub, open, move |s: &mut H, tx: &mut Tx| {
        toggle(s, Event::ToggleSubscription(id.clone()), tx);
    });
    if !open {
        return Some(btn);
    }
    let surface = subscription_meter::popover::<H>(p, "settings-subscription-usage-popover", sub, s.now_minute_ms());
    Some(attach_popover::<H>(btn, surface, &trigger_key))
}

fn attach_popover<H: SettingsHost + 'static>(btn: El, surface: El, anchor: &str) -> El {
    let focus = anchor.to_owned();
    let surface = surface
        .on_press(|_: &mut H| {})
        .escape_band(EscapeBand::POPOVER)
        .on_escape(move |s: &mut H, tx: &mut Tx| {
            tx.instant();
            close(s);
            tx.focus(focus.clone(), true);
        });
    let scrim = crate::dismiss_scrim::<H>("settings-go-usage-scrim", |s: &mut H, tx: &mut Tx| {
        tx.instant();
        close(s);
    });
    let placed = surface.anchored_fit(anchor.to_owned(), Side::Bottom, Align::End, 6.0).anchored_round();
    btn.portal(opencode_ui::portal::POPOVERS, scrim).portal(opencode_ui::portal::POPOVERS, placed)
}

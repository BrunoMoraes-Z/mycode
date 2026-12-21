//! Provider subscription usage meter (isolated fork, `.opencode/fork/usage.md`): the GitHub
//! Copilot AI credits / premium requests and ChatGPT Codex windows that
//! `GET /api/experimental/usage/limits` reports under `subscriptions`. Shared by the model
//! picker's provider headers and Settings -> Providers, after [`crate::go_meter`].

use rune::{El, TextStyle, Transition, Tx, col, el, row, text};
use serde::Deserialize;

use crate::focus::FocusExt as _;
use crate::palette::Pal;
use crate::popover::{self as pop, MENU};
use crate::style::UI;
use crate::virtual_key::with_u64_key;

/// One allowance of a subscription (`UsageLimits.SubscriptionMeter`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Meter {
    pub id: String,
    pub label: String,
    pub percent: f64,
    #[serde(default)]
    pub limited: bool,
    #[serde(default)]
    pub resets_at: Option<f64>,
    #[serde(default)]
    pub used: Option<f64>,
    #[serde(default)]
    pub total: Option<f64>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub overage: bool,
}

/// A provider subscription and its meters (`UsageLimits.Subscription`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Subscription {
    #[serde(rename = "providerID")]
    pub provider_id: String,
    pub name: String,
    #[serde(default)]
    pub plan: String,
    #[serde(default)]
    pub meters: Vec<Meter>,
}

/// How close a meter is to its limit: `limited` or 90% is danger, 75% a warning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Ok,
    Warning,
    Danger,
}

#[derive(Deserialize)]
struct Info {
    #[serde(default)]
    subscriptions: Vec<Subscription>,
}

#[derive(Deserialize)]
struct Root {
    #[serde(default)]
    data: Option<Info>,
    #[serde(default)]
    subscriptions: Option<Vec<Subscription>>,
}

const BAR_W: f32 = 26.0;
const POPOVER_MIN_W: f32 = 288.0;
const TRIGGER_TEXT: TextStyle = TextStyle::new(12.0, 440.0).lh(16.0).features("\"tnum\", \"lnum\"");
const DETAIL_TEXT: TextStyle = TextStyle::new(11.0, 530.0).lh(16.0).tracking(0.05);
const PERCENT_TEXT: TextStyle = TextStyle::new(11.0, 530.0).lh(11.0).features("\"tnum\", \"lnum\"");

/// The subscriptions with at least one meter from `GET /api/experimental/usage/limits` JSON
/// bytes (the bare `Info`, a `{ data }` envelope, or `null` when nothing is connected).
pub fn parse_subscriptions_bytes(bytes: &[u8]) -> Result<Vec<Subscription>, String> {
    let root = serde_json::from_slice::<Option<Root>>(bytes).map_err(|e| e.to_string())?;
    let list = match root {
        Some(Root { subscriptions: Some(list), .. }) => list,
        Some(Root { data: Some(info), .. }) => info.subscriptions,
        _ => Vec::new(),
    };
    Ok(list.into_iter().filter(|s| !s.meters.is_empty()).collect())
}

pub fn meter_level(m: &Meter) -> Level {
    if m.limited || m.percent >= 90.0 {
        return Level::Danger;
    }
    if m.percent >= 75.0 { Level::Warning } else { Level::Ok }
}

/// The worst meter's level.
pub fn level(sub: &Subscription) -> Level {
    sub.meters.iter().map(meter_level).max().unwrap_or(Level::Ok)
}

fn ink(p: &Pal, level: Level) -> rune::Color {
    match level {
        Level::Danger => p.v2.danger.fg,
        Level::Warning => p.v2.warning.fg,
        Level::Ok => p.muted,
    }
}

fn pct(percent: f64) -> i64 {
    if percent.is_finite() { percent.round().clamp(0.0, 100.0) as i64 } else { 0 }
}

/// A whole number with `en-US` thousands separators (`Intl.NumberFormat("en-US")`, 0 decimals).
pub fn format_amount(value: f64) -> String {
    let n = if value.is_finite() { value.round().max(0.0) as u64 } else { 0 };
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// `AI credits 3%` or `5h 3% · Week 17%`.
pub fn summary(sub: &Subscription) -> String {
    sub.meters
        .iter()
        .map(|m| format!("{} {}%", m.label, pct(m.percent)))
        .collect::<Vec<_>>()
        .join(" · ")
}

fn bar(p: &Pal, sub: &Subscription) -> El {
    let worst = sub.meters.iter().map(|m| m.percent).fold(0.0_f64, f64::max);
    let frac = if worst.is_finite() { (worst / 100.0).clamp(0.0, 1.0) } else { 0.0 };
    let fill = match level(sub) {
        Level::Ok => p.v2.bg_inverse,
        other => ink(p, other),
    };
    el().key("subscription-bar").size(BAR_W, 4.0).radius(1.0).fill(p.q.layer4).clip_soft(0.0)
        .child(el().key("fill").size((BAR_W * frac as f32).round(), 4.0).fill(fill))
}

/// The compact meter: a bar of the fullest meter and every meter's percentage, colored by the
/// worst level. Static (no press) for the model picker's headers.
pub fn badge(p: &Pal, sub: &Subscription) -> El {
    row()
        .key("subscription-meter")
        .h(20.0)
        .gap(6.0)
        .center_y()
        .shrink()
        .min_w(0.0)
        .label(format!("{}: {}", sub.name, summary(sub)))
        .child(bar(p, sub))
        .child(text(summary(sub)).font(TRIGGER_TEXT).color(ink(p, level(sub))).shrink().truncate())
}

/// The meter as a button that opens [`popover`] (Settings -> Providers).
#[inline]
pub fn trigger<S: 'static>(
    p: &Pal,
    key: &str,
    sub: &Subscription,
    open: bool,
    on_press: impl Fn(&mut S, &mut Tx) + 'static,
) -> El {
    trigger_shell(p, key, sub, open).on_press(on_press)
}

#[inline(never)]
fn trigger_shell(p: &Pal, key: &str, sub: &Subscription, open: bool) -> El {
    row()
        .key(key)
        .role("button")
        .label(format!("{}: {}", sub.name, summary(sub)))
        .h(20.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(4.0)
        .focusable(true)
        .focus_inset(p)
        .fill(if open { p.hover } else { rune::Color::TRANSPARENT })
        .hover(p.hover)
        .press(p.pressed)
        .transition(Transition::none())
        .child(bar(p, sub))
        .child(text(summary(sub)).font(TRIGGER_TEXT).color(ink(p, level(sub))).shrink().truncate())
}

fn track(p: &Pal, m: &Meter) -> El {
    let frac = if m.percent.is_finite() { (m.percent / 100.0).clamp(0.0, 1.0) as f32 } else { 0.0 };
    let fill = match meter_level(m) {
        Level::Ok => p.v2.bg_inverse,
        other => ink(p, other),
    };
    let bar_w = (POPOVER_MIN_W - 24.0).max(120.0);
    el().key("track").w_full().h(8.0).radius(2.0).fill(p.layer3).clip_soft(0.0)
        .child(el().key("fill").w((bar_w * frac).round()).h(8.0).fill(fill))
}

/// Every meter with its track, amount, reset, and overage (`subscription.tsx` sidebar lines).
#[inline]
pub fn popover<S: 'static>(p: &Pal, key: &str, sub: &Subscription, now_ms: i64) -> El {
    pop::surface::<S>(p, MENU, key, sub.name.clone())
        .min_w(POPOVER_MIN_W)
        .px(MENU.inset)
        .child(popover_body(p, sub, now_ms))
}

#[inline(never)]
fn popover_body(p: &Pal, sub: &Subscription, now_ms: i64) -> El {
    let mut body = col().key("subscription-body").w_full().py(MENU.inset).child(
        row().key("subscription-name").h(20.0).w_full().px(12.0).center_y()
            .child(text(sub.name.clone()).font(pop::HEADER).color(p.faint)),
    );
    for (i, m) in sub.meters.iter().enumerate() {
        let used = opencode_i18n::t!("usage.go.used", percent = pct(m.percent));
        let mut detail = col().key("detail").w_full().pl(12.0).pr(6.0).pb(8.0).gap(6.0).child(track(p, m));
        if let (Some(used), Some(total)) = (m.used, m.total) {
            let amount = opencode_i18n::t!(
                "usage.budget.spentOf",
                spent = format_amount(used),
                limit = format_amount(total)
            );
            let line = match m.unit.as_deref() {
                Some(unit) => format!("{amount} {unit}"),
                None => amount.to_string(),
            };
            detail = detail.child(text(line).font(DETAIL_TEXT).color(p.faint));
        }
        if let Some(at) = m.resets_at.filter(|v| v.is_finite()) {
            let resets = opencode_i18n::t!(
                "usage.go.resetsIn",
                duration = crate::go_meter::format_duration(at as i64, now_ms)
            );
            detail = detail.child(text(resets).font(DETAIL_TEXT).color(p.faint));
        }
        if m.overage && m.percent >= 100.0 {
            detail = detail.child(text("Billing overage").font(DETAIL_TEXT).color(p.v2.warning.fg));
        }
        body = body.child(with_u64_key("meter-", i as u64, |k| col().key(k)).w_full()
            .child(
                row().key("head").h(24.0).w_full().pl(12.0).pr(6.0).gap(8.0).center_y()
                    .child(text(m.label.clone()).font(UI).color(p.text).grow(1.0).shrink().min_w(0.0).truncate())
                    .child(text(used).font(PERCENT_TEXT).color(match meter_level(m) {
                        Level::Ok => p.faint,
                        other => ink(p, other),
                    })),
            )
            .child(detail));
    }
    body
}

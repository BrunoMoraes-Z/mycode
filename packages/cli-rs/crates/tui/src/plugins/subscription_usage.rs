//! The usage of the subscription behind the selected model, in the sidebar and the prompt footer.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use opencode_plugin::abi::interact::{Event, Handled};
use opencode_plugin::abi::types::{UsageLimitsSubscription, UsageLimitsSubscriptionMeter};
use opencode_plugin::abi::v2::{MountId, Node, Place, Surface};
use opencode_plugin::abi::{self, Layout, Placement, Span, Wrap};
use opencode_plugin::slot;

use super::{hidden, kept};
use crate::dialogs::usage::format_reset;

pub fn plugin() -> abi::Plugin {
    abi::Plugin { id: ID, setup }
}

/// The plugin's ID; the host answers its setting reads to no other plugin.
pub(crate) const ID: &str = "opencode.subscription.usage";

/// What the host answers, `subscription_usage.<provider>.<sidebar|footer>`, with whether that display is on.
pub(crate) const SETTING: &str = "subscription_usage.";
/// The providers whose subscription usage the server reads, for which the limits load while one of their models is
/// selected (deviation D01-subscription-usage).
pub(crate) const PROVIDERS: [&str; 2] = ["github-copilot", "openai"];

const SIDEBAR: &str = "subscription-sidebar";
const FOOTER: &str = "subscription-footer";

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Ok,
    Warning,
    Danger,
}

/// What a mount last drew, so a change batch that leaves it alone keeps it.
type Shown = Rc<RefCell<HashMap<MountId, Option<(UsageLimitsSubscription, Level)>>>>;

fn setup(setup: &mut abi::Setup) -> Result<(), String> {
    let drawn: Shown = Rc::default();
    let ended = forget(&drawn);
    setup.surface(
        Surface::new("sidebar", Place::Slot(Placement::append(slot::SIDEBAR_CONTENT)), move |cx| {
            let changed = &cx.input.changed;
            if !(changed.all || changed.local || !changed.locations.is_empty()) {
                return kept(SIDEBAR);
            }
            let current = subscription(cx.read, "sidebar");
            if !changed.all && drawn.borrow().get(cx.mount) == Some(&current) {
                return kept(SIDEBAR);
            }
            drawn.borrow_mut().insert(cx.mount.clone(), current.clone());
            let Some((subscription, _)) = current else { return hidden(SIDEBAR) };
            sidebar(&subscription).with_id(SIDEBAR)
        })
        .mounts()
        .on(ended),
    );
    let drawn: Shown = Rc::default();
    let ended = forget(&drawn);
    setup.surface(
        Surface::new("footer", Place::Slot(Placement::append(slot::PROMPT_FOOTER)), move |cx| {
            // The prompt's shell mode comes with its input, which changes without a change batch.
            let shell = cx.input.slot.as_ref().and_then(|slot| slot.prompt).is_some_and(|prompt| prompt.shell);
            let current = subscription(cx.read, "footer").filter(|_| !shell);
            if !cx.input.changed.all && drawn.borrow().get(cx.mount) == Some(&current) {
                return kept(FOOTER);
            }
            drawn.borrow_mut().insert(cx.mount.clone(), current.clone());
            let Some((subscription, level)) = current else { return hidden(FOOTER) };
            let meters: Vec<String> =
                subscription.meters.iter().map(|meter| format!("{} {}%", meter.label, round(meter.percent))).collect();
            Node::text([Span::new(format!("{} {}", subscription.name, meters.join(" · "))).fg(color(level))])
                .wrap(Wrap::None)
                .layout(Layout::default().shrink(false))
                .with_id(FOOTER)
        })
        .mounts()
        .on(ended),
    );
    Ok(())
}

/// Drops what an ended mount drew.
fn forget(drawn: &Shown) -> impl Fn(&dyn abi::Host, &Event) -> Handled + 'static {
    let drawn = drawn.clone();
    move |_, event| {
        if let Event::Mount { mount, mounted: false, .. } = event {
            drawn.borrow_mut().remove(mount);
        }
        Handled::Pass
    }
}

fn sidebar(subscription: &UsageLimitsSubscription) -> Node {
    let mut rows = vec![Node::text([Span::new(subscription.name.clone()).fg("text.base").bold()])];
    for meter in &subscription.meters {
        let mut text = format!("{}: {}% used", meter.label, round(meter.percent));
        if let (Some(used), Some(total)) = (meter.used, meter.total) {
            text.push_str(&format!(" · {} / {}", count(used), count(total)));
            if let Some(unit) = meter.unit.as_deref().filter(|unit| !unit.is_empty()) {
                text.push_str(&format!(" {unit}"));
            }
        }
        let mut spans = vec![Span::new(text).fg(color(level(meter)))];
        if let Some(at) = meter.resets_at.filter(|at| *at != 0.0) {
            spans.push(Span::new(format!(" · resets {}", format_reset(at))).fg("text.muted"));
        }
        rows.push(Node::text(spans));
        if meter.overage && meter.percent >= 100.0 {
            rows.push(Node::text([Span::new("Billing overage").fg("text.feedback.warning.base")]));
        }
    }
    Node::column(rows)
}
/// The subscription of the selected model's provider while its `display` is on, with its worst meter's level.
fn subscription(read: &dyn abi::Read, display: &str) -> Option<(UsageLimitsSubscription, Level)> {
    let model = read.model()?;
    let provider = model.provider_id.0;
    let on = read.setting(&format!("{SETTING}{provider}.{display}")).and_then(|value| value.as_bool()) != Some(false);
    if !on {
        return None;
    }
    let subscription = read.limits()?.subscriptions.into_iter().find(|item| item.provider_id.0 == provider)?;
    let level = subscription.meters.iter().map(level).max()?;
    Some((subscription, level))
}

fn level(meter: &UsageLimitsSubscriptionMeter) -> Level {
    if meter.limited || meter.percent >= 90.0 {
        return Level::Danger;
    }
    if meter.percent >= 75.0 {
        return Level::Warning;
    }
    Level::Ok
}

fn color(level: Level) -> &'static str {
    match level {
        Level::Danger => "text.feedback.error.base",
        Level::Warning => "text.feedback.warning.base",
        Level::Ok => "text.muted",
    }
}

/// `Math.round`.
fn round(value: f64) -> i64 {
    (value + 0.5).floor() as i64
}

/// `Intl.NumberFormat("en-US", { maximumFractionDigits: 0 })`.
fn count(value: f64) -> String {
    let whole = format!("{:.0}", value.abs().round());
    let mut grouped = String::new();
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if value <= -0.5 { format!("-{grouped}") } else { grouped }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_group_thousands_without_decimals() {
        assert_eq!(count(795.7), "796");
        assert_eq!(count(25000.0), "25,000");
        assert_eq!(count(1234567.4), "1,234,567");
        assert_eq!(count(0.2), "0");
    }

    #[test]
    fn percents_round_like_javascript() {
        assert_eq!(round(3.2), 3);
        assert_eq!(round(2.5), 3);
        assert_eq!(round(99.49), 99);
    }
}

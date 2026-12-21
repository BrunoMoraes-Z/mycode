//! Isolated fork (`.opencode/fork/usage.md`): the GitHub Copilot and ChatGPT subscription meters
//! on their provider headers in the model picker, read from
//! `GET /api/experimental/usage/limits` each time the picker opens.
use rustc_hash::FxHashMap;

use opencode_kernel::Slot;
use opencode_ui::subscription_meter::{self, Subscription};
use rune::Tx;

use crate::App;

/// The last subscriptions each server reported (one entry per known server).
#[derive(Default)]
pub(crate) struct SubscriptionUsage {
    by_server: FxHashMap<String, Vec<Subscription>>,
}

static SUBSCRIPTION_USAGE: Slot<SubscriptionUsage> = Slot::new();

/// The active server's subscription for `provider`, if it reported one with meters.
pub(super) fn get(app: &App, provider: &str) -> Option<Subscription> {
    let server = crate::servers::runtime::active(app);
    app.kernel
        .slots
        .try_get(&SUBSCRIPTION_USAGE)?
        .by_server
        .get(server.as_str())?
        .iter()
        .find(|s| s.provider_id == provider)
        .cloned()
}

/// Reloads the active server's subscriptions for `dir`, keeping the last ones until it answers.
pub(super) fn refresh(app: &App, dir: Option<&str>) {
    let key = crate::servers::runtime::active(app).as_str().to_owned();
    let query = dir.map(|d| format!("?location%5Bdirectory%5D={}", crate::switcher::encode(d))).unwrap_or_default();
    let path = format!("/api/experimental/usage/limits{query}");
    app.job_async(move |srv| async move {
        let list = srv.get_json_with(&path, subscription_meter::parse_subscriptions_bytes).await.ok();
        Box::new(move |s: &mut App, tx: &mut Tx| {
            let Some(list) = list else { return };
            let current = s.kernel.slots.try_untracked(&SUBSCRIPTION_USAGE).and_then(|st| st.by_server.get(&key));
            if current.map_or(list.is_empty(), |c| *c == list) {
                return;
            }
            let st = s.kernel.slots.get_or_default(&SUBSCRIPTION_USAGE);
            if list.is_empty() {
                st.by_server.remove(&key);
            } else {
                st.by_server.insert(key, list);
            }
            tx.wake_after(std::time::Duration::ZERO);
        }) as crate::jobs::Apply
    });
}

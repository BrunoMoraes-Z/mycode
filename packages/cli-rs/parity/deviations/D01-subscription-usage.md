# D01: subscription usage loads only for providers with a known subscription

## TypeScript

The fork's `opencode.subscription.usage` plugin (`packages/tui/src/feature-plugins/usage/subscription.tsx`) loads the
usage limits once whichever model is selected, unless `subscription_usage.<provider>` turns its displays off, and
again after each response with a 1 s throttle shared by the sidebar and the footer.

## Rust

`crates/tui/src/plugins/subscription_usage.rs` draws the same sidebar section and prompt footer line, but the limits
load for it (`Local::load_served_usage`) only while a model of a provider whose subscription the server reads is
selected: `github-copilot` and `openai`. The reload after a response stays the one in `features/events.rs`, so no
throttle is needed.

## Reason

The server reads no subscription of any other provider, so the read could only come back without one. Loading for
every model would add a limits read to every recorded P-APP scenario and plugin twin.

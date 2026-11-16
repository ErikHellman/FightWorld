//! Crash reporting and analytics through [Vaka](https://vaka.fly.dev).
//!
//! Panics are reported by the SDK itself. Error logs become Vaka errors and the rest of the log
//! becomes breadcrumbs, and every `telemetry` log line (`session_start`, `death` and so on) is also
//! sent as an analytics event with its fields as properties. Without `VAKA_KEY` nothing is sent, so
//! local runs and tests stay quiet.

use std::time::Duration;

use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

/// The log target whose events are analytics.
pub const TELEMETRY_TARGET: &str = "telemetry";
const DEFAULT_ENDPOINT: &str = "https://vaka.fly.dev";

/// Starts the SDK from `VAKA_KEY`, `VAKA_ENDPOINT` and `VAKA_ENVIRONMENT`, or does nothing without
/// a key. The release is the build's `FIGHTWORLD_VERSION` (the tag or commit the client shows too),
/// else the crate version. Keep the guard until the server stops: dropping it ends the session and
/// sends what is left.
pub fn init() -> Option<vaka_sdk::Guard> {
    let defaults = vaka_sdk::Config::default();
    if defaults.key.is_empty() {
        return None;
    }
    let endpoint = if defaults.endpoint.is_empty() { DEFAULT_ENDPOINT.to_string() } else { defaults.endpoint.clone() };
    let release = defaults.release.clone().or_else(|| Some(release().to_string()));
    Some(vaka_sdk::init(vaka_sdk::Config { endpoint, release, ..defaults }))
}

/// The release this build reports, the same string the client is built with.
pub fn release() -> &'static str {
    match option_env!("FIGHTWORLD_VERSION") {
        Some(version) if !version.trim().is_empty() => version.trim(),
        _ => env!("CARGO_PKG_VERSION"),
    }
}

/// Sends what is queued before the process exits without dropping the guard.
pub fn flush() {
    vaka_sdk::flush(Duration::from_secs(3));
}

/// Turns `telemetry` log lines into Vaka analytics events: the `event` field names it and the
/// other fields are its properties.
pub struct TelemetryLayer;

impl<S: Subscriber> Layer<S> for TelemetryLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        if event.metadata().target() != TELEMETRY_TARGET {
            return;
        }
        let mut fields = Fields::default();
        event.record(&mut fields);
        if let Some((name, props)) = fields.into_event() {
            let props: Vec<(&str, &str)> = props.iter().map(|(k, v)| (*k, v.as_str())).collect();
            vaka_sdk::track(&name, &props);
        }
    }
}

/// An event's name and its properties.
type Tracked = (String, Vec<(&'static str, String)>);

/// A telemetry line's fields, as text.
#[derive(Default)]
struct Fields {
    values: Vec<(&'static str, String)>,
}

impl Fields {
    /// The event's name and its other fields, or nothing when the line names no event.
    fn into_event(self) -> Option<Tracked> {
        let mut name = None;
        let mut props = Vec::new();
        for (key, value) in self.values {
            match key {
                "event" => name = Some(value),
                "message" => {}
                _ => props.push((key, value)),
            }
        }
        name.map(|name| (name, props))
    }
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.values.push((field.name(), value.to_string()));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        self.values.push((field.name(), format!("{value:?}")));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use tracing_subscriber::prelude::*;

    use super::*;

    /// Records what the telemetry layer would send, without the SDK.
    struct Recorder(Arc<Mutex<Vec<Tracked>>>);

    impl<S: Subscriber> Layer<S> for Recorder {
        fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
            if event.metadata().target() != TELEMETRY_TARGET {
                return;
            }
            let mut fields = Fields::default();
            event.record(&mut fields);
            if let Some(sent) = fields.into_event() {
                self.0.lock().unwrap().push(sent);
            }
        }
    }

    #[test]
    fn telemetry_lines_become_named_events_with_their_fields() {
        let sent = Arc::new(Mutex::new(Vec::new()));
        let subscriber = tracing_subscriber::registry().with(Recorder(sent.clone()));
        tracing::subscriber::with_default(subscriber, || {
            tracing::info!(target: "telemetry", event = "death", account = 7, level = 3, by = "Orc");
            tracing::info!("an ordinary line is not an event");
            tracing::info!(target: "telemetry", "a telemetry line without an event is skipped");
        });
        let sent = sent.lock().unwrap();
        assert_eq!(
            *sent,
            vec![(
                "death".to_string(),
                vec![("account", "7".to_string()), ("level", "3".to_string()), ("by", "Orc".to_string())]
            )]
        );
    }

    #[test]
    fn the_release_is_never_empty() {
        assert!(!release().is_empty());
    }
}

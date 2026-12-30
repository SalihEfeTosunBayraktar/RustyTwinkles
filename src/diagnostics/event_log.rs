use std::collections::VecDeque;
use std::fmt::{self, Write as _};
use std::sync::Mutex;

use chrono::Local;
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::layer::{Context, Layer};

// Bellekte tutulan son olay sayısı ve olay başına uzunluk sınırı / How many recent events are kept, and the length cap of each
const CAPACITY: usize = 200;
const MAX_LINE_CHARS: usize = 400;

// Kitaplık ve ana programın olay kaynağı adı / Event target of the library and the binary
const OWN_TARGET: &str = env!("CARGO_CRATE_NAME");

static RECENT: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

// Uygulamanın kendi olaylarını yalnız bellekte tutar; diske ancak rapor istenince yazılır
// Keeps the app's own events in memory only; they reach the disk just when a report is asked for
pub struct RecentEvents;

impl<S: Subscriber> Layer<S> for RecentEvents {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let meta = event.metadata();
        if *meta.level() > Level::DEBUG || !meta.target().starts_with(OWN_TARGET) {
            return;
        }
        let mut text = LineVisitor::default();
        event.record(&mut text);
        push(format!("{} {:<5} {}{}", Local::now().format("%H:%M:%S%.3f"), meta.level(), text.message, text.fields));
    }
}

fn push(line: String) {
    let line: String = line.chars().take(MAX_LINE_CHARS).map(|c| if c.is_control() { ' ' } else { c }).collect();
    let mut recent = RECENT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if recent.len() == CAPACITY {
        recent.pop_front();
    }
    recent.push_back(line);
}

pub fn recent_events() -> Vec<String> {
    RECENT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()).iter().cloned().collect()
}

#[derive(Default)]
struct LineVisitor {
    message: String,
    fields: String,
}

impl Visit for LineVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        let _ = if field.name() == "message" {
            write!(self.message, "{value:?}")
        } else {
            write!(self.fields, " {}={value:?}", field.name())
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::layer::SubscriberExt;

    #[test]
    fn own_events_are_kept_up_to_the_cap_and_foreign_ones_are_not() {
        let subscriber = tracing_subscriber::registry().with(RecentEvents);
        tracing::subscriber::with_default(subscriber, || {
            tracing::warn!(target: "some_crate", "foreign event");
            tracing::warn!(error = %"error 0x1234\nsecond line", "first write failed");
            assert!(recent_events().iter().any(|l| l.contains("WARN  first write failed error=error 0x1234 second line")));
            for i in 0..CAPACITY {
                tracing::debug!(i, "fill");
            }
        });
        let kept = recent_events();
        assert_eq!(kept.len(), CAPACITY);
        assert!(!kept.iter().any(|l| l.contains("foreign event") || l.contains("first write failed")));
    }
}

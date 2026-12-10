//! Hybrid logical clock. Stamps sort lexicographically in causal order across
//! devices, so the event log can be replayed in the same order everywhere.

use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
pub struct HlcClock {
    device: String,
    last_ms: u64,
    counter: u32,
}

/// A parsed stamp: `{ms:015}-{counter:06}-{device}`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stamp {
    pub ms: u64,
    pub counter: u32,
    pub device: String,
}

impl Stamp {
    pub fn parse(s: &str) -> Option<Stamp> {
        let mut parts = s.splitn(3, '-');
        let ms = parts.next()?.parse().ok()?;
        let counter = parts.next()?.parse().ok()?;
        let device = parts.next()?.to_string();
        Some(Stamp {
            ms,
            counter,
            device,
        })
    }

    pub fn format(&self) -> String {
        format!("{:015}-{:06}-{}", self.ms, self.counter, self.device)
    }
}

fn wall_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

impl HlcClock {
    pub fn new(device: impl Into<String>, last: Option<&str>) -> Self {
        let mut clock = HlcClock {
            device: device.into(),
            last_ms: 0,
            counter: 0,
        };
        if let Some(stamp) = last.and_then(Stamp::parse) {
            clock.last_ms = stamp.ms;
            clock.counter = stamp.counter;
        }
        clock
    }

    pub fn device(&self) -> &str {
        &self.device
    }

    /// Next local stamp; strictly greater than every stamp seen so far.
    pub fn tick(&mut self) -> String {
        self.tick_at(wall_ms())
    }

    fn tick_at(&mut self, now: u64) -> String {
        if now > self.last_ms {
            self.last_ms = now;
            self.counter = 0;
        } else {
            self.counter += 1;
        }
        Stamp {
            ms: self.last_ms,
            counter: self.counter,
            device: self.device.clone(),
        }
        .format()
    }

    /// Merge a stamp received from another device.
    pub fn observe(&mut self, remote: &str) {
        if let Some(r) = Stamp::parse(remote) {
            if r.ms > self.last_ms || (r.ms == self.last_ms && r.counter > self.counter) {
                self.last_ms = r.ms;
                self.counter = r.counter;
            }
        }
    }

    pub fn last(&self) -> String {
        Stamp {
            ms: self.last_ms,
            counter: self.counter,
            device: self.device.clone(),
        }
        .format()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monotonic_even_when_wall_clock_stalls() {
        let mut c = HlcClock::new("dev1", None);
        let a = c.tick_at(1000);
        let b = c.tick_at(1000);
        let d = c.tick_at(999);
        assert!(a < b && b < d);
    }

    #[test]
    fn observe_remote_future_stamp() {
        let mut c = HlcClock::new("a", None);
        let _ = c.tick_at(1000);
        c.observe(
            &Stamp {
                ms: 5000,
                counter: 3,
                device: "b".into(),
            }
            .format(),
        );
        let next = c.tick_at(1001);
        let s = Stamp::parse(&next).unwrap();
        assert_eq!(s.ms, 5000);
        assert_eq!(s.counter, 4);
    }

    #[test]
    fn parse_round_trip() {
        let s = Stamp {
            ms: 1_765_000_000_000,
            counter: 2,
            device: "d-e-v".into(),
        };
        assert_eq!(Stamp::parse(&s.format()), Some(s));
    }
}

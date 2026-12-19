//! Where a turn's time goes, logged once per step, so a slow start can be traced to
//! the screenshot, the model or the action (`journalctl --user | grep timing`).

use std::time::{Duration, Instant};

/// Times of one step, in the order they happen.
#[derive(Debug, Default)]
pub struct StepTiming {
    parts: Vec<(&'static str, Duration)>,
    last: Option<Instant>,
}

impl StepTiming {
    /// Start timing now.
    pub fn start() -> Self {
        Self {
            parts: Vec::new(),
            last: Some(Instant::now()),
        }
    }

    /// The time since the last mark (or the start) was spent on `what`.
    pub fn mark(&mut self, what: &'static str) {
        let now = Instant::now();
        let since = self.last.map_or(Duration::ZERO, |t| now - t);
        self.parts.push((what, since));
        self.last = Some(now);
    }

    /// Add a part measured elsewhere.
    #[cfg(test)]
    pub fn add(&mut self, what: &'static str, took: Duration) {
        self.parts.push((what, took));
    }

    /// `step 1 timing: screenshot 120 ms, model 2300 ms, act 80 ms (total 2500 ms)`.
    pub fn line(&self, step: usize) -> String {
        let total: Duration = self.parts.iter().map(|(_, d)| *d).sum();
        let parts: Vec<String> = self
            .parts
            .iter()
            .map(|(w, d)| format!("{w} {} ms", d.as_millis()))
            .collect();
        format!(
            "step {step} timing: {} (total {} ms)",
            parts.join(", "),
            total.as_millis()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_lists_parts_in_order_with_a_total() {
        let mut t = StepTiming::default();
        t.add("screenshot", Duration::from_millis(120));
        t.add("model", Duration::from_millis(2300));
        t.add("act", Duration::from_millis(80));
        assert_eq!(
            t.line(1),
            "step 1 timing: screenshot 120 ms, model 2300 ms, act 80 ms (total 2500 ms)"
        );
    }

    #[test]
    fn marks_measure_from_the_previous_mark() {
        let mut t = StepTiming::start();
        t.mark("a");
        t.mark("b");
        assert_eq!(t.parts.len(), 2);
        assert!(t.parts.iter().all(|(_, d)| *d < Duration::from_secs(1)));
    }
}

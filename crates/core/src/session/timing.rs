//! Where a turn's time goes, logged once per step, so a slow start can be traced to
//! the screenshot, the model or the action (`journalctl --user | grep timing`).
//! Carrying a step out is split into `act`, `paced` (the pace's deliberate waits)
//! and `review` (waiting on his answer), and the confirmer is told the split
//! (`Confirmer::step_timed`) for the turn's `turn timing:` line.

use super::Agent;
use super::turn::Turn;
use crate::timing::StepTimes;
use std::time::{Duration, Instant};

/// A step's deliberate waits and questions, added up while it is carried out.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct Waits {
    pub(super) paced: Duration,
    pub(super) review: Duration,
}

impl Agent {
    /// The step is over: log its line, tell the confirmer, start the next one.
    pub(super) fn step_done(&self, turn: &mut Turn<'_>, timing: &mut StepTiming, step: usize) {
        timing.end_step(std::mem::take(&mut turn.waits));
        tracing::info!("{}", timing.line(step));
        self.confirmer.step_timed(turn.worker, &timing.times());
        *timing = StepTiming::start();
    }
}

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

    /// Carrying the step out ended now: the time since the last mark, less the
    /// waits, is `act`, then the waits as `paced` and `review`.
    pub(super) fn end_step(&mut self, waits: Waits) {
        let now = Instant::now();
        let since = self.last.map_or(Duration::ZERO, |t| now - t);
        let act = since.saturating_sub(waits.paced + waits.review);
        self.parts.push(("act", act));
        self.parts.push(("paced", waits.paced));
        self.parts.push(("review", waits.review));
        self.last = Some(now);
    }

    /// The step's split for the turn's line.
    pub(super) fn times(&self) -> StepTimes {
        let part = |name: &str| {
            self.parts
                .iter()
                .filter(|(w, _)| *w == name)
                .map(|(_, d)| *d)
                .sum()
        };
        StepTimes {
            model: part("model"),
            act: part("act"),
            paced: part("paced"),
            review: part("review"),
        }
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
    fn the_end_of_a_step_takes_its_waits_out_of_act() {
        let mut t = StepTiming::start();
        t.add("model", Duration::from_millis(900));
        t.end_step(Waits::default());
        let times = t.times();
        assert_eq!(times.model, Duration::from_millis(900));
        assert_eq!(times.paced, Duration::ZERO);
        assert!(t.line(2).contains(", act "), "{}", t.line(2));
        let mut t = StepTiming {
            last: Some(Instant::now() - Duration::from_millis(500)),
            ..StepTiming::default()
        };
        t.end_step(Waits {
            paced: Duration::from_millis(300),
            review: Duration::from_millis(100),
        });
        let times = t.times();
        assert_eq!(times.review, Duration::from_millis(100));
        assert!(times.act >= Duration::from_millis(100) && times.act < Duration::from_millis(300));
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

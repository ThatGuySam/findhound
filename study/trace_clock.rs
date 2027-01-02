//! Only the ignored engine-study test builds this clock. No transcript or row content.
use std::{cell::RefCell, time::Instant};

pub(crate) enum Step {
    Start,
    Open,
    Runs,
    Family,
    Gather,
    Match,
    Excerpts,
    Returned,
}

thread_local! {
    static TIMES: RefCell<[Option<Instant>; 8]> = const { RefCell::new([None; 8]) };
}

pub(super) fn reset() {
    TIMES.with(|t| t.borrow_mut().fill(None));
}

pub(crate) fn mark(step: Step) {
    TIMES.with(|t| t.borrow_mut()[step as usize] = Some(Instant::now()));
}

pub(super) fn report(mode: &str, round: usize, query: &str) {
    mark(Step::Returned);
    TIMES.with(|t| {
        let stamps = t.borrow();
        let Some(mut prev) = stamps[0] else { return };
        let mut times = [0; 7];
        for (time, stamp) in times.iter_mut().zip(stamps[1..].iter()) {
            if let Some(now) = stamp {
                *time = now.duration_since(prev).as_nanos();
                prev = *now;
            }
        }
        let [open, runs, family, gather, search, excerpts, finish] = times;
        eprintln!("trace-stage,{mode},{round},{query},{open},{runs},{family},{gather},{search},{excerpts},{finish}");
    });
}

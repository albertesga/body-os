//! A thread that owns something and does one job at a time for it. Whoever asks waits a limited
//! time: a job nobody waits for any more is not started, and what it already made is undone.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::{CalendarError, Result};

const WAITING: u8 = 0;
const DONE: u8 = 1;
const ABANDONED: u8 = 2;

type Job<W> = Box<dyn FnOnce(&W) + Send>;

pub struct Queue<W> {
    jobs: Mutex<Sender<Job<W>>>,
    patience: Duration,
}

impl<W: 'static> Queue<W> {
    /// `make` builds in the thread what it owns; `guard` runs each job and must return even if it
    /// fails.
    pub fn start(
        patience: Duration,
        make: impl FnOnce() -> Option<W> + Send + 'static,
        guard: fn(&mut dyn FnMut()),
    ) -> Option<Self> {
        let (jobs, inbox) = channel::<Job<W>>();
        let (ready, started) = channel();
        std::thread::Builder::new()
            .name("calendar".into())
            .spawn(move || {
                let mut owned = None;
                let mut make = Some(make);
                guard(&mut || owned = make.take().and_then(|m| m()));
                let _ = ready.send(owned.is_some());
                let Some(owned) = owned else { return };
                for job in inbox {
                    let mut job = Some(job);
                    // A failed job drops its answer, which its caller takes as an error.
                    guard(&mut || {
                        if let Some(job) = job.take() {
                            job(&owned);
                        }
                    });
                }
            })
            .ok()?;
        let ok = started.recv_timeout(patience).unwrap_or(false);
        ok.then(|| Self {
            jobs: Mutex::new(jobs),
            patience,
        })
    }

    pub fn run<T: Send + 'static>(
        &self,
        job: impl FnOnce(&W) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        self.run_or_undo(job, |_, _| {})
    }

    /// `undo` takes back what `job` made when it finishes too late for anyone to know.
    pub fn run_or_undo<T: Send + 'static>(
        &self,
        job: impl FnOnce(&W) -> Result<T> + Send + 'static,
        undo: impl FnOnce(&W, T) + Send + 'static,
    ) -> Result<T> {
        let (answer, wait) = channel();
        let state = Arc::new(AtomicU8::new(WAITING));
        let ours = state.clone();
        let reach = |s: &AtomicU8, to| {
            s.compare_exchange(WAITING, to, Ordering::SeqCst, Ordering::SeqCst)
                .is_ok()
        };
        self.jobs
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .send(Box::new(move |w| {
                if state.load(Ordering::SeqCst) == ABANDONED {
                    return;
                }
                let made = job(w);
                if reach(&state, DONE) {
                    let _ = answer.send(made);
                } else if let Ok(made) = made {
                    undo(w, made);
                }
            }))
            .map_err(|_| CalendarError::NoAnswer)?;
        match wait.recv_timeout(self.patience) {
            Ok(r) => r,
            Err(_) if reach(&ours, ABANDONED) => Err(CalendarError::NoAnswer),
            // It finished at the last moment: the answer is on its way.
            Err(_) => wait.recv().map_err(|_| CalendarError::NoAnswer)?,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::panic::{catch_unwind, AssertUnwindSafe};

    fn queue(ms: u64) -> Queue<RefCell<Vec<&'static str>>> {
        Queue::start(
            Duration::from_millis(ms),
            || Some(RefCell::new(vec![])),
            |job| {
                let _ = catch_unwind(AssertUnwindSafe(job));
            },
        )
        .unwrap()
    }

    #[test]
    fn a_late_job_is_undone_and_one_not_started_never_runs() {
        let q = queue(60);
        // It does not finish until the test has given it up, however slow the machine is.
        let (finish, held) = channel::<()>();
        let late = q.run_or_undo(
            move |w| {
                let _ = held.recv();
                w.borrow_mut().push("late");
                Ok(())
            },
            |w, ()| w.borrow_mut().push("undone"),
        );
        assert_eq!(late, Err(CalendarError::NoAnswer));
        let queued = q.run(|w| {
            w.borrow_mut().push("queued");
            Ok(())
        });
        assert_eq!(queued, Err(CalendarError::NoAnswer));
        finish.send(()).unwrap();
        // The jobs go in order, so any later one sees what the others left.
        let seen = loop {
            if let Ok(seen) = q.run(|w| Ok(w.borrow().clone())) {
                break seen;
            }
        };
        assert_eq!(seen, ["late", "undone"]);
    }

    #[test]
    fn a_job_that_panics_is_an_error_and_the_next_one_works() {
        let q = queue(2000);
        assert_eq!(
            q.run(|_| -> Result<()> { panic!("boom") }),
            Err(CalendarError::NoAnswer)
        );
        assert_eq!(q.run(|_| Ok(1)), Ok(1));
    }
}

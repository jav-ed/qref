//! One flushed stderr notice after 30 seconds. Keep the guard until dispatch returns.
use std::io::{self, Write};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[must_use = "bind the guard to a local variable until the command finishes"]
pub struct ElapsedNotice {
    stop: Option<Sender<()>>,
    worker: Option<JoinHandle<()>>,
}

impl ElapsedNotice {
    /// Pass a public command name without arguments, file names or credentials.
    pub fn start(command: &'static str) -> io::Result<Self> {
        Self::with_timing(command, Duration::from_secs(30), None)
    }

    pub fn with_timing(
        command: &'static str,
        after: Duration,
        repeat: Option<Duration>,
    ) -> io::Result<Self> {
        if after.is_zero() || repeat == Some(Duration::ZERO) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("Expected positive notice delays, got first {after:?}, repeat {repeat:?}"),
            ));
        }
        let (stop, receiver) = mpsc::channel();
        let started = Instant::now();
        let worker = thread::Builder::new()
            .name("cli-elapsed-notice".into())
            .spawn(move || {
                let mut delay = after.saturating_sub(started.elapsed());
                while let Err(RecvTimeoutError::Timeout) = receiver.recv_timeout(delay) {
                    let seconds = started.elapsed().as_secs_f64();
                    let mut err = io::stderr().lock();
                    // A closed diagnostic pipe must not change the command's result.
                    if writeln!(
                        err,
                        "{command} is still running after {seconds:.1} seconds. \
                         If this is unexpected, check progress or investigate the delay."
                    )
                    .and_then(|()| err.flush())
                    .is_err()
                    {
                        break;
                    }
                    match repeat {
                        Some(interval) => delay = interval,
                        None => break,
                    }
                }
            })?;
        Ok(Self {
            stop: Some(stop),
            worker: Some(worker),
        })
    }
}

impl Drop for ElapsedNotice {
    fn drop(&mut self) {
        // Disconnecting wakes the worker immediately, even during a long wait.
        drop(self.stop.take());
        if let Some(worker) = self.worker.take() {
            if let Err(panic) = worker.join() {
                if !thread::panicking() {
                    std::panic::resume_unwind(panic);
                }
            }
        }
    }
}

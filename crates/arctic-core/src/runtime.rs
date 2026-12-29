//! Minimal background task helper for non-blocking backend operations.
//!
//! Lets the CLI and future Iced UI run diagnostics, discovery, or hashing off
//! the main thread with cooperative cancellation and zero extra dependencies.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use crate::error::{ArcticError, Result};

/// Cooperative cancellation flag shared with a background task.
#[derive(Debug, Clone, Default)]
pub struct CancellationToken(Arc<AtomicBool>);

impl CancellationToken {
    /// Creates a new non-cancelled token.
    pub fn new() -> Self {
        Self::default()
    }

    /// Signals cancellation to the running task.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }

    /// Returns `true` if cancellation has been requested.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

/// Handle to a spawned background task with cooperative cancellation.
pub struct TaskHandle<T> {
    token: CancellationToken,
    handle: JoinHandle<Result<T>>,
}

impl<T> TaskHandle<T> {
    /// Requests cancellation without blocking.
    pub fn cancel(&self) {
        self.token.cancel();
    }

    /// Returns a clone of this task's cancellation token.
    pub fn token(&self) -> CancellationToken {
        self.token.clone()
    }

    /// Returns `true` if the underlying thread has finished executing.
    pub fn is_finished(&self) -> bool {
        self.handle.is_finished()
    }

    /// Waits for the background task to complete and returns its result.
    pub fn join(self) -> Result<T> {
        self.handle.join().unwrap_or_else(|_| {
            Err(ArcticError::Platform(
                "background task panicked".to_string(),
            ))
        })
    }
}

/// Spawns `work` on a dedicated background thread with a [`CancellationToken`].
pub fn spawn_cancellable<T, F>(name: &str, work: F) -> Result<TaskHandle<T>>
where
    T: Send + 'static,
    F: FnOnce(CancellationToken) -> Result<T> + Send + 'static,
{
    let token = CancellationToken::new();
    let worker_token = token.clone();
    let handle = thread::Builder::new()
        .name(name.to_string())
        .spawn(move || work(worker_token))
        .map_err(|err| ArcticError::Platform(format!("failed to spawn task '{name}': {err}")))?;

    Ok(TaskHandle { token, handle })
}

//! Proof session managing the chronological history of immutable [`Snapshot`] states.
//!
//! Role separation with `ProofManager`:
//! - `Session` is a pure Rust history container enforcing `history.len() >= 1`
//!   (the initial snapshot is never popped).
//! - `ProofManager` runs `engine` transitions against `Environment`, commits
//!   valid next snapshots via `update_snapshot` (leaving `Session` untouched
//!   on a failed transition), and exposes the PyO3 interface.
//!
//! Transactions group several transitions into one history entry: `begin`
//! records the history length, `commit` discards intermediate snapshots and
//! keeps only the final state, and `rollback` truncates back to the recorded
//! length. Nested transactions form a stack of savepoints, so an inner
//! rollback undoes only the inner segment while an outer rollback undoes
//! everything since the outer `begin`.

use crate::error::KernelError;
use crate::state::snapshot::Snapshot;

/// Proof session that manages the history of proof snapshots.
#[derive(Debug, Clone)]
pub struct Session {
    history: Vec<Snapshot>,
    /// History lengths recorded by enclosing `begin_transaction` calls,
    /// outermost first. Empty when no transaction is open.
    transaction_bases: Vec<usize>,
}

impl Session {
    /// Start a proof session from the given initial snapshot.
    pub fn new(initial_snapshot: Snapshot) -> Self {
        Self {
            history: vec![initial_snapshot],
            transaction_bases: Vec::new(),
        }
    }

    /// Return the current proof snapshot (the last snapshot in the history).
    pub fn current_snapshot(&self) -> &Snapshot {
        self.history
            .last()
            .expect("Session history cannot be empty")
    }

    /// Return the immutable initial snapshot containing the root proof goal.
    pub fn initial_snapshot(&self) -> &Snapshot {
        &self.history[0]
    }

    /// Check if the proof session is closed (i.e., no active goals remain).
    pub fn is_closed(&self) -> bool {
        self.current_snapshot().is_closed()
    }

    /// Update the proof session with a new snapshot, appending it to the history.
    pub fn update_snapshot(&mut self, next_snapshot: Snapshot) {
        self.history.push(next_snapshot);
    }

    /// Open a transaction, recording the current history length.
    ///
    /// Transactions nest: each `begin_transaction` pushes a savepoint that a
    /// matching `commit_transaction` or `rollback_transaction` pops.
    pub fn begin_transaction(&mut self) {
        self.transaction_bases.push(self.history.len());
    }

    /// Close the innermost transaction, keeping only its final state.
    ///
    /// Intermediate snapshots recorded since the matching
    /// `begin_transaction` are discarded, so the whole transaction appends
    /// exactly one history entry. A transaction with no transitions appends
    /// nothing. Fails if no transaction is open.
    pub fn commit_transaction(&mut self) -> Result<(), KernelError> {
        let Some(base) = self.transaction_bases.pop() else {
            return Err(KernelError::InvalidValue {
                message: "Cannot commit: no transaction is open.".to_string(),
                expr: None,
            });
        };
        if self.history.len() > base + 1 {
            let final_snapshot = self.history.pop().expect("history cannot be empty");
            self.history.truncate(base);
            self.history.push(final_snapshot);
        }
        Ok(())
    }

    /// Abort the innermost transaction, discarding all its transitions.
    ///
    /// History is truncated back to the length recorded by the matching
    /// `begin_transaction`. Fails if no transaction is open.
    pub fn rollback_transaction(&mut self) -> Result<(), KernelError> {
        let Some(base) = self.transaction_bases.pop() else {
            return Err(KernelError::InvalidValue {
                message: "Cannot roll back: no transaction is open.".to_string(),
                expr: None,
            });
        };
        self.history.truncate(base);
        Ok(())
    }

    /// Return `true` while at least one transaction is open.
    pub fn in_transaction(&self) -> bool {
        !self.transaction_bases.is_empty()
    }

    /// Revert to the previous snapshot, returning the popped snapshot.
    ///
    /// Fails if already at the initial proof state (`history.len() == 1`),
    /// or while a transaction is open (undo is a history operation, and a
    /// transaction's intermediate snapshots are not history entries).
    pub fn undo(&mut self) -> Result<Snapshot, KernelError> {
        if self.in_transaction() {
            Err(KernelError::InvalidValue {
                message: "Cannot undo while a transaction is open.".to_string(),
                expr: None,
            })
        } else if self.history.len() > 1 {
            Ok(self.history.pop().unwrap())
        } else {
            Err(KernelError::InvalidValue {
                message: "Cannot undo beyond the initial proof state.".to_string(),
                expr: None,
            })
        }
    }

    /// Return the number of snapshots recorded in history (always `>= 1`).
    pub fn len(&self) -> usize {
        self.history.len()
    }
}

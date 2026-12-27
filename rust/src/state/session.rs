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
//! length. A transaction is identified by an transaction id returned from
//! `begin`; nesting is explicit, by passing the innermost open transaction id as the
//! parent. Beginning without a parent while a transaction is open is
//! rejected, so two independent executions cannot interleave on one session,
//! and each savepoint records its owning thread: transitions and
//! commit/rollback from another thread are rejected while a transaction is
//! open. Parallel trial uses separate sessions (separate managers).

use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, ThreadId};

use crate::error::KernelError;
use crate::state::snapshot::Snapshot;

/// Source of per-session identifiers, embedded in transaction ids so an
/// id from one session cannot accidentally match another session's.
static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);

/// One open transaction (savepoint) on a session.
#[derive(Debug, Clone)]
struct Savepoint {
    /// History length recorded when the transaction began.
    base: usize,
    /// Id identifying this transaction.
    transaction_id: u64,
    /// Thread that began the transaction; only it may transition or close it.
    owner: ThreadId,
}

fn invalid(message: &str) -> KernelError {
    KernelError::InvalidValue {
        message: message.to_string(),
        expr: None,
    }
}

/// Proof session that manages the history of proof snapshots.
#[derive(Debug, Clone)]
pub struct Session {
    history: Vec<Snapshot>,
    /// Open transactions, outermost first. Empty when none is open.
    savepoints: Vec<Savepoint>,
    /// Identifier of this session, embedded in transaction ids.
    session_id: u64,
    /// Sequence number of the next transaction id within this session.
    next_transaction_seq: u64,
}

impl Session {
    /// Start a proof session from the given initial snapshot.
    pub fn new(initial_snapshot: Snapshot) -> Self {
        Self {
            history: vec![initial_snapshot],
            savepoints: Vec::new(),
            session_id: NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed),
            next_transaction_seq: 1,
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

    /// Check that the calling thread may perform a transition: while a
    /// transaction is open, only its owning thread may.
    pub fn ensure_transition_allowed(&self) -> Result<(), KernelError> {
        if let Some(savepoint) = self.savepoints.last()
            && savepoint.owner != thread::current().id()
        {
            return Err(invalid(
                "Cannot transition: a transaction owned by another thread is open.",
            ));
        }
        Ok(())
    }

    /// Update the proof session with a new snapshot, appending it to the history.
    ///
    /// Rejected while a transaction owned by another thread is open.
    pub fn update_snapshot(&mut self, next_snapshot: Snapshot) -> Result<(), KernelError> {
        self.ensure_transition_allowed()?;
        self.history.push(next_snapshot);
        Ok(())
    }

    /// Open a transaction, recording the current history length, and return
    /// its transaction id.
    ///
    /// With `parent_transaction_id: None` this begins a new outermost transaction and
    /// fails if one is already open, so independent executions cannot
    /// interleave on one session. With `parent_transaction_id: Some(parent)` this
    /// nests a savepoint under the innermost open transaction, which must be
    /// `parent` and owned by the calling thread.
    pub fn begin(&mut self, parent_transaction_id: Option<u64>) -> Result<u64, KernelError> {
        let owner = thread::current().id();
        match (parent_transaction_id, self.savepoints.last()) {
            (None, Some(_)) => {
                return Err(invalid(
                    "Cannot begin: a transaction is already open on this session.                      Pass its transaction id to nest, or use a separate session.",
                ));
            }
            (Some(_), None) => {
                return Err(invalid(
                    "Cannot begin a nested transaction: no transaction is open.",
                ));
            }
            (Some(parent), Some(innermost)) => {
                if innermost.owner != owner {
                    return Err(invalid(
                        "Cannot begin: the open transaction is owned by another thread.",
                    ));
                }
                if innermost.transaction_id != parent {
                    return Err(invalid(
                        "Cannot begin: parent transaction id does not match the innermost                          open transaction.",
                    ));
                }
            }
            (None, None) => {}
        }
        let seq = self.next_transaction_seq;
        self.next_transaction_seq = seq
            .checked_add(1)
            .ok_or_else(|| invalid("Transaction id space exhausted."))?;
        let transaction_id = (self.session_id << 32) | seq;
        self.savepoints.push(Savepoint {
            base: self.history.len(),
            transaction_id,
            owner,
        });
        Ok(transaction_id)
    }

    /// Pop the innermost savepoint after checking transaction id and owning thread.
    fn close_savepoint(
        &mut self,
        transaction_id: u64,
        action: &str,
    ) -> Result<Savepoint, KernelError> {
        let Some(innermost) = self.savepoints.last() else {
            return Err(invalid(&format!(
                "Cannot {action}: no transaction is open."
            )));
        };
        if innermost.owner != thread::current().id() {
            return Err(invalid(&format!(
                "Cannot {action}: the open transaction is owned by another thread."
            )));
        }
        if innermost.transaction_id != transaction_id {
            return Err(invalid(&format!(
                "Cannot {action}: transaction id does not match the innermost open transaction."
            )));
        }
        Ok(self.savepoints.pop().expect("savepoint checked above"))
    }

    /// Close the transaction identified by `transaction_id`, keeping only its final
    /// state.
    ///
    /// Intermediate snapshots recorded since the matching
    /// `begin` are discarded, so the whole transaction appends
    /// exactly one history entry. A transaction with no transitions appends
    /// nothing. Fails if `transaction_id` is not the innermost open transaction or
    /// the calling thread does not own it.
    pub fn commit(&mut self, transaction_id: u64) -> Result<(), KernelError> {
        let savepoint = self.close_savepoint(transaction_id, "commit")?;
        if self.history.len() > savepoint.base + 1 {
            let final_snapshot = self.history.pop().expect("history cannot be empty");
            self.history.truncate(savepoint.base);
            self.history.push(final_snapshot);
        }
        Ok(())
    }

    /// Abort the transaction identified by `transaction_id`, discarding all its
    /// transitions.
    ///
    /// History is truncated back to the length recorded by the matching
    /// `begin`. Fails under the same conditions as
    /// [`Session::commit`].
    pub fn rollback(&mut self, transaction_id: u64) -> Result<(), KernelError> {
        let savepoint = self.close_savepoint(transaction_id, "roll back")?;
        self.history.truncate(savepoint.base);
        Ok(())
    }

    /// Return `true` while at least one transaction is open.
    pub fn in_transaction(&self) -> bool {
        !self.savepoints.is_empty()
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

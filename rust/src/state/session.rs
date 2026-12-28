//! Proof session managing the chronological history of immutable [`Snapshot`]
//! states and the tree of open transactions over it.
//!
//! Role separation with `ProofManager`:
//! - `Session` owns the committed history and every open transaction node.
//!   A transaction node holds a working snapshot that is not on the history;
//!   transitions inside a transaction rewrite that working snapshot only.
//! - `ProofManager` is a handle: it remembers which transaction node it is
//!   currently in (if any) and routes transitions there. Cloning a manager
//!   branches a child node off the handle's current line, duplicating the
//!   working snapshot, so every handle owns its own branch and parallel
//!   trial never shares a working snapshot between handles.
//!
//! `begin(parent_transaction_id)` duplicates the parent line: the child node
//! starts from a copy of the parent's working snapshot (or of the current
//! history state for a root transaction, `parent_transaction_id: None`).
//! Parallel transactions may begin freely; conflict is detected at `commit`
//! (optimistic concurrency): if the parent line has advanced since the
//! child branched, the commit is rejected and the node discarded. A
//! successful commit replaces the parent node's working snapshot with the
//! child's final state, or appends one history entry for a root node.
//! `rollback` discards the node. Closing a node that still has open
//! children is rejected; children close first.
//!
//! Each node records its owning thread once claimed. Transitions, commit,
//! and rollback from another thread are rejected, so one manager handle
//! cannot be interleaved across threads; parallel work clones the handle,
//! which branches its own child node. A clone's branch is unclaimed until
//! the worker thread first mutates through it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, ThreadId};

use crate::error::KernelError;
use crate::state::snapshot::Snapshot;

/// Source of per-session identifiers, embedded in transaction ids so an
/// id from one session cannot accidentally match another session's.
static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);

/// One open transaction node in the session's transaction tree.
#[derive(Debug, Clone)]
struct TransactionNode {
    /// Parent node, or `None` for a root transaction over the history.
    parent: Option<u64>,
    /// Version of the parent line when this node branched. Commit compares
    /// it against the parent line's current version to detect conflict.
    base_parent_version: u64,
    /// Version of this node's own line, bumped on every transition and on
    /// every child commit into it.
    version: u64,
    /// Working snapshot; never on the history while the node is open.
    working: Snapshot,
    /// Whether any transition (or child commit) changed `working`.
    dirty: bool,
    /// Thread that claimed the transaction; only it may transition or close
    /// it. `None` for a freshly cloned branch not yet handed to a worker.
    owner: Option<ThreadId>,
}

fn invalid(message: &str) -> KernelError {
    KernelError::InvalidValue {
        message: message.to_string(),
        expr: None,
    }
}

/// Claim `node` for the calling thread if unclaimed; reject mutation from
/// a thread other than the recorded owner.
fn claim_owner(node: &mut TransactionNode, action: &str) -> Result<(), KernelError> {
    let current = thread::current().id();
    match node.owner {
        None => {
            node.owner = Some(current);
            Ok(())
        }
        Some(owner) if owner == current => Ok(()),
        Some(_) => Err(invalid(&format!(
            "Cannot {action}: the transaction is owned by another thread."
        ))),
    }
}

/// Proof session that manages the history of proof snapshots.
#[derive(Debug, Clone)]
pub struct Session {
    history: Vec<Snapshot>,
    /// Version of the history line, bumped on every history append.
    history_version: u64,
    /// Open transaction nodes by transaction id.
    nodes: HashMap<u64, TransactionNode>,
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
            history_version: 0,
            nodes: HashMap::new(),
            session_id: NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed),
            next_transaction_seq: 1,
        }
    }

    /// Return the snapshot a handle currently in `transaction_id` sees: the
    /// node's working snapshot, or the current history state outside any
    /// transaction.
    pub fn snapshot_for(&self, transaction_id: Option<u64>) -> Result<Snapshot, KernelError> {
        match transaction_id {
            None => self
                .history
                .last()
                .cloned()
                .ok_or_else(|| invalid("Session history is empty.")),
            Some(id) => self
                .nodes
                .get(&id)
                .map(|node| node.working.clone())
                .ok_or_else(|| invalid("Unknown transaction id.")),
        }
    }

    /// Return the immutable initial snapshot containing the root proof goal.
    pub fn initial_snapshot(&self) -> Snapshot {
        self.history[0].clone()
    }

    /// Parent of an open node, if the node exists.
    pub fn parent_of(&self, transaction_id: u64) -> Option<Option<u64>> {
        self.nodes.get(&transaction_id).map(|node| node.parent)
    }

    /// Whether a node with this id is still open.
    pub fn node_exists(&self, transaction_id: u64) -> bool {
        self.nodes.contains_key(&transaction_id)
    }

    /// Record a transition performed by a handle currently in
    /// `transaction_id`: rewrite that node's working snapshot, or append to
    /// the history outside any transaction (advancing the history line, so
    /// root transactions branched earlier conflict at commit).
    pub fn apply_transition(
        &mut self,
        transaction_id: Option<u64>,
        next_snapshot: Snapshot,
    ) -> Result<(), KernelError> {
        match transaction_id {
            None => {
                self.history.push(next_snapshot);
                self.history_version = self.history_version.wrapping_add(1);
                Ok(())
            }
            Some(id) => {
                let node = self
                    .nodes
                    .get_mut(&id)
                    .ok_or_else(|| invalid("Unknown transaction id."))?;
                claim_owner(node, "transition")?;
                node.working = next_snapshot;
                node.dirty = true;
                node.version = node.version.wrapping_add(1);
                Ok(())
            }
        }
    }

    /// Open a transaction node and return its transaction id.
    ///
    /// With `parent_transaction_id: Some(parent)` the child duplicates the
    /// parent line, starting from a copy of the parent's working snapshot.
    /// With `None` a root node starts from the current history state.
    /// Parallel transactions may begin freely; conflict is detected at
    /// commit, not here.
    pub fn begin(&mut self, parent_transaction_id: Option<u64>) -> Result<u64, KernelError> {
        self.begin_with_owner(parent_transaction_id, Some(thread::current().id()))
    }

    /// Branch a child node for a cloned manager handle, duplicating the
    /// working snapshot of the handle's current line (or the history state
    /// when the handle is outside any transaction). The branch is unclaimed
    /// until the worker thread first mutates through the clone.
    pub fn branch_for_clone(
        &mut self,
        current_transaction_id: Option<u64>,
    ) -> Result<u64, KernelError> {
        self.begin_with_owner(current_transaction_id, None)
    }

    fn begin_with_owner(
        &mut self,
        parent_transaction_id: Option<u64>,
        owner: Option<ThreadId>,
    ) -> Result<u64, KernelError> {
        let (working, base_parent_version) = match parent_transaction_id {
            None => (
                self.history
                    .last()
                    .cloned()
                    .ok_or_else(|| invalid("Session history is empty."))?,
                self.history_version,
            ),
            Some(parent) => {
                let parent_node = self
                    .nodes
                    .get(&parent)
                    .ok_or_else(|| invalid("Cannot begin: unknown parent transaction id."))?;
                (parent_node.working.clone(), parent_node.version)
            }
        };
        let seq = self.next_transaction_seq;
        self.next_transaction_seq = seq
            .checked_add(1)
            .ok_or_else(|| invalid("Transaction id space exhausted."))?;
        let transaction_id = (self.session_id << 32) | seq;
        self.nodes.insert(
            transaction_id,
            TransactionNode {
                parent: parent_transaction_id,
                base_parent_version,
                version: 0,
                working,
                dirty: false,
                owner,
            },
        );
        Ok(transaction_id)
    }

    fn ensure_closable(&mut self, transaction_id: u64, action: &str) -> Result<(), KernelError> {
        let node = self
            .nodes
            .get_mut(&transaction_id)
            .ok_or_else(|| invalid(&format!("Cannot {action}: unknown transaction id.")))?;
        claim_owner(node, action)?;
        if self
            .nodes
            .values()
            .any(|other| other.parent == Some(transaction_id))
        {
            return Err(invalid(&format!(
                "Cannot {action}: child transactions are still open."
            )));
        }
        Ok(())
    }

    /// Commit the transaction identified by `transaction_id`, returning its
    /// parent id.
    ///
    /// Optimistic concurrency: if the parent line has advanced since this
    /// node branched, the commit is rejected and the node discarded (it can
    /// never succeed later). Otherwise the parent node's working snapshot
    /// is replaced by this node's final state, or, for a root node, one
    /// history entry is appended. A transaction with no transitions changes
    /// nothing.
    pub fn commit(&mut self, transaction_id: u64) -> Result<Option<u64>, KernelError> {
        self.ensure_closable(transaction_id, "commit")?;
        let node = self
            .nodes
            .remove(&transaction_id)
            .ok_or_else(|| invalid("Cannot commit: unknown transaction id."))?;
        let parent_version = match node.parent {
            None => self.history_version,
            Some(parent) => match self.nodes.get(&parent) {
                Some(parent_node) => parent_node.version,
                // Parent was closed first; closable checks normally prevent
                // this, but treat a missing parent as a conflict.
                None => {
                    return Err(invalid(
                        "Cannot commit: the parent transaction is no longer open.",
                    ));
                }
            },
        };
        if parent_version != node.base_parent_version {
            return Err(invalid(
                "Cannot commit: the parent line has advanced since this transaction began.",
            ));
        }
        if node.dirty {
            match node.parent {
                None => {
                    self.history.push(node.working);
                    self.history_version = self.history_version.wrapping_add(1);
                }
                Some(parent) => {
                    let parent_node = self.nodes.get_mut(&parent).ok_or_else(|| {
                        invalid("Cannot commit: the parent transaction is no longer open.")
                    })?;
                    parent_node.working = node.working;
                    parent_node.dirty = true;
                    parent_node.version = parent_node.version.wrapping_add(1);
                }
            }
        }
        Ok(node.parent)
    }

    /// Roll back the transaction identified by `transaction_id`, discarding
    /// its working snapshot, and return its parent id.
    pub fn rollback(&mut self, transaction_id: u64) -> Result<Option<u64>, KernelError> {
        self.ensure_closable(transaction_id, "roll back")?;
        let node = self
            .nodes
            .remove(&transaction_id)
            .ok_or_else(|| invalid("Cannot roll back: unknown transaction id."))?;
        Ok(node.parent)
    }

    /// Return `true` while at least one transaction node is open.
    pub fn in_transaction(&self) -> bool {
        !self.nodes.is_empty()
    }

    /// Revert the last committed history entry, returning the popped
    /// snapshot. Fails at the initial state or while any transaction node
    /// is open (working snapshots are not history entries).
    pub fn undo(&mut self) -> Result<Snapshot, KernelError> {
        if self.in_transaction() {
            Err(invalid("Cannot undo while a transaction is open."))
        } else if self.history.len() > 1 {
            self.history_version = self.history_version.wrapping_add(1);
            self.history
                .pop()
                .ok_or_else(|| invalid("Cannot undo beyond the initial proof state."))
        } else {
            Err(invalid("Cannot undo beyond the initial proof state."))
        }
    }

    /// Return the number of snapshots recorded in history (always `>= 1`).
    pub fn len(&self) -> usize {
        self.history.len()
    }
}

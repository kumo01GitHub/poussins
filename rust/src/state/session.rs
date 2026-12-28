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
//! `rollback` discards the node. A node may close while children are still
//! open, and `undo` may revert committed history while nodes are open:
//! neither blocks on abandoned branches. The orphaned or stale branches
//! are invalid — their parent line is gone or its version has moved — and
//! are pruned, descendants included, at the next commit or undo, so
//! abandoned clones are collected there. Operating through a handle left
//! in a pruned node is a state-layer domain error naming the transaction
//! id and the reason; this layer returns it in `Result` and never raises
//! Python exceptions. Conversion into `ElaborationStateError` happens at
//! the `ProofManager` boundary.
//!
//! Each node records its owning thread once claimed. Transitions, commit,
//! and rollback from another thread are rejected, so one manager handle
//! cannot be interleaved across threads; parallel work clones the handle,
//! which branches its own child node. A clone's branch is unclaimed until
//! the worker thread first mutates through it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, ThreadId};

use crate::error::StateDomainError;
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

fn transaction_error(
    transaction_id: Option<u64>,
    reason: &str,
    message: String,
) -> StateDomainError {
    StateDomainError::transaction(transaction_id, reason, message)
}

fn unknown_transaction(transaction_id: u64, action: &str) -> StateDomainError {
    transaction_error(
        Some(transaction_id),
        "unknown_or_closed",
        format!(
            "Cannot {action}: transaction_id {transaction_id} is unknown, already closed, or was pruned after its parent line moved."
        ),
    )
}

fn proof_state_error(message: &str) -> StateDomainError {
    StateDomainError::proof_state(message.to_string())
}

/// Claim `node` for the calling thread if unclaimed; reject mutation from
/// a thread other than the recorded owner.
fn claim_owner(
    node: &mut TransactionNode,
    transaction_id: u64,
    action: &str,
) -> Result<(), StateDomainError> {
    let current = thread::current().id();
    match node.owner {
        None => {
            node.owner = Some(current);
            Ok(())
        }
        Some(owner) if owner == current => Ok(()),
        Some(_) => Err(transaction_error(
            Some(transaction_id),
            "owned_by_another_thread",
            format!("Cannot {action}: transaction_id {transaction_id} is owned by another thread."),
        )),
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
    pub fn snapshot_for(&self, transaction_id: Option<u64>) -> Result<Snapshot, StateDomainError> {
        match transaction_id {
            None => self
                .history
                .last()
                .cloned()
                .ok_or_else(|| proof_state_error("Session history is empty.")),
            Some(id) => self
                .nodes
                .get(&id)
                .map(|node| node.working.clone())
                .ok_or_else(|| unknown_transaction(id, "read the current snapshot")),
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
    ) -> Result<(), StateDomainError> {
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
                    .ok_or_else(|| unknown_transaction(id, "transition"))?;
                claim_owner(node, id, "transition")?;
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
    pub fn begin(&mut self, parent_transaction_id: Option<u64>) -> Result<u64, StateDomainError> {
        self.begin_with_owner(parent_transaction_id, Some(thread::current().id()))
    }

    /// Branch a child node for a cloned manager handle, duplicating the
    /// working snapshot of the handle's current line (or the history state
    /// when the handle is outside any transaction). The branch is unclaimed
    /// until the worker thread first mutates through the clone.
    pub fn branch_for_clone(
        &mut self,
        current_transaction_id: Option<u64>,
    ) -> Result<u64, StateDomainError> {
        self.begin_with_owner(current_transaction_id, None)
    }

    fn begin_with_owner(
        &mut self,
        parent_transaction_id: Option<u64>,
        owner: Option<ThreadId>,
    ) -> Result<u64, StateDomainError> {
        let (working, base_parent_version) = match parent_transaction_id {
            None => (
                self.history
                    .last()
                    .cloned()
                    .ok_or_else(|| proof_state_error("Session history is empty."))?,
                self.history_version,
            ),
            Some(parent) => {
                let parent_node = self
                    .nodes
                    .get(&parent)
                    .ok_or_else(|| unknown_transaction(parent, "begin"))?;
                (parent_node.working.clone(), parent_node.version)
            }
        };
        let seq = self.next_transaction_seq;
        self.next_transaction_seq = seq.checked_add(1).ok_or_else(|| {
            transaction_error(
                None,
                "id_space_exhausted",
                "Cannot begin: transaction id space exhausted.".to_string(),
            )
        })?;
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

    fn ensure_owned(&mut self, transaction_id: u64, action: &str) -> Result<(), StateDomainError> {
        let node = self
            .nodes
            .get_mut(&transaction_id)
            .ok_or_else(|| unknown_transaction(transaction_id, action))?;
        claim_owner(node, transaction_id, action)
    }

    /// Drop every node that can no longer commit: its parent is gone, its
    /// parent line's version has moved since it branched, or an ancestor
    /// is itself invalid. Called at commit and undo, the moments a parent
    /// line moves or disappears, so abandoned branches are collected
    /// instead of accumulating.
    fn prune_invalid_nodes(&mut self) {
        loop {
            let invalid: Vec<u64> = self
                .nodes
                .iter()
                .filter(|(_, node)| {
                    let parent_version = match node.parent {
                        None => Some(self.history_version),
                        Some(parent) => self.nodes.get(&parent).map(|p| p.version),
                    };
                    parent_version != Some(node.base_parent_version)
                })
                .map(|(id, _)| *id)
                .collect();
            if invalid.is_empty() {
                break;
            }
            for id in invalid {
                self.nodes.remove(&id);
            }
        }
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
    pub fn commit(&mut self, transaction_id: u64) -> Result<Option<u64>, StateDomainError> {
        self.ensure_owned(transaction_id, "commit")?;
        let node = self
            .nodes
            .remove(&transaction_id)
            .ok_or_else(|| unknown_transaction(transaction_id, "commit"))?;
        let parent_version = match node.parent {
            None => self.history_version,
            Some(parent) => match self.nodes.get(&parent) {
                Some(parent_node) => parent_node.version,
                // Parent closed while this child was still open: the parent
                // line is gone, so this branch can never commit.
                None => {
                    self.prune_invalid_nodes();
                    return Err(transaction_error(
                        Some(transaction_id),
                        "parent_no_longer_open",
                        format!(
                            "Cannot commit transaction_id {transaction_id}: the parent transaction is no longer open."
                        ),
                    ));
                }
            },
        };
        if parent_version != node.base_parent_version {
            self.prune_invalid_nodes();
            return Err(transaction_error(
                Some(transaction_id),
                "parent_line_advanced",
                format!(
                    "Cannot commit transaction_id {transaction_id}: the parent line has advanced since this transaction began (optimistic concurrency conflict)."
                ),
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
                        transaction_error(
                            Some(transaction_id),
                            "parent_no_longer_open",
                            format!(
                                "Cannot commit transaction_id {transaction_id}: the parent transaction is no longer open."
                            ),
                        )
                    })?;
                    parent_node.working = node.working;
                    parent_node.dirty = true;
                    parent_node.version = parent_node.version.wrapping_add(1);
                }
            }
        }
        self.prune_invalid_nodes();
        Ok(node.parent)
    }

    /// Roll back the transaction identified by `transaction_id`, discarding
    /// its working snapshot, and return its parent id.
    pub fn rollback(&mut self, transaction_id: u64) -> Result<Option<u64>, StateDomainError> {
        self.ensure_owned(transaction_id, "roll back")?;
        let node = self
            .nodes
            .remove(&transaction_id)
            .ok_or_else(|| unknown_transaction(transaction_id, "roll back"))?;
        Ok(node.parent)
    }

    /// Revert the last committed history entry, returning the popped
    /// snapshot. Open transaction nodes do not block this: undo touches
    /// committed history only, and bumping the history version makes every
    /// root branch based on the reverted line conflict at commit. Fails
    /// only at the initial state.
    pub fn undo(&mut self) -> Result<Snapshot, StateDomainError> {
        if self.history.len() > 1 {
            self.history_version = self.history_version.wrapping_add(1);
            let popped = self
                .history
                .pop()
                .ok_or_else(|| proof_state_error("Cannot undo beyond the initial proof state."))?;
            self.prune_invalid_nodes();
            Ok(popped)
        } else {
            Err(proof_state_error(
                "Cannot undo beyond the initial proof state.",
            ))
        }
    }

    /// Return the number of snapshots recorded in history (always `>= 1`).
    pub fn len(&self) -> usize {
        self.history.len()
    }
}

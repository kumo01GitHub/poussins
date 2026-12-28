//! Proof manager coordinating `Session` and `engine` transitions for
//! interactive proof construction.

use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, ThreadId};

use pyo3::exceptions::PyRuntimeError;
use pyo3::prelude::*;

use crate::ast::expr::Expr;
use crate::diagnostics::logging::emit_event;
use crate::elaborator::calc::instantiate_mvars_arc;
use crate::elaborator::engine::{
    change, close_goal as engine_close_goal,
    create_initial_snapshot as engine_create_initial_snapshot, refine_goal as engine_refine_goal,
};
use crate::environment::environment::{Environment, PyEnvironment};
use crate::error::KernelError;
use crate::kernel::equality::is_def_eq_arc;
use crate::kernel::inference::infer;
use crate::state::goal::Goal;
use crate::state::session::Session;
use crate::state::snapshot::Snapshot;

fn read_env(
    env: &Arc<RwLock<Environment>>,
) -> PyResult<std::sync::RwLockReadGuard<'_, Environment>> {
    env.read()
        .map_err(|_| PyRuntimeError::new_err("Environment read lock poisoned"))
}

/// Handle onto a shared [`Session`], driving validated state transitions
/// via `engine` against a shared [`Environment`].
///
/// The handle remembers which transaction node it is currently in (if any);
/// transitions rewrite that node's working snapshot. Cloning the handle
/// branches a child node off the current line, duplicating the working
/// snapshot, so each handle owns its own branch: rollback discards only
/// that branch, commit folds only that branch into its parent line, and no
/// handle ever shares a working snapshot with another. A handle binds to
/// the first thread that mutates through it; mutating through the same
/// handle from another thread is rejected (clone the handle instead).
#[pyclass(name = "ProofManager", module = "poussins._core")]
pub struct ProofManager {
    session: Arc<Mutex<Session>>,
    env: Arc<RwLock<Environment>>,
    current_transaction_id: Option<u64>,
    owner: Option<ThreadId>,
}

impl ProofManager {
    /// Internal Rust constructor from an already-constructed [`Session`] and shared [`Environment`].
    #[allow(dead_code)]
    pub(crate) fn from_session(session: Session, env: Arc<RwLock<Environment>>) -> Self {
        Self {
            session: Arc::new(Mutex::new(session)),
            env,
            current_transaction_id: None,
            owner: None,
        }
    }

    fn lock_session(&self) -> PyResult<std::sync::MutexGuard<'_, Session>> {
        self.session
            .lock()
            .map_err(|_| PyRuntimeError::new_err("Session lock poisoned"))
    }

    /// Snapshot this handle currently sees: its transaction node's working
    /// snapshot, or the current history state outside any transaction.
    pub(crate) fn current_snapshot(&self) -> Result<Snapshot, KernelError> {
        self.session
            .lock()
            .map_err(|_| KernelError::InvalidValue {
                message: "Session lock poisoned".to_string(),
                expr: None,
            })?
            .snapshot_for(self.current_transaction_id)
    }

    /// Bind this handle to the calling thread on first mutation, and reject
    /// mutation through the same handle from another thread.
    fn ensure_owner(&mut self) -> PyResult<()> {
        let current = thread::current().id();
        match self.owner {
            None => {
                self.owner = Some(current);
                Ok(())
            }
            Some(owner) if owner == current => Ok(()),
            Some(_) => Err(PyRuntimeError::new_err(
                "ProofManager handle is bound to another thread; clone it for parallel use.",
            )),
        }
    }

    /// Return a cloned handle to the shared [`Environment`].
    #[allow(dead_code)]
    pub(crate) fn shared_env(&self) -> Arc<RwLock<Environment>> {
        Arc::clone(&self.env)
    }

    fn build_term_from_snapshot(&self, snapshot: &Snapshot) -> Result<Expr, KernelError> {
        if !snapshot.is_closed() {
            return Err(KernelError::InvalidValue {
                message: "Proof is not complete yet: active goals remain.".to_string(),
                expr: None,
            });
        }
        let initial_snapshot = self
            .session
            .lock()
            .map_err(|_| KernelError::InvalidValue {
                message: "Session lock poisoned".to_string(),
                expr: None,
            })?
            .initial_snapshot();
        let Some(root_id) = initial_snapshot.goal_queue.first() else {
            return Err(KernelError::InvalidValue {
                message: "Proof snapshot has no initial goal.".to_string(),
                expr: None,
            });
        };
        let Some(root_goal) = snapshot.goals.get(root_id) else {
            return Err(KernelError::InvalidValue {
                message: format!("Initial goal '?{root_id}' is missing from snapshot."),
                expr: None,
            });
        };
        let Some(assignment) = &root_goal.assignment else {
            return Err(KernelError::InvalidValue {
                message: "Proof is not complete yet: initial goal is unassigned.".to_string(),
                expr: None,
            });
        };
        let instantiated = instantiate_mvars_arc(&Arc::new(assignment.clone()), snapshot)?;
        let term = Arc::try_unwrap(instantiated).unwrap_or_else(|a| (*a).clone());
        {
            let env = self.env.read().map_err(|_| KernelError::InvalidValue {
                message: "Environment read lock poisoned".to_string(),
                expr: None,
            })?;
            let inferred = Arc::new(infer(&term, &env, &[])?);
            let expected = Arc::new(root_goal.statement.clone());
            if !is_def_eq_arc(Arc::clone(&inferred), expected, &env, &[]) {
                return Err(KernelError::type_mismatch(
                    root_goal.statement.clone(),
                    (*inferred).clone(),
                    Some(term),
                ));
            }
        }
        Ok(term)
    }

    fn validate_completed_snapshot(&self, snapshot: &Snapshot) -> Result<(), KernelError> {
        if snapshot.is_closed() {
            self.build_term_from_snapshot(snapshot)?;
        }
        Ok(())
    }

    /// Reconstruct and revalidate the current proof term.
    pub fn build_current_term(&self) -> Result<Expr, KernelError> {
        self.build_term_from_snapshot(&self.current_snapshot()?)
    }
}

#[pymethods]
impl ProofManager {
    /// Start a proof for `statement` under `env`.
    #[new]
    pub fn new(statement: Expr, env: &PyEnvironment) -> PyResult<Self> {
        let shared_env = env.shared();
        let initial_snapshot = {
            let env_guard = read_env(&shared_env)?;
            engine_create_initial_snapshot(statement, &env_guard)?
        };
        let manager = Self {
            session: Arc::new(Mutex::new(Session::new(initial_snapshot))),
            env: shared_env,
            current_transaction_id: None,
            owner: None,
        };
        emit_event("DEBUG", "proof_manager.new", &[]);
        Ok(manager)
    }

    pub fn env(&self) -> PyEnvironment {
        PyEnvironment::from_shared(Arc::clone(&self.env))
    }

    /// Return the current active [`Goal`], or `None` if all goals are closed.
    pub fn current_goal(&self) -> PyResult<Option<Goal>> {
        Ok(self.current_snapshot()?.current_goal().cloned())
    }

    /// Return `true` if all goals in the current snapshot are closed.
    pub fn is_closed(&self) -> PyResult<bool> {
        Ok(self.current_snapshot()?.is_closed())
    }

    /// Return the number of snapshots stored in undo history (always >= 1).
    /// Working snapshots of open transactions are not counted.
    pub fn history_len(&self) -> PyResult<usize> {
        Ok(self.lock_session()?.len())
    }

    /// Transaction node this handle is currently in, or `None` outside any
    /// transaction.
    #[getter]
    pub fn current_transaction_id(&self) -> Option<u64> {
        self.current_transaction_id
    }

    /// Clone this handle for parallel trial, branching a child transaction
    /// node off this handle's current line and duplicating its working
    /// snapshot. The clone owns that branch alone: its transitions and
    /// rollback touch only the branch, and its commit folds the branch
    /// into the parent line (or rejects on conflict if the parent line
    /// advanced). The clone is unbound to any thread, so it can be handed
    /// to a worker thread, which claims the branch on first mutation.
    #[pyo3(name = "clone")]
    pub fn clone_handle(&self) -> PyResult<Self> {
        let branch_transaction_id = self
            .lock_session()?
            .branch_for_clone(self.current_transaction_id)?;
        Ok(Self {
            session: Arc::clone(&self.session),
            env: Arc::clone(&self.env),
            current_transaction_id: Some(branch_transaction_id),
            owner: None,
        })
    }

    /// Close the current active goal with a complete `assignment` expression.
    pub fn close_goal(&mut self, assignment: Expr) -> PyResult<()> {
        self.ensure_owner()?;
        let next = {
            let env_guard = read_env(&self.env)?;
            engine_close_goal(&self.current_snapshot()?, assignment, &env_guard)?
        };
        self.validate_completed_snapshot(&next)?;
        self.lock_session()?
            .apply_transition(self.current_transaction_id, next)?;
        emit_event("DEBUG", "proof_manager.close_goal", &[]);
        Ok(())
    }

    /// Refine the current active goal with `assignment` and ordered `subgoals`.
    pub fn refine_goal(
        &mut self,
        assignment: Expr,
        subgoals: Vec<PyRef<'_, Goal>>,
    ) -> PyResult<()> {
        self.ensure_owner()?;
        let owned_subgoals: Vec<Goal> = subgoals.into_iter().map(|g| (*g).clone()).collect();
        let subgoal_count = owned_subgoals.len().to_string();
        let next = {
            let env_guard = read_env(&self.env)?;
            engine_refine_goal(
                &self.current_snapshot()?,
                assignment,
                owned_subgoals,
                &env_guard,
            )?
        };
        self.validate_completed_snapshot(&next)?;
        self.lock_session()?
            .apply_transition(self.current_transaction_id, next)?;
        emit_event(
            "DEBUG",
            "proof_manager.refine_goal",
            &[("subgoal_count", subgoal_count)],
        );
        Ok(())
    }

    /// Replace the current goal statement with a definitionally equal expression.
    pub fn change_goal(&mut self, new_statement: Expr) -> PyResult<()> {
        self.ensure_owner()?;
        let next = {
            let env_guard = read_env(&self.env)?;
            change(
                &self.current_snapshot()?,
                Some(new_statement),
                &[],
                &env_guard,
            )?
        };
        self.validate_completed_snapshot(&next)?;
        self.lock_session()?
            .apply_transition(self.current_transaction_id, next)?;
        emit_event("DEBUG", "proof_manager.change_goal", &[]);
        Ok(())
    }

    /// Replace a local hypothesis type with a definitionally equal expression.
    pub fn change_hypothesis(&mut self, hyp_name: String, new_ty: Expr) -> PyResult<()> {
        self.ensure_owner()?;
        let updates = [(hyp_name, new_ty)];
        let hyp_name = updates[0].0.clone();
        let next = {
            let env_guard = read_env(&self.env)?;
            change(&self.current_snapshot()?, None, &updates, &env_guard)?
        };
        self.validate_completed_snapshot(&next)?;
        self.lock_session()?
            .apply_transition(self.current_transaction_id, next)?;
        emit_event(
            "DEBUG",
            "proof_manager.change_hypothesis",
            &[("hyp_name", hyp_name)],
        );
        Ok(())
    }

    /// Open a transaction node and return its transaction id, moving this
    /// handle into the new node.
    ///
    /// With `parent_transaction_id` the child duplicates the parent line,
    /// starting from a copy of the parent's working snapshot; without it a
    /// root node starts from the current history state. Parallel
    /// transactions may begin freely; conflict is detected at commit.
    #[pyo3(signature = (parent_transaction_id=None))]
    pub fn begin(&mut self, parent_transaction_id: Option<u64>) -> PyResult<u64> {
        self.ensure_owner()?;
        let transaction_id = self.lock_session()?.begin(parent_transaction_id)?;
        self.current_transaction_id = Some(transaction_id);
        emit_event("DEBUG", "proof_manager.begin", &[]);
        Ok(transaction_id)
    }

    /// Commit the transaction identified by `transaction_id`.
    ///
    /// If the parent line has advanced since the node branched, the commit
    /// is rejected and the node discarded. Otherwise the parent node's
    /// working snapshot is replaced by the node's final state, or one
    /// history entry is appended for a root node. If this handle was in the
    /// committed node, it returns to the parent node.
    pub fn commit(&mut self, transaction_id: u64) -> PyResult<()> {
        self.ensure_owner()?;
        let parent = self.lock_session()?.parent_of(transaction_id).flatten();
        let result = self.lock_session()?.commit(transaction_id);
        if self.current_transaction_id == Some(transaction_id)
            && !self.lock_session()?.node_exists(transaction_id)
        {
            self.current_transaction_id = parent;
        }
        result?;
        emit_event("DEBUG", "proof_manager.commit", &[]);
        Ok(())
    }

    /// Roll back the transaction identified by `transaction_id`, discarding
    /// its working snapshot. If this handle was in the node, it returns to
    /// the parent node.
    pub fn rollback(&mut self, transaction_id: u64) -> PyResult<()> {
        self.ensure_owner()?;
        let parent = self.lock_session()?.rollback(transaction_id)?;
        if self.current_transaction_id == Some(transaction_id) {
            self.current_transaction_id = parent;
        }
        emit_event("DEBUG", "proof_manager.rollback", &[]);
        Ok(())
    }

    /// Revert the last committed history entry. Open transaction nodes do
    /// not block this; branches based on the reverted line conflict at
    /// commit.
    pub fn undo(&mut self) -> PyResult<()> {
        self.ensure_owner()?;
        self.lock_session()?.undo()?;
        emit_event("DEBUG", "proof_manager.undo", &[]);
        Ok(())
    }

    /// Reconstruct and return the current proof term once all goals are closed.
    pub fn current_term(&self) -> PyResult<Expr> {
        let term = self.build_current_term()?;
        emit_event("DEBUG", "proof_manager.current_term", &[]);
        Ok(term)
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<ProofManager>()?;
    Ok(())
}

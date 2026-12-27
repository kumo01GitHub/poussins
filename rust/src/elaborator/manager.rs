//! Proof manager coordinating `Session` and `engine` transitions for
//! interactive proof construction.

use std::sync::{Arc, RwLock};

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

/// Interactive proof session manager owning [`Session`] history and driving
/// validated state transitions via `engine` against a shared [`Environment`].
#[pyclass(name = "ProofManager", module = "poussins._core")]
pub struct ProofManager {
    session: Session,
    env: Arc<RwLock<Environment>>,
}

impl ProofManager {
    /// Internal Rust constructor from an already-constructed [`Session`] and shared [`Environment`].
    #[allow(dead_code)]
    pub(crate) fn from_session(session: Session, env: Arc<RwLock<Environment>>) -> Self {
        Self { session, env }
    }

    /// Borrow the active [`Session`] (for internal Rust callers / tests).
    #[allow(dead_code)]
    pub(crate) fn session(&self) -> &Session {
        &self.session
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
        let initial_snapshot = self.session.initial_snapshot();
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
        self.build_term_from_snapshot(self.session.current_snapshot())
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
            session: Session::new(initial_snapshot),
            env: shared_env,
        };
        emit_event("DEBUG", "proof_manager.new", &[]);
        Ok(manager)
    }

    pub fn env(&self) -> PyEnvironment {
        PyEnvironment::from_shared(Arc::clone(&self.env))
    }

    /// Return the current active [`Goal`], or `None` if all goals are closed.
    pub fn current_goal(&self) -> Option<Goal> {
        self.session.current_snapshot().current_goal().cloned()
    }

    /// Return `true` if all goals in the current snapshot are closed.
    pub fn is_closed(&self) -> bool {
        self.session.is_closed()
    }

    /// Return the number of snapshots stored in undo history (always >= 1).
    pub fn history_len(&self) -> usize {
        self.session.len()
    }

    /// Close the current active goal with a complete `assignment` expression.
    pub fn close_goal(&mut self, assignment: Expr) -> PyResult<()> {
        self.session.ensure_transition_allowed()?;
        let next = {
            let env_guard = read_env(&self.env)?;
            engine_close_goal(self.session.current_snapshot(), assignment, &env_guard)?
        };
        self.validate_completed_snapshot(&next)?;
        self.session.update_snapshot(next)?;
        emit_event("DEBUG", "proof_manager.close_goal", &[]);
        Ok(())
    }

    /// Refine the current active goal with `assignment` and ordered `subgoals`.
    pub fn refine_goal(
        &mut self,
        assignment: Expr,
        subgoals: Vec<PyRef<'_, Goal>>,
    ) -> PyResult<()> {
        self.session.ensure_transition_allowed()?;
        let owned_subgoals: Vec<Goal> = subgoals.into_iter().map(|g| (*g).clone()).collect();
        let subgoal_count = owned_subgoals.len().to_string();
        let next = {
            let env_guard = read_env(&self.env)?;
            engine_refine_goal(
                self.session.current_snapshot(),
                assignment,
                owned_subgoals,
                &env_guard,
            )?
        };
        self.validate_completed_snapshot(&next)?;
        self.session.update_snapshot(next)?;
        emit_event(
            "DEBUG",
            "proof_manager.refine_goal",
            &[("subgoal_count", subgoal_count)],
        );
        Ok(())
    }

    /// Replace the current goal statement with a definitionally equal expression.
    pub fn change_goal(&mut self, new_statement: Expr) -> PyResult<()> {
        self.session.ensure_transition_allowed()?;
        let next = {
            let env_guard = read_env(&self.env)?;
            change(
                self.session.current_snapshot(),
                Some(new_statement),
                &[],
                &env_guard,
            )?
        };
        self.validate_completed_snapshot(&next)?;
        self.session.update_snapshot(next)?;
        emit_event("DEBUG", "proof_manager.change_goal", &[]);
        Ok(())
    }

    /// Replace a local hypothesis type with a definitionally equal expression.
    pub fn change_hypothesis(&mut self, hyp_name: String, new_ty: Expr) -> PyResult<()> {
        self.session.ensure_transition_allowed()?;
        let updates = [(hyp_name, new_ty)];
        let hyp_name = updates[0].0.clone();
        let next = {
            let env_guard = read_env(&self.env)?;
            change(self.session.current_snapshot(), None, &updates, &env_guard)?
        };
        self.validate_completed_snapshot(&next)?;
        self.session.update_snapshot(next)?;
        emit_event(
            "DEBUG",
            "proof_manager.change_hypothesis",
            &[("hyp_name", hyp_name)],
        );
        Ok(())
    }

    /// Open a transaction grouping subsequent transitions into one history
    /// entry, and return its transaction id.
    ///
    /// Without `parent_transaction_id` this begins a new outermost transaction and
    /// fails if one is already open on this session. Passing the innermost
    /// open transaction id nests a savepoint under it.
    #[pyo3(signature = (parent_transaction_id=None))]
    pub fn begin(&mut self, parent_transaction_id: Option<u64>) -> PyResult<u64> {
        let transaction_id = self.session.begin(parent_transaction_id)?;
        emit_event("DEBUG", "proof_manager.begin_transaction", &[]);
        Ok(transaction_id)
    }

    /// Commit the transaction identified by `transaction_id`, discarding intermediate
    /// snapshots and keeping only the final state as one history entry. A
    /// transaction with no transitions appends nothing.
    pub fn commit(&mut self, transaction_id: u64) -> PyResult<()> {
        self.session.commit(transaction_id)?;
        emit_event("DEBUG", "proof_manager.commit_transaction", &[]);
        Ok(())
    }

    /// Roll back the transaction identified by `transaction_id`, discarding all its
    /// transitions.
    pub fn rollback(&mut self, transaction_id: u64) -> PyResult<()> {
        self.session.rollback(transaction_id)?;
        emit_event("DEBUG", "proof_manager.rollback_transaction", &[]);
        Ok(())
    }

    /// Revert the last proof transition. Fails while a transaction is open.
    pub fn undo(&mut self) -> PyResult<()> {
        self.session.undo()?;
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

"""Spark worker node executor for ProofTaskNode."""
from __future__ import annotations

from typing import TypedDict

from ...core import Environment, Expr, ProofManager, environment
from ...errors import SparkIntegrationError
from ...framework.environment import _current_env
from ...framework.tactic_mixin import TacticMixin
from ...utils.logging import get_logger
from ..tactic import TacticPlan
from .task import ProofTaskNode


class TaskExecutionResult(TypedDict):
    """Execution result returned by a Spark worker after running a ProofTask."""

    task_name: str
    success: bool
    declaration: tuple[str, Expr, Expr] | None
    error_message: str | None


class ProofTaskExecutor(TacticMixin):
    """Executes proof tasks (ProofTaskNode) on Spark Worker nodes."""

    def __init__(self, task: ProofTaskNode, env: Environment) -> None:
        """Initialize worker-local proof state for a single task execution."""
        worker_env = environment(base=env)
        _current_env.set(worker_env)
        logger = get_logger(__name__)
        TacticMixin.__init__(
            self,
            manager=ProofManager(task.statement, worker_env),
            logger=logger,
        )
        self._task_name = task.name
        self._task: ProofTaskNode = task

    def execute_plan(self, plan: list[TacticPlan] | None = None) -> None:
        """Sequentially execute serialized tactics for the current task."""
        execution_plan = self._task.tactic_plan if plan is None else plan
        for tactic_name, kwargs in execution_plan:
            tactic_fn = getattr(self, tactic_name, None)
            if tactic_fn is None or not callable(tactic_fn):
                raise SparkIntegrationError(
                    f"Unknown tactic '{tactic_name}' requested"
                    f" in task '{self._task_name}'."
                )
            tactic_fn(**kwargs)

    def completed_proof(self) -> tuple[str, Expr, Expr]:
        """Return a closed proof for trusted registration on the driver."""
        if not self.is_closed:
            raise SparkIntegrationError(
                f"Theorem '{self._task_name}' cannot be closed:"
                + " The proof is not finished."
            )

        return self._task_name, self._task.statement, self.manager.current_term()

    def execute(self) -> TaskExecutionResult:
        """Run the assigned task and return a structured worker result."""
        try:
            self.logger.info(
                "Starting proof task execution on worker task=%s",
                self._task_name,
            )
            self.execute_plan()
            declaration = self.completed_proof()

            self.logger.info(
                "Proof task completed successfully task=%s",
                self._task_name,
            )
            return {
                "task_name": self._task_name,
                "success": True,
                "declaration": declaration,
                "error_message": None,
            }
        except Exception as e:
            self.logger.exception(
                "Failed to execute proof task task=%s",
                self._task_name,
            )
            return {
                "task_name": self._task_name,
                "success": False,
                "declaration": None,
                "error_message": str(e),
            }

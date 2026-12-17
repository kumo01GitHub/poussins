"""Orchestrates the execution and aggregation of proof tasks across a Spark cluster."""

from __future__ import annotations

from typing import Final

from pyspark.sql import SparkSession

from ...core import Environment, TheoremSpec, declare_theorem
from ...errors import SparkIntegrationError
from ...utils.logging import get_logger
from .task import ProofTaskDAG
from .task_executor import ProofTaskExecutor, TaskExecutionResult


class ProofOrchestrator:
    """Orchestrates the execution of proof tasks across Spark stages."""

    def __init__(self, spark: SparkSession, env: Environment) -> None:
        """Initialize the orchestrator."""
        self.spark: Final[SparkSession] = spark
        self.env: Final[Environment] = env
        self.logger = get_logger(__name__)

    def run(
        self,
        dag: ProofTaskDAG,
        main_theorem_name: str = "main_theorem",
    ) -> Environment:
        """Execute the proof DAG across Spark stages, aggregate declarations."""
        if not dag.has_task(main_theorem_name):
            raise SparkIntegrationError(
                f"Main theorem task '{main_theorem_name}' is not registered"
                + " in the proof DAG."
            )

        if self.env.get(main_theorem_name) is not None:
            raise SparkIntegrationError(
                f"Theorem '{main_theorem_name}' already exists"
                + " in the provided Environment."
            )

        stages = dag.compute_execution_stages()

        self.logger.info(
            "Starting orchestrator run stage_count=%d",
            len(stages),
        )

        for stage_idx, stage in enumerate(stages):
            self.logger.info(
                "Executing stage=%d/%d task_count=%d",
                stage_idx + 1,
                len(stages),
                len(stage),
            )

            broadcast_env = self.spark.sparkContext.broadcast(self.env)
            try:
                rdd = self.spark.sparkContext.parallelize(stage)
                results: list[TaskExecutionResult] = rdd.map(
                    lambda task, benv=broadcast_env:
                        ProofTaskExecutor(task, benv.value).execute()
                ).collect()
            finally:
                broadcast_env.unpersist()

            for res in results:
                if not res["success"] or res["declaration"] is None:
                    error_msg = (
                        f"Proof task '{res['task_name']}' failed"
                        f" at stage {stage_idx + 1}: {res['error_message']}"
                    )
                    self.logger.error("%s", error_msg)
                    raise SparkIntegrationError(error_msg)

                name, statement, term = res["declaration"]
                declare_theorem(
                    self.env,
                    TheoremSpec(name=name, ty=statement, value=term),
                )
                self.logger.info(
                    "Registered theorem declaration task=%s stage=%d",
                    res["task_name"],
                    stage_idx + 1,
                )

        self.logger.info(
            "Successfully executed proof DAG stage_count=%d",
            len(stages),
        )
        return self.env

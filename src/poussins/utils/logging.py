"""Utility functions for logging within the Poussins project."""
import logging
import os
import sys

from .._core import _set_log_emitter

LOG_LEVEL_ENV = "P_LOG_LEVEL"
DEFAULT_LOG_LEVEL = "INFO"

CORE_LOGGER_NAME = "poussins.core"
CORE_LOGGING_ENABLE_ENV = "P_CORE_LOGGING_ENABLE"

_DISABLED_VALUES = {"0", "false", "off", "no"}


def _set_log_level(logger: logging.Logger) -> None:
    if logger.level == logging.NOTSET:
        logger.setLevel(getattr(
            logging,
            os.getenv(LOG_LEVEL_ENV, DEFAULT_LOG_LEVEL).upper(),
            logging.INFO,
        ))

def _attach_default_handler(logger: logging.Logger) -> None:
    root = logging.getLogger()
    if root.handlers or logger.handlers:
        return
    handler = logging.StreamHandler(sys.stdout)
    handler.setFormatter(
        logging.Formatter("%(asctime)s [%(levelname)s] %(name)s: %(message)s")
    )
    logger.addHandler(handler)


def setup_core_logger() -> None:
    """Set up the core logger."""
    def _is_core_logging_disabled() -> bool:
        return (
            os.getenv(CORE_LOGGING_ENABLE_ENV, "").strip().lower()
            in _DISABLED_VALUES
        )

    if _is_core_logging_disabled():
        _set_log_emitter(None)
        return

    core_logger = logging.getLogger(CORE_LOGGER_NAME)
    _set_log_level(core_logger)
    _attach_default_handler(core_logger)

    def _emit_from_core(event: str, payload: dict[str, object]) -> None:
        event_payload = dict(payload)
        level_name = str(event_payload.pop("level", "DEBUG")).upper()
        level = getattr(logging, level_name, logging.DEBUG)
        if not core_logger.isEnabledFor(level):
            return
        details = " ".join(f"{key}={value}" for key, value in event_payload.items())
        core_logger.log(level, "core.%s %s", event, details)

    _set_log_emitter(_emit_from_core)


def get_logger(name: str) -> logging.Logger:
    """Get a logger."""
    logger = logging.getLogger(name)
    _set_log_level(logger)
    _attach_default_handler(logger)
    return logger

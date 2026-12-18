"""Utility functions for logging within the Poussins project."""
import logging
import os
import sys

try:
    from .._core import _set_log_emitter
except Exception:
    _set_log_emitter = None


def _register_rust_emitter() -> None:
    if _set_log_emitter is None:
        return

    rust_logger = logging.getLogger("poussins.rust")
    if not any(
        rust_logger.isEnabledFor(level)
        for level in (logging.DEBUG, logging.INFO)
    ):
        _set_log_emitter(None)
        return

    def _emit_from_rust(event: str, payload: dict[str, object]) -> None:
        event_payload = dict(payload)
        level_name = str(event_payload.pop("level", "DEBUG")).upper()
        level = getattr(logging, level_name, logging.DEBUG)
        if not rust_logger.isEnabledFor(level):
            return
        details = " ".join(
            str(key) + "=" + str(value) for key, value in event_payload.items()
        )
        rust_logger.log(
            level,
            "rust.%s %s",
            event,
            details,
        )

    _set_log_emitter(_emit_from_rust)


def get_logger(name: str) -> logging.Logger:
    """Get a logger."""
    logger = logging.getLogger(name)
    rust_logger = logging.getLogger("poussins.core")
    level = getattr(
        logging,
        os.getenv("POUSSINS_LOG_LEVEL", "INFO").upper(),
        logging.INFO,
    )
    root = logging.getLogger()
    has_external_handler = bool(root.handlers) or bool(logger.handlers)
    if logger.level == logging.NOTSET:
        logger.setLevel(level)
        rust_logger.setLevel(level)
    if not has_external_handler:
        handler = logging.StreamHandler(sys.stdout)
        handler.setFormatter(
            logging.Formatter(
                "%(asctime)s [%(levelname)s] %(name)s: %(message)s"
            )
        )
        logger.addHandler(handler)
        if rust_logger is not logger and not rust_logger.handlers:
            rust_logger.addHandler(handler)
    _register_rust_emitter()

    return logger

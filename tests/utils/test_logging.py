"""Tests for the logging utility functions."""
import logging

from poussins.utils import logging as poussins_logging


def test_setup_core_logger_succeeds(monkeypatch):
    """Test setup_core_logger sets up the core logger correctly."""
    recorded = {}

    def fake_set_log_emitter(emitter):
        recorded["emitter"] = emitter

    monkeypatch.setattr(poussins_logging, "_set_log_emitter", fake_set_log_emitter)
    monkeypatch.delenv(poussins_logging.CORE_LOGGING_ENABLE_ENV, raising=False)
    monkeypatch.delenv(poussins_logging.LOG_LEVEL_ENV, raising=False)

    core_logger = logging.getLogger(poussins_logging.CORE_LOGGER_NAME)
    orig_level = core_logger.level
    orig_handlers = list(core_logger.handlers)

    try:
        poussins_logging.setup_core_logger()

        assert callable(recorded.get("emitter"))
        assert core_logger.level == logging.INFO
    finally:
        core_logger.setLevel(orig_level)
        core_logger.handlers[:] = orig_handlers

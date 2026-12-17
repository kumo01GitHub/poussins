use std::sync::{Mutex, OnceLock};

use pyo3::prelude::*;
use pyo3::types::PyDict;

static EVENT_EMITTER: OnceLock<Mutex<Option<Py<PyAny>>>> = OnceLock::new();

fn emitter_slot() -> &'static Mutex<Option<Py<PyAny>>> {
    EVENT_EMITTER.get_or_init(|| Mutex::new(None))
}

#[pyfunction(name = "_set_log_emitter")]
#[pyo3(signature = (emitter = None))]
pub fn set_event_emitter(emitter: Option<Py<PyAny>>) -> PyResult<()> {
    if let Some(ref callback) = emitter {
        Python::attach(|py| {
            if !callback.bind(py).is_callable() {
                return Err(pyo3::exceptions::PyTypeError::new_err(
                    "_set_log_emitter expects a callable or None",
                ));
            }
            Ok(())
        })?;
    }

    match emitter_slot().lock() {
        Ok(mut guard) => {
            *guard = emitter;
            Ok(())
        }
        Err(_) => Err(pyo3::exceptions::PyRuntimeError::new_err(
            "Event emitter lock poisoned",
        )),
    }
}

pub fn emit_event(level: &str, event: &str, fields: &[(&str, String)]) {
    let emitter_present = match emitter_slot().lock() {
        Ok(guard) => guard.is_some(),
        Err(_) => {
            eprintln!("poussins._core logging: emitter lock poisoned");
            false
        }
    };
    if !emitter_present {
        return;
    }

    Python::attach(|py| {
        let callback = match emitter_slot().lock() {
            Ok(guard) => guard.as_ref().map(|cb| cb.clone_ref(py)),
            Err(_) => {
                eprintln!("poussins._core logging: emitter lock poisoned");
                None
            }
        };
        let Some(callback) = callback else {
            return;
        };

        let payload = PyDict::new(py);
        if let Err(err) = payload.set_item("level", level) {
            eprintln!("poussins._core logging: failed to set level: {err}");
            return;
        }
        for (k, v) in fields {
            if let Err(err) = payload.set_item(*k, v.as_str()) {
                eprintln!("poussins._core logging: failed to set field '{k}': {err}");
                return;
            }
        }
        if let Err(err) = callback.call1(py, (event, payload)) {
            eprintln!("poussins._core logging: callback failed: {err}");
        }
    });
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(set_event_emitter, m)?)?;
    Ok(())
}

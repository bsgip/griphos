use ::griphos as gr;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyFloat, PyInt, PyList, PyString, PyTuple};
use pyo3::Borrowed;
use pyo3_stub_gen::derive::{gen_stub_pyclass, gen_stub_pyfunction};

use crate::network::Network;

/// The solver status for a single iteration or the result of all iterations.
#[gen_stub_pyclass]
#[pyclass(module = "griphos", get_all, eq, frozen, skip_from_py_object)]
#[derive(Clone, PartialEq)]
pub struct SolverStatusItem {
    /// Status flags; see `SolverStatusFlags`.
    pub flags: u8,
    /// The residual before solving.
    pub initial_residual: f64,
    /// The residual after solving.
    pub final_residual: f64,
    /// The total solve time in seconds.
    pub total_time_s: f64,
    /// The time spent in the linear solver in seconds.
    pub linear_solver_time_s: f64,
}

impl From<&gr::SolverStatusItem> for SolverStatusItem {
    fn from(v: &gr::SolverStatusItem) -> Self {
        SolverStatusItem {
            flags: v.flags.bits(),
            initial_residual: v.initial_residual,
            final_residual: v.final_residual,
            total_time_s: v.total_time_s,
            linear_solver_time_s: v.linear_solver_time_s,
        }
    }
}

/// The iteration status and final status for a single solver run.
#[gen_stub_pyclass]
#[pyclass(module = "griphos", get_all, eq, frozen, skip_from_py_object)]
#[derive(Clone, PartialEq)]
pub struct SolverStatus {
    /// The final status of the solver run.
    pub status: SolverStatusItem,
    /// The status of each iteration.
    pub iteration_statuses: Vec<SolverStatusItem>,
}

impl From<&gr::SolverStatus> for SolverStatus {
    fn from(v: &gr::SolverStatus) -> Self {
        SolverStatus {
            status: (&v.status).into(),
            iteration_statuses: v.iteration_statuses.iter().map(Into::into).collect(),
        }
    }
}

/// The solvers for a network, one per island, as returned by `solve_network` for reuse in later calls.
///
/// Opaque: pass it back into `solve_network` to reuse the solvers. Each `NetworkSolvers` can only be passed in once,
/// after which the solvers that were actually used are available from the new `SolveNetworkResult`.
#[gen_stub_pyclass]
#[pyclass(module = "griphos", unsendable)]
pub struct NetworkSolvers(pub Option<gr::NetworkSolvers>);

impl<'a, 'py> FromPyObject<'a, 'py> for NetworkSolvers {
    type Error = PyErr;

    fn extract(obj: Borrowed<'a, 'py, PyAny>) -> Result<Self, Self::Error> {
        let cell: Borrowed<'a, 'py, NetworkSolvers> = obj.cast()?;
        let mut guard = cell.borrow_mut();
        let inner = guard
            .0
            .take()
            .ok_or_else(|| PyValueError::new_err("these solvers have already been consumed"))?;
        Ok(NetworkSolvers(Some(inner)))
    }
}

/// Return value for solve_network.
///
/// `solve_network` splits the network into islands, and records results for each island. It also returns the solvers
/// that were used by the `solve_network` call, for possible later reuse.
#[gen_stub_pyclass]
#[pyclass(module = "griphos")]
pub struct SolveNetworkResult {
    /// The solver status for each island.
    #[pyo3(get)]
    pub statuses: Vec<SolverStatus>,
    /// The solvers that were used, which can be passed to a later `solve_network` call.
    #[pyo3(get)]
    pub solvers: Py<NetworkSolvers>,
}

fn solve_network_result_to_py(
    py: Python,
    result: gr::SolveNetworkResult,
) -> PyResult<SolveNetworkResult> {
    let statuses = result
        .statuses
        .into_iter()
        .map(|s| SolverStatus::from(&s))
        .collect::<Vec<SolverStatus>>();

    let solvers = Py::new(py, NetworkSolvers(Some(result.solvers)))?;

    Ok(SolveNetworkResult { statuses, solvers })
}

fn solver_error_to_pyerr(err: gr::SolverError) -> PyErr {
    PyValueError::new_err(err.to_string())
}

/// Converts a JSON-compatible Python object (dicts with string keys, lists, tuples, strings, numbers, booleans and
/// None) to JSON.
fn py_to_json(obj: &Bound<'_, PyAny>) -> PyResult<serde_json::Value> {
    use serde_json::Value;
    if obj.is_none() {
        Ok(Value::Null)
    } else if let Ok(b) = obj.cast::<PyBool>() {
        Ok(Value::Bool(b.is_true()))
    } else if obj.is_instance_of::<PyInt>() {
        Ok(Value::from(obj.extract::<i64>()?))
    } else if let Ok(x) = obj.cast::<PyFloat>() {
        serde_json::Number::from_f64(x.value()).map(Value::Number)
            .ok_or_else(|| PyValueError::new_err(format!("can't convert {x} to JSON")))
    } else if let Ok(s) = obj.cast::<PyString>() {
        Ok(Value::String(s.to_str()?.to_owned()))
    } else if let Ok(d) = obj.cast::<PyDict>() {
        let entries = d.iter().map(|(k, v)| Ok((k.extract::<String>()?, py_to_json(&v)?)));
        entries.collect::<PyResult<_>>().map(Value::Object)
    } else if obj.is_instance_of::<PyList>() || obj.is_instance_of::<PyTuple>() {
        obj.try_iter()?.map(|x| py_to_json(&x?)).collect::<PyResult<_>>().map(Value::Array)
    } else {
        Err(PyValueError::new_err(format!("can't convert {obj} to JSON")))
    }
}

/// Solves the network using the given solver (specified as a key).
///
/// Accepts as the `solvers` argument optional `NetworkSolvers` from a previous call, which, if supplied, will be used
/// for the new solve call, meaning that we don't need to do the work of creating solvers from scratch. This makes it
/// much more efficient to perform multiple solve calls, e.g. solve the network every five minutes during a day long
/// horizon.
///
/// Supplied solvers are only reused if the network's structure is unchanged since they were created. Otherwise (e.g. an
/// element was added or taken out of service), new solvers are created instead.
///
/// Args:
///     netw: The network to solve for.
///     solver_name: The solver selection key, such as "nodal_rect".
///     solvers: Optional `NetworkSolvers` from a previous call; if supplied will reuse these if possible.
///     params: Optional solver parameters, as a JSON-compatible dict, e.g. `{"method": "nr", "tol": 1e-8}` for
///         "nodal_rect". Solvers are only reused with the same parameters.
#[gen_stub_pyfunction]
#[pyfunction]
#[pyo3(signature = (netw, solver_name, solvers=None, params=None))]
pub fn solve_network(
    py: Python,
    netw: &mut Network,
    solver_name: &str,
    solvers: Option<NetworkSolvers>,
    params: Option<Bound<'_, PyDict>>,
) -> PyResult<SolveNetworkResult> {
    let solvers_rust = solvers.map(|s| s.0.expect("FromPyObject guarantees Some here"));
    let params = params.map(|p| py_to_json(p.as_any())).transpose()?;

    let result = gr::solve_network(&mut netw.inner.borrow_mut(), solver_name, solvers_rust, params.as_ref())
        .map_err(solver_error_to_pyerr)?;
    solve_network_result_to_py(py, result)
}

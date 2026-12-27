use pyo3::prelude::*;
use pyo3::types::PyAny;
use pyo3_stub_gen::derive::gen_stub_pyfunction;

use crate::network::Network;
use crate::py_file_reader::PyFileReader;

/// Parse an e-JSON file like object into a Network.
#[pyfunction]
#[gen_stub_pyfunction]
pub fn parse_ejson(file: &Bound<'_, PyAny>) -> PyResult<Network> {
    let reader = PyFileReader {file: file.clone()};
    ::griphos::parse_ejson(reader)
        .map(|netw| {Network::new_with_inner(netw)})
        .map_err(|e| pyo3::exceptions::PyValueError::new_err(e.to_string()))
}

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3_stub_gen::derive::{gen_stub_pyclass_complex_enum, gen_stub_pymethods};

use ::griphos as gr;
use gr::c64;
use crate::plumbing::{element_subclass};
use crate::network::{Element, NodeId, node_ids_to_gr};

/// Tagged enum for power/voltage control in sources.
#[gen_stub_pyclass_complex_enum]
#[pyclass(module = "griphos", eq, from_py_object)]
#[derive(Clone, PartialEq)]
pub enum SourceControl {
    /// Slack: controlled voltage magnitude and angle for each branch.
    SL {vmag: Vec<f64>, vang: Vec<f64>},
    /// PV: controlled real power and voltage magnitude for each branch.
    PV {p: Vec<f64>, vmag: Vec<f64>},
    /// PQ: controlled complex power for each branch (no voltage control).
    PQ {s: Vec<c64>},
}

impl From<&gr::SourceControl> for SourceControl {
    fn from(v: &gr::SourceControl) -> Self {
        match v {
            gr::SourceControl::SL {vmag, vang} => SourceControl::SL {vmag: vmag.clone(), vang: vang.clone()},
            gr::SourceControl::PV {p, vmag} => SourceControl::PV {p: p.clone(), vmag: vmag.clone()},
            gr::SourceControl::PQ {s} => SourceControl::PQ {s: s.clone()},
        }
    }
}

impl From<gr::SourceControl> for SourceControl {
    fn from(v: gr::SourceControl) -> Self {
        match v {
            gr::SourceControl::SL {vmag, vang} => SourceControl::SL {vmag, vang},
            gr::SourceControl::PV {p, vmag} => SourceControl::PV {p, vmag},
            gr::SourceControl::PQ {s} => SourceControl::PQ {s},
        }
    }
}

impl From<&SourceControl> for gr::SourceControl {
    fn from(v: &SourceControl) -> Self {
        match v {
            SourceControl::SL {vmag, vang} => gr::SourceControl::SL {vmag: vmag.clone(), vang: vang.clone()},
            SourceControl::PV {p, vmag} => gr::SourceControl::PV {p: p.clone(), vmag: vmag.clone()},
            SourceControl::PQ {s} => gr::SourceControl::PQ {s: s.clone()},
        }
    }
}

impl From<SourceControl> for gr::SourceControl {
    fn from(v: SourceControl) -> Self {
        match v {
            SourceControl::SL {vmag, vang} => gr::SourceControl::SL {vmag, vang},
            SourceControl::PV {p, vmag} => gr::SourceControl::PV {p, vmag},
            SourceControl::PQ {s} => gr::SourceControl::PQ {s},
        }
    }
}

element_subclass!(
    /// A generation source or infeeder that may be voltage controlled.
    ///
    /// Args:
    ///     uid: The ID of the element.
    ///     node_ids: list of NodeId containing (bus_id, phase) for terminals.
    ///     branches: Start and end terminals of each branch (current path) in the element.
    ///     control: `SourceControl` that specifies the type and parameters of voltage control, if any.
    ///     live_grounding: Optional list of terminal indices that are grounded.
    Source,
    gr::Source
);

impl Source {
    // Plain-Rust constructor: no PyO3 involved, enables testing within rust.
    pub fn new_raw(
        uid: &str,
        node_ids: Vec<NodeId>,
        branches: Vec<(usize, usize)>,
        control: SourceControl,
        live_grounding: Option<Vec<usize>>,
    ) -> Self {
        let gr_source = gr::Source::new(node_ids.len(), branches, control.into(), live_grounding);
        let bts = node_ids_to_gr(node_ids);
        let elem = gr_source.into_element(uid, bts, false);
        Source::from_typed(elem)
    }

    // Plain-Rust constructor: no PyO3 involved, enables testing within rust.
    pub fn new_wye_slack_raw(uid: &str, node_ids: Vec<NodeId>, vmag: f64, is_grounded: bool) -> Self {
        let n_phases = node_ids.len() - 1;
        let gr_source = gr::Source::new_wye_slack(vmag, n_phases, is_grounded);
        let bts = node_ids_to_gr(node_ids);
        let elem = gr_source.into_element(uid, bts, true);
        Source::from_typed(elem)
    }

    // Plain-Rust constructor: no PyO3 involved, enables testing within rust.
    pub fn new_delta_slack_raw(uid: &str, node_ids: Vec<NodeId>, vmag: f64) -> Self {
        let n_phases = node_ids.len();
        let gr_source = gr::Source::new_delta_slack(vmag, n_phases);
        let bts = node_ids_to_gr(node_ids);
        let elem = gr_source.into_element(uid, bts, true);
        Source::from_typed(elem)
    }

    // Plain-Rust constructor: no PyO3 involved, enables testing within rust.
    pub fn new_wye_pv_raw(uid: &str, node_ids: Vec<NodeId>, p_tot: f64, vmag: f64, is_grounded: bool) -> Self {
        let n_phases = node_ids.len() - 1;
        let gr_source = gr::Source::new_wye_pv(p_tot, vmag, n_phases, is_grounded);
        let bts = node_ids_to_gr(node_ids);
        let elem = gr_source.into_element(uid, bts, true);
        Source::from_typed(elem)
    }

    // Plain-Rust constructor: no PyO3 involved, enables testing within rust.
    pub fn new_delta_pv_raw(uid: &str, node_ids: Vec<NodeId>, p_tot: f64, vmag: f64) -> Self {
        let n_phases = node_ids.len();
        let gr_source = gr::Source::new_delta_pv(p_tot, vmag, n_phases);
        let bts = node_ids_to_gr(node_ids);
        let elem = gr_source.into_element(uid, bts, true);
        Source::from_typed(elem)
    }

    // Plain-Rust constructor: no PyO3 involved, enables testing within rust.
    pub fn new_wye_pq_raw(uid: &str, node_ids: Vec<NodeId>, s_tot: c64, is_grounded: bool) -> Self {
        let n_phases = node_ids.len() - 1;
        let gr_source = gr::Source::new_wye_pq(s_tot, n_phases, is_grounded);
        let bts = node_ids_to_gr(node_ids);
        let elem = gr_source.into_element(uid, bts, true);
        Source::from_typed(elem)
    }

    // Plain-Rust constructor: no PyO3 involved, enables testing within rust.
    pub fn new_delta_pq_raw(uid: &str, node_ids: Vec<NodeId>, s_tot: c64) -> Self {
        let n_phases = node_ids.len();
        let gr_source = gr::Source::new_delta_pq(s_tot, n_phases);
        let bts = node_ids_to_gr(node_ids);
        let elem = gr_source.into_element(uid, bts, true);
        Source::from_typed(elem)
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl Source {

    #[new]
    pub fn new(
        uid: &str,
        node_ids: Vec<NodeId>,
        branches: Vec<(usize, usize)>,
        control: SourceControl,
        live_grounding: Option<Vec<usize>>,
    ) -> PyClassInitializer<Self> {
        Self::new_raw(uid, node_ids, branches, control, live_grounding).into_initializer()
    }

    /// A new wye-connected slack source with default positive sequence reference angles.
    ///
    /// Args:
    ///     uid: The ID of the element.
    ///     node_ids: list of NodeId containing (bus_id, phase) for terminals.
    ///     vmag: the controlled voltage magnitude, single value for all branches.
    ///     is_grounded: Is the neutral terminal grounded?
    ///
    /// Returns:
    ///     A new `Source` object.
    #[staticmethod]
    pub fn new_wye_slack<'py>(py: Python<'py>, uid: &str, node_ids: Vec<NodeId>, vmag: f64, is_grounded: bool)
    -> PyResult<Bound<'py, Self>>
    {
        Bound::new(py, Self::new_wye_slack_raw(uid, node_ids, vmag, is_grounded).into_initializer())
    }

    /// A new delta-connected slack source with default positive sequence reference angles.
    ///
    /// Args:
    ///     uid: The ID of the element.
    ///     node_ids: list of NodeId containing (bus_id, phase) for terminals.
    ///     vmag: the controlled voltage magnitude, single value for all branches.
    ///
    /// Returns:
    ///     A new `Source` object.
    #[staticmethod]
    pub fn new_delta_slack<'py>(py: Python<'py>, uid: &str, node_ids: Vec<NodeId>, vmag: f64)
    -> PyResult<Bound<'py, Self>>
    {
        Bound::new(py, Self::new_delta_slack_raw(uid, node_ids, vmag).into_initializer())
    }

    /// A new wye-connected PV source with default positive sequence reference angles.
    ///
    /// Args:
    ///     uid: The ID of the element.
    ///     node_ids: list of NodeId containing (bus_id, phase) for terminals.
    ///     vmag: the controlled voltage magnitude, single value for all branches.
    ///     is_grounded: Is the neutral terminal grounded?
    ///
    /// Returns:
    ///     A new `Source` object.
    #[staticmethod]
    pub fn new_wye_pv<'py>(
        py: Python<'py>, uid: &str, node_ids: Vec<NodeId>, p_tot: f64, vmag: f64, is_grounded: bool
    ) -> PyResult<Bound<'py, Self>> {
        Bound::new(py, Self::new_wye_pv_raw(uid, node_ids, p_tot, vmag, is_grounded).into_initializer())
    }

    /// A new delta-connected PV source with default positive sequence reference angles.
    ///
    /// Args:
    ///     uid: The ID of the element.
    ///     node_ids: list of NodeId containing (bus_id, phase) for terminals.
    ///     p_tot: the total real power, to be equally distributed among the branches.
    ///     vmag: the controlled voltage magnitude, single value for all branches.
    ///
    /// Returns:
    ///     A new `Source` object.
    #[staticmethod]
    pub fn new_delta_pv<'py>(
        py: Python<'py>, uid: &str, node_ids: Vec<NodeId>, p_tot: f64, vmag: f64
    ) -> PyResult<Bound<'py, Self>> {
        Bound::new(py, Self::new_delta_pv_raw(uid, node_ids, p_tot, vmag).into_initializer())
    }

    /// A new wye-connected PQ (no voltage control) source with default positive sequence reference angles.
    ///
    /// Args:
    ///     uid: The ID of the element.
    ///     node_ids: list of NodeId containing (bus_id, phase) for terminals.
    ///     s_tot: the total complex power, to be equally distributed among the branches.
    ///     is_grounded: Is the neutral terminal grounded?
    ///
    /// Returns:
    ///     A new `Source` object.
    #[staticmethod]
    pub fn new_wye_pq<'py>(py: Python<'py>, uid: &str, node_ids: Vec<NodeId>, s_tot: c64, is_grounded: bool)
    -> PyResult<Bound<'py, Self>> {
        Bound::new(py, Self::new_wye_pq_raw(uid, node_ids, s_tot, is_grounded).into_initializer())
    }

    /// A new delta-connected PQ (no voltage control) source with default positive sequence reference angles.
    ///
    /// Args:
    ///     uid: The ID of the element.
    ///     node_ids: list of NodeId containing (bus_id, phase) for terminals.
    ///     s_tot: the total complex power, to be equally distributed among the branches.
    ///
    /// Returns:
    ///     A new `Source` object.
    #[staticmethod]
    pub fn new_delta_pq<'py>(py: Python<'py>, uid: &str, node_ids: Vec<NodeId>, s_tot: c64)
    -> PyResult<Bound<'py, Self>> {
        Bound::new(py, Self::new_delta_pq_raw(uid, node_ids, s_tot).into_initializer())
    }

    /// The source's `SourceControl`: slack, PV or PQ, with its setpoints.
    pub fn control(&self) -> SourceControl {
        self.elem.borrow().control().into()
    }

    /// Set the source's `SourceControl`, e.g. to change its type or setpoints.
    ///
    /// Each list in the control must have one value per branch of the source, otherwise a `ValueError` is raised and
    /// the control is unchanged.
    pub fn set_control(&self, control: SourceControl) -> PyResult<()> {
        self.elem.borrow_mut().set_control(control.into()).map_err(PyValueError::new_err)
    }

    /// Set the voltage magnitude setpoints of a slack or PV source, one per branch, keeping its other setpoints.
    ///
    /// Raises a `ValueError`, leaving the control unchanged, if the source is PQ or the number of values is wrong.
    pub fn set_vmag(&self, vmag: Vec<f64>) -> PyResult<()> {
        self.elem.borrow_mut().set_vmag(vmag).map_err(PyValueError::new_err)
    }

    /// Set the voltage angle setpoints of a slack source, one per branch, keeping its magnitudes.
    ///
    /// Raises a `ValueError`, leaving the control unchanged, if the source isn't slack or the number of values is
    /// wrong.
    pub fn set_vang(&self, vang: Vec<f64>) -> PyResult<()> {
        self.elem.borrow_mut().set_vang(vang).map_err(PyValueError::new_err)
    }

    /// Set the real power setpoints of a PV source, one per branch, keeping its voltage magnitudes.
    ///
    /// Raises a `ValueError`, leaving the control unchanged, if the source isn't PV or the number of values is wrong.
    pub fn set_p(&self, p: Vec<f64>) -> PyResult<()> {
        self.elem.borrow_mut().set_p(p).map_err(PyValueError::new_err)
    }

    /// Set the complex power setpoints of a PQ source, one per branch.
    ///
    /// Raises a `ValueError`, leaving the control unchanged, if the source isn't PQ or the number of values is wrong.
    pub fn set_s(&self, s: Vec<c64>) -> PyResult<()> {
        self.elem.borrow_mut().set_s(s).map_err(PyValueError::new_err)
    }
}

#[cfg(test)]
mod tests {
    use crate::network::Phase;
    use super::*;
    use gr::PI;

    #[test]
    fn test_new_source() {
        let bts = vec![
            NodeId {b: "bus_1".to_string(), p: Phase::A},
            NodeId {b: "bus_1".to_string(), p: Phase::B},
            NodeId {b: "bus_1".to_string(), p: Phase::C},
        ];
        let branches = vec![(0, 1), (1, 2), (2, 0)];
        let source = Source::new_raw(
            "new_source", bts, branches,
            SourceControl::SL {vmag: vec![1.0, 1.0, 1.0], vang: vec![0.0, -2.0*PI/3.0, 2.0*PI/3.0]}, None
        );
        let source_ref = source.elem.borrow();
        assert!(source_ref.uid() == "new_source");
        assert!(source_ref.vmag_const() == vec![(0, 1.0), (1, 1.0), (2, 1.0)]);
    }
}

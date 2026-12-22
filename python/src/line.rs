use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3_stub_gen::derive::gen_stub_pymethods;

use ::griphos as gr;
use gr::{CooMat, ElementSpec, c64};
use crate::plumbing::element_subclass;
use crate::network::{Element, NodeId, node_ids_to_gr};

element_subclass!(
    /// A line element, with given branch admittance matrix, optionally including shunt branches (pi model).
    ///
    /// Args:
    ///     uid: the element ID
    ///     node_ids_0: list of NodeId containing (bus_id, phase) for terminals at the start of the line.
    ///     node_ids_1: list of NodeId containing (bus_id, phase) for terminals at the end of the line.
    ///     live_y_const: Branch admittance matrix, as `((i, j) value)` tuples. For an n phase line without a shunt,
    ///         this is n x n, for the series branches. With a shunt, it is 3n x 3n, for the series branches, then the
    ///         shunt branches from each phase at the start of the line to ground, then those at the end.
    ///     node_id_ground: Optional NodeId for the ground terminal; giving it means that the line has a shunt.
    ///
    /// Returns:
    ///     A new `Line` object.
    Line,
    gr::Line
);

impl Line {
    // Checks everything that would otherwise panic when the element is created.
    fn from_gr_line(
        uid: &str, gr_line: gr::Line, node_ids_0: Vec<NodeId>, node_ids_1: Vec<NodeId>, node_id_ground: Option<NodeId>
    ) -> Result<Self, String> {
        let n = gr_line.n_phases();
        if node_ids_0.len() != n || node_ids_1.len() != n {
            return Err(format!("A {n} phase line needs {n} node IDs at each end"));
        }
        gr_line.validate()?;
        let (gr_bts_0, gr_bts_1) = (node_ids_to_gr(node_ids_0), node_ids_to_gr(node_ids_1));
        let elem = match node_id_ground {
            Some(g) => gr_line.into_element_with_ground(uid, gr_bts_0, gr_bts_1, g.into()),
            None => gr_line.into_element(uid, gr_bts_0, gr_bts_1),
        };
        Ok(Line::from_typed(elem))
    }

    // Plain-Rust constructor: no PyO3 involved, enables testing within rust.
    pub fn new_raw(
        uid: &str,
        node_ids_0: Vec<NodeId>,
        node_ids_1: Vec<NodeId>,
        live_y_const: CooMat<c64>,
        node_id_ground: Option<NodeId>,
    ) -> Result<Self, String> {
        let gr_line = gr::Line::new(node_ids_0.len(), node_id_ground.is_some(), live_y_const);
        Self::from_gr_line(uid, gr_line, node_ids_0, node_ids_1, node_id_ground)
    }

    // Plain-Rust constructor: no PyO3 involved, enables testing within rust.
    pub fn new_raw_from_sym_seq(
        uid: &str,
        node_ids_0: Vec<NodeId>,
        node_ids_1: Vec<NodeId>,
        z_plus: c64,
        z_0: c64,
        n_phases: usize,
    ) -> Self {
        let gr_bts_0 = node_ids_to_gr(node_ids_0);
        let gr_bts_1 = node_ids_to_gr(node_ids_1);
        let elem = gr::Line::new_from_sym_seq(z_plus, z_0, n_phases)
            .expect("Problem constructing line")
            .into_element(uid, gr_bts_0, gr_bts_1);
        Line::from_typed(elem)
    }

    // Plain-Rust constructor: no PyO3 involved, enables testing within rust.
    #[allow(clippy::too_many_arguments)]
    pub fn new_raw_from_sym_seq_with_charging(
        uid: &str,
        node_ids_0: Vec<NodeId>,
        node_ids_1: Vec<NodeId>,
        z_plus: c64,
        z_0: c64,
        node_id_ground: NodeId,
        b_chg: f64,
        b0_chg: f64,
        n_phases: usize,
    ) -> Result<Self, String> {
        let gr_line = gr::Line::new_from_sym_seq_with_charging(z_plus, z_0, b_chg, b0_chg, n_phases)?;
        Self::from_gr_line(uid, gr_line, node_ids_0, node_ids_1, Some(node_id_ground))
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl Line {
    #[new]
    #[pyo3(signature = (uid, node_ids_0, node_ids_1, live_y_const, node_id_ground = None))]
    pub fn new(
        uid: &str,
        node_ids_0: Vec<NodeId>,
        node_ids_1: Vec<NodeId>,
        live_y_const: CooMat<c64>,
        node_id_ground: Option<NodeId>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(Self::new_raw(uid, node_ids_0, node_ids_1, live_y_const, node_id_ground)
            .map_err(PyValueError::new_err)?
            .into_initializer())
    }

    /// A line element, with given z0 and z+. z- is assumed to equal z+.
    ///
    /// Args:
    ///     uid: The element ID
    ///     node_ids_0: List of NodeId containing (bus_id, phase) for terminals at the start of the line.
    ///     node_ids_1: List of NodeId containing (bus_id, phase) for terminals at the end of the line.
    ///     z_plus: the positive (also negative) sequence impedance.
    ///     z_0: the zero sequence impedance.
    ///
    /// Returns:
    ///     A new `Line` object.
    #[staticmethod]
    pub fn new_from_sym_seq<'py>(
        py: Python<'py>,
        uid: &str,
        node_ids_0: Vec<NodeId>,
        node_ids_1: Vec<NodeId>,
        z_plus: c64,
        z_0: c64,
        n_phases: usize
    ) -> PyResult<Bound<'py, Self>> {
        Bound::new(
            py,
            Self::new_raw_from_sym_seq(uid, node_ids_0, node_ids_1, z_plus, z_0, n_phases).into_initializer()
        )
    }

    /// A line element, with given z0 and z+ (z- is assumed to equal z+), and total charging susceptances b_chg
    /// (positive sequence) and b0_chg (zero sequence), half of which is at each end.
    ///
    /// Args:
    ///     uid: The element ID
    ///     node_ids_0: List of NodeId containing (bus_id, phase) for terminals at the start of the line.
    ///     node_ids_1: List of NodeId containing (bus_id, phase) for terminals at the end of the line.
    ///     z_plus: the positive (also negative) sequence impedance.
    ///     z_0: the zero sequence impedance.
    ///     node_id_ground: NodeId for the ground terminal, which the charging susceptance is connected to.
    ///     b_chg: the total positive sequence charging susceptance.
    ///     b0_chg: the total zero sequence charging susceptance.
    ///
    /// Returns:
    ///     A new `Line` object.
    #[staticmethod]
    #[allow(clippy::too_many_arguments)]
    pub fn new_from_sym_seq_with_charging<'py>(
        py: Python<'py>,
        uid: &str,
        node_ids_0: Vec<NodeId>,
        node_ids_1: Vec<NodeId>,
        z_plus: c64,
        z_0: c64,
        node_id_ground: NodeId,
        b_chg: f64,
        b0_chg: f64,
        n_phases: usize,
    ) -> PyResult<Bound<'py, Self>> {
        let line = Self::new_raw_from_sym_seq_with_charging(
            uid, node_ids_0, node_ids_1, z_plus, z_0, node_id_ground, b_chg, b0_chg, n_phases
        ).map_err(PyValueError::new_err)?;
        Bound::new(py, line.into_initializer())
    }
}

#[cfg(test)]
mod tests {
    use crate::network::Phase;
    use gr::c;
    use super::*;

    #[test]
    fn test_new_line() {
        let bts0 = vec![NodeId {b: "bus_1".to_string(), p: Phase::A}];
        let bts1 = vec![NodeId {b: "bus_2".to_string(), p: Phase::A}];
        let y_const = vec![((0, 0), c!(1.0, 0.0))];
        let line = Line::new_raw("new_line", bts0, bts1, y_const.clone(), None).unwrap();
        let line_ref = line.elem.borrow();
        assert!(line_ref.uid() == "new_line");
        assert!(line_ref.y_const() == y_const);
        assert!(line_ref.i_const().is_empty());
        assert!(line_ref.s_const().is_empty());
    }
}

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3_stub_gen::derive::gen_stub_pymethods;

use ::griphos as gr;
use gr::{CooMat, ElementSpec, c64};
use crate::plumbing::element_subclass;
use crate::network::{Element, NodeId, node_ids_to_gr};

element_subclass!(
    /// A generic, non-specialized element.
    ///
    /// Can be used to directly specify any combination of `y_const`, `i_const`, `s_const`, ...
    ///
    /// Args:
    ///     uid: The ID of the element.
    ///     node_ids: list of NodeId containing (bus_id, phase) for terminals.
    ///     branches: Start and end terminals of each branch (current path) in the element.
    ///     live_y_const: The optional constant Y branch impedance matrix, as `((i, j), value)` tuples.
    ///     live_i_const: The optional constant I branch impedance vector, as `(i, value)` tuples.
    ///     live_s_const: The optional constant S branch impedance vector, as `(i, value)` tuples.
    ///     live_vmag_const: The optional controlled constant voltage magnitude vector, as `(i, value)` tuples.
    ///     live_vang_const: The optional controlled constant voltage angle vector, as `(i, value)` tuples.
    ///     live_copper_plate: The groups of copper-plated (shorted) terminal indices; each group of terminals is
    ///         shorted.
    ///     live_grounding: The grounded terminal indices.
    ///
    /// Returns:
    ///     A new `GenericElement` object.
    GenericElement,
    gr::GenericElement
);

impl GenericElement {
    // Plain-Rust constructor: no PyO3 involved, enables testing within rust.
    #[allow(clippy::too_many_arguments)]
    pub fn new_raw(
        uid: &str,
        node_ids: Vec<NodeId>,
        branches: Vec<(usize, usize)>,
        live_y_const: Option<CooMat<c64>>,
        live_i_const: Option<Vec<(usize, c64)>>,
        live_s_const: Option<Vec<(usize, c64)>>,
        live_vmag_const: Option<Vec<(usize, f64)>>,
        live_vang_const: Option<Vec<(usize, f64)>>,
        live_copper_plate: Option<Vec<Vec<usize>>>,
        live_grounding: Option<Vec<usize>>,
    ) -> Result<Self, String> {
        let gr_generic_element = gr::GenericElement::new(node_ids.len(), branches)
            .with_live_y_const(live_y_const.unwrap_or_default())
            .with_live_i_const(live_i_const.unwrap_or_default())
            .with_live_s_const(live_s_const.unwrap_or_default())
            .with_live_vmag_const(live_vmag_const.unwrap_or_default())
            .with_live_vang_const(live_vang_const.unwrap_or_default())
            .with_live_copper_plate(live_copper_plate.unwrap_or_default())
            .with_live_grounding(live_grounding.unwrap_or_default());
        gr_generic_element.validate()?;
        let gr_bts = node_ids_to_gr(node_ids);
        let elem = gr_generic_element.into_element(uid, gr_bts);
        Ok(GenericElement::from_typed(elem))
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl GenericElement {
    #[new]
    #[pyo3(signature = (
        uid, node_ids, branches, live_y_const = None, live_i_const = None, live_s_const = None, live_vmag_const = None,
        live_vang_const = None, live_copper_plate = None, live_grounding = None
    ))]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        uid: &str,
        node_ids: Vec<NodeId>,
        branches: Vec<(usize, usize)>,
        live_y_const: Option<CooMat<c64>>,
        live_i_const: Option<Vec<(usize, c64)>>,
        live_s_const: Option<Vec<(usize, c64)>>,
        live_vmag_const: Option<Vec<(usize, f64)>>,
        live_vang_const: Option<Vec<(usize, f64)>>,
        live_copper_plate: Option<Vec<Vec<usize>>>,
        live_grounding: Option<Vec<usize>>,
    ) -> PyResult<PyClassInitializer<Self>> {
        Ok(Self::new_raw(
            uid, node_ids, branches, live_y_const, live_i_const, live_s_const, live_vmag_const, live_vang_const,
            live_copper_plate, live_grounding
        ).map_err(PyValueError::new_err)?.into_initializer())
    }

    /// The constant branch admittance matrix, as `((i, j), value)` tuples.
    ///
    /// This applies when the element is live, regardless of whether it is live at the moment; `y_const` gives the
    /// value currently in effect, which is empty when it isn't live.
    #[getter]
    pub fn live_y_const(&self) -> CooMat<c64> {
        self.elem.borrow().live_y_const()
    }

    /// Set the constant branch admittance matrix, as `((i, j), value)` tuples.
    #[setter]
    pub fn set_live_y_const(&self, y_const: CooMat<c64>) -> PyResult<()> {
        self.elem.borrow_mut().set_live_y_const(y_const).map_err(PyValueError::new_err)
    }

    /// The constant branch current vector, as `(i, value)` tuples.
    ///
    /// This applies when the element is live, regardless of whether it is live at the moment; `i_const` gives the
    /// value currently in effect, which is empty when it isn't live.
    #[getter]
    pub fn live_i_const(&self) -> Vec<(usize, c64)> {
        self.elem.borrow().live_i_const()
    }

    /// Set the constant branch current vector, as `(i, value)` tuples.
    #[setter]
    pub fn set_live_i_const(&self, i_const: Vec<(usize, c64)>) -> PyResult<()> {
        self.elem.borrow_mut().set_live_i_const(i_const).map_err(PyValueError::new_err)
    }

    /// The constant branch complex power vector, as `(i, value)` tuples.
    ///
    /// This applies when the element is live, regardless of whether it is live at the moment; `s_const` gives the
    /// value currently in effect, which is empty when it isn't live.
    #[getter]
    pub fn live_s_const(&self) -> Vec<(usize, c64)> {
        self.elem.borrow().live_s_const()
    }

    /// Set the constant branch complex power vector, as `(i, value)` tuples.
    #[setter]
    pub fn set_live_s_const(&self, s_const: Vec<(usize, c64)>) -> PyResult<()> {
        self.elem.borrow_mut().set_live_s_const(s_const).map_err(PyValueError::new_err)
    }

    /// The controlled constant branch voltage magnitudes, as `(i, value)` tuples.
    ///
    /// This applies when the element is live, regardless of whether it is live at the moment; `vmag_const` gives the
    /// value currently in effect, which is empty when it isn't live.
    #[getter]
    pub fn live_vmag_const(&self) -> Vec<(usize, f64)> {
        self.elem.borrow().live_vmag_const()
    }

    /// Set the controlled constant branch voltage magnitudes, as `(i, value)` tuples.
    #[setter]
    pub fn set_live_vmag_const(&self, vmag_const: Vec<(usize, f64)>) -> PyResult<()> {
        self.elem.borrow_mut().set_live_vmag_const(vmag_const).map_err(PyValueError::new_err)
    }

    /// The controlled constant branch voltage angles, as `(i, value)` tuples.
    ///
    /// This applies when the element is live, regardless of whether it is live at the moment; `vang_const` gives the
    /// value currently in effect, which is empty when it isn't live.
    #[getter]
    pub fn live_vang_const(&self) -> Vec<(usize, f64)> {
        self.elem.borrow().live_vang_const()
    }

    /// Set the controlled constant branch voltage angles, as `(i, value)` tuples.
    #[setter]
    pub fn set_live_vang_const(&self, vang_const: Vec<(usize, f64)>) -> PyResult<()> {
        self.elem.borrow_mut().set_live_vang_const(vang_const).map_err(PyValueError::new_err)
    }
}

#[cfg(test)]
mod tests {
    use crate::network::Phase;
    use gr::c;
    use super::*;

    #[test]
    fn test_new_generic_element() {
        let bts = vec![
            NodeId {b: "bus_1".to_string(), p: Phase::N},
            NodeId {b: "bus_1".to_string(), p: Phase::A},
            NodeId {b: "bus_1".to_string(), p: Phase::B},
            NodeId {b: "bus_1".to_string(), p: Phase::C},
        ];
        let branches = vec![(0, 1), (0, 2), (0, 3)];
        let y_const = vec![
            ((0, 0), c!(1.0, 0.0)),
            ((1, 1), c!(1.0, 0.0)),
            ((2, 2), c!(1.0, 0.0)),
        ];
        let i_const = vec![
            (0, c!(1.0, 0.0)),
            (1, c!(1.0, 0.0)),
            (2, c!(1.0, 0.0)),
        ];
        let s_const = vec![
            (0, c!(1.0, 0.0)),
            (1, c!(1.0, 0.0)),
            (2, c!(1.0, 0.0)),
        ];
        let vmag_const = vec![
            (0, 1.0),
            (1, 1.0),
            (2, 1.0),
        ];

        let generic_element = GenericElement::new_raw(
            "new_generic_element", bts, branches, Some(y_const.clone()), Some(i_const.clone()), Some(s_const.clone()),
            Some(vmag_const.clone()), None, None, None
        ).unwrap();
        let ge_ref = generic_element.elem.borrow();
        assert!(ge_ref.uid() == "new_generic_element");
        assert!(ge_ref.y_const() == y_const);
        assert!(ge_ref.i_const() == i_const);
        assert!(ge_ref.s_const() == s_const);
        assert!(ge_ref.vmag_const() == vmag_const);
        assert!(ge_ref.grounding().is_empty());
        assert!(ge_ref.copper_plate().is_empty());
    }
}

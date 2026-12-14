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
    ///     y_const: The optional constant Y branch impedance matrix, as `((i, j), value)` tuples.
    ///     i_const: The optional constant I branch impedance vector, as `(i, value)` tuples.
    ///     s_const: The optional constant S branch impedance vector, as `(i, value)` tuples.
    ///     vmag_const: The optional controlled constant voltage magnitude vector, as `(i, value)` tuples.
    ///     vang_const: The optional controlled constant voltage angle vector, as `(i, value)` tuples.
    ///     copper_plate: The groups of copper-plated (shorted) terminal indices; each group of terminals is shorted.
    ///     grounding: The grounded terminal indices.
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
        y_const: Option<CooMat<c64>>,
        i_const: Option<Vec<(usize, c64)>>,
        s_const: Option<Vec<(usize, c64)>>,
        vmag_const: Option<Vec<(usize, f64)>>,
        vang_const: Option<Vec<(usize, f64)>>,
        copper_plate: Option<Vec<Vec<usize>>>,
        grounding: Option<Vec<usize>>,
    ) -> Self {
        let gr_generic_element = gr::GenericElement::new(
            node_ids.len(),
            branches,
            y_const.unwrap_or_default(),
            i_const.unwrap_or_default(),
            s_const.unwrap_or_default(),
            vmag_const.unwrap_or_default(),
            vang_const.unwrap_or_default(),
            copper_plate.unwrap_or_default(),
            grounding.unwrap_or_default(),
        );
        let gr_bts = node_ids_to_gr(node_ids);
        let elem = gr_generic_element.into_element(uid, gr_bts);
        GenericElement::from_typed(elem)
    }

    // Set a field of the element, restoring its old value if the element is then invalid (e.g. a branch index is out
    // of range).
    fn update<T>(&self, field: impl Fn(&mut gr::GenericElement) -> &mut T, value: T) -> PyResult<()> {
        let mut elem = self.elem.borrow_mut();
        let old = std::mem::replace(field(&mut elem), value);
        if let Err(msg) = elem.validate() {
            *field(&mut elem) = old;
            return Err(PyValueError::new_err(msg));
        }
        Ok(())
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl GenericElement {
    #[new]
    #[pyo3(signature = (
        uid, node_ids, branches, y_const = None, i_const = None, s_const = None, vmag_const = None,
        vang_const = None, copper_plate = None, grounding = None
    ))]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        uid: &str,
        node_ids: Vec<NodeId>,
        branches: Vec<(usize, usize)>,
        y_const: Option<CooMat<c64>>,
        i_const: Option<Vec<(usize, c64)>>,
        s_const: Option<Vec<(usize, c64)>>,
        vmag_const: Option<Vec<(usize, f64)>>,
        vang_const: Option<Vec<(usize, f64)>>,
        copper_plate: Option<Vec<Vec<usize>>>,
        grounding: Option<Vec<usize>>,
    ) -> PyClassInitializer<Self> {
        Self::new_raw(
            uid, node_ids, branches, y_const, i_const, s_const, vmag_const, vang_const, copper_plate, grounding
        ).into_initializer()
    }

    /// The constant branch admittance matrix, as `((i, j), value)` tuples.
    #[getter]
    pub fn y_const(&self) -> CooMat<c64> {
        self.elem.borrow().y_const.clone()
    }

    /// Set the constant branch admittance matrix, as `((i, j), value)` tuples.
    #[setter]
    pub fn set_y_const(&self, y_const: CooMat<c64>) -> PyResult<()> {
        self.update(|ge| &mut ge.y_const, y_const)
    }

    /// The constant branch current vector, as `(i, value)` tuples.
    #[getter]
    pub fn i_const(&self) -> Vec<(usize, c64)> {
        self.elem.borrow().i_const.clone()
    }

    /// Set the constant branch current vector, as `(i, value)` tuples.
    #[setter]
    pub fn set_i_const(&self, i_const: Vec<(usize, c64)>) -> PyResult<()> {
        self.update(|ge| &mut ge.i_const, i_const)
    }

    /// The constant branch complex power vector, as `(i, value)` tuples.
    #[getter]
    pub fn s_const(&self) -> Vec<(usize, c64)> {
        self.elem.borrow().s_const.clone()
    }

    /// Set the constant branch complex power vector, as `(i, value)` tuples.
    #[setter]
    pub fn set_s_const(&self, s_const: Vec<(usize, c64)>) -> PyResult<()> {
        self.update(|ge| &mut ge.s_const, s_const)
    }

    /// The controlled constant branch voltage magnitudes, as `(i, value)` tuples.
    #[getter]
    pub fn vmag_const(&self) -> Vec<(usize, f64)> {
        self.elem.borrow().vmag_const.clone()
    }

    /// Set the controlled constant branch voltage magnitudes, as `(i, value)` tuples.
    #[setter]
    pub fn set_vmag_const(&self, vmag_const: Vec<(usize, f64)>) -> PyResult<()> {
        self.update(|ge| &mut ge.vmag_const, vmag_const)
    }

    /// The controlled constant branch voltage angles, as `(i, value)` tuples.
    #[getter]
    pub fn vang_const(&self) -> Vec<(usize, f64)> {
        self.elem.borrow().vang_const.clone()
    }

    /// Set the controlled constant branch voltage angles, as `(i, value)` tuples.
    #[setter]
    pub fn set_vang_const(&self, vang_const: Vec<(usize, f64)>) -> PyResult<()> {
        self.update(|ge| &mut ge.vang_const, vang_const)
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
        );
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

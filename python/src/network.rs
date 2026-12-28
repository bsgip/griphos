use pyo3::prelude::*;
use pyo3::exceptions::{PyIndexError, PyValueError};
use pyo3::types::PyType;
use pyo3_stub_gen::derive::{gen_stub_pymethods};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use ::griphos as gr;
use gr::{CooMat, c64, IntoShared, Shared};

use crate::connector::Connector;
use crate::generic_element::GenericElement;
use crate::grounding::Grounding;
use crate::line::Line;
use crate::load::Load;
use crate::plumbing::{py_enum, py_handle_wrapper, py_value, py_wrapper};
use crate::source::Source;
use crate::transformer::Transformer;

py_enum!(
    /// Encodes the state of a switch if present, or the lack of any switch.
    SwitchState,
    gr::SwitchState { NoSwitch, Closed, Open }
);

py_enum!(
    /// Line or bus phase: A, B, C or N, or a numbered variant of one of them (e.g. A1 or N2), for additional
    /// conductors of the same kind (e.g. several neutrals) at a bus.
    ///
    /// A, B, C are assumed to form a positive sequence, and N is assumed to be a (possibly grounded) neutral. A
    /// numbered variant behaves like its unnumbered phase.
    Phase,
    gr::Phase { A, B, C, N, A1, B1, C1, N1, A2, B2, C2, N2, A3, B3, C3, N3 }
);

py_value!(
    /// A bus UID / phase pair, that together serve to identify a single bus node.
    NodeId,
    gr::NodeId {
        /// Bus uid.
        pub b: String,
        /// Phase.
        pub p: Phase,
    }
);

/// Create a bus node id from a bus uid and a phase.
#[pyo3_stub_gen::derive::gen_stub_pyfunction]
#[pyfunction]
pub fn nd_id(b: String, p: Phase) -> NodeId {
    NodeId { b, p }
}

/// Utility function to map a Vec of NodeIds to griphos equivalent.
pub(crate) fn node_ids_to_gr(node_ids: Vec<NodeId>) -> Vec<gr::NodeId> {
    node_ids.into_iter().map(|x| x.into()).collect()
}

py_value!(
    /// An element UID / branch index pair, that together serve to identify a particular branch of a particular element.
    BranchId,
    gr::BranchId {
        /// Element uid.
        pub e: String,
        /// Branch index.
        pub b: usize,
    }
);

/// A branch of an element: a current path between two of its terminals.
#[pyo3_stub_gen::derive::gen_stub_pyclass]
#[pyclass(module = "griphos", unsendable)]
pub struct Branch {
    elem: gr::Element, // shared handle, same type as `Element.inner`
    idx: usize,
}

impl Branch {
    pub(crate) fn out_of_range() -> PyErr {
        PyIndexError::new_err("branch index out of range")
    }

    fn with<R>(&self, f: impl FnOnce(gr::Branch<'_>) -> R) -> PyResult<R> {
        let e = self.elem.borrow(); // placeholder: however gr::Element exposes shared access
        let b = e.branch(self.idx).ok_or_else(Self::out_of_range)?;
        Ok(f(b))
    }

    fn with_mut<R>(&self, f: impl FnOnce(gr::BranchMut<'_>) -> R) -> PyResult<R> {
        let mut e = self.elem.borrow_mut(); // placeholder: exclusive access
        let b = e.branch_mut(self.idx).ok_or_else(Self::out_of_range)?;
        Ok(f(b))
    }
}

#[pyo3_stub_gen::derive::gen_stub_pymethods]
#[pymethods]
impl Branch {
    /// The start and end terminal indices of the branch.
    #[getter]
    fn term_idxs(&self) -> PyResult<(usize, usize)> {
        self.with(|b| b.term_idxs().clone())
    }

    /// The bus nodes connected to the start and end terminals of the branch.
    #[getter]
    fn node_ids(&self) -> PyResult<(NodeId, NodeId)> {
        self.with(|b| (b.node_ids().0.clone().into(), b.node_ids().1.clone().into()))
    }

    /// The branch voltage, i.e. the start terminal voltage minus the end terminal voltage.
    #[getter]
    fn v(&self) -> PyResult<c64> {
        self.with(|b| b.v())
    }

    #[setter]
    fn set_v(&self, v: c64) -> PyResult<()> {
        self.with_mut(|mut b| b.set_v(v))
    }

    /// The branch current, flowing from the start terminal to the end terminal.
    #[getter]
    fn i(&self) -> PyResult<c64> {
        self.with(|b| b.i())
    }

    #[setter]
    fn set_i(&self, i: c64) -> PyResult<()> {
        self.with_mut(|mut b| b.set_i(i))
    }
}

py_wrapper!(
    /// A bus is a collection of one or more nodes, each distinguished by a different phase.
    Bus,
    gr::Bus
);

#[gen_stub_pymethods]
#[pymethods]
impl Bus {
    #[new]
    fn new(uid: &str, phases: Vec<Phase>, v_base: f64) -> Bus {
        Bus {
            inner: gr::Bus::new(uid, phases.into_iter().map(|x| x.into()).collect(), v_base).into_shared()
        }
    }

    /// Unique ID
    #[getter]
    fn uid(&self) -> String {
        self.inner.borrow().uid().to_string()
    }

    /// Base voltage in chosen units.
    #[getter]
    fn v_base(&self) -> f64 {
        self.inner.borrow().v_base()
    }

    /// The phases of each bus node.
    fn phases(&self) -> Vec<Phase> {
        self.inner.borrow().nodes().map(|nd| Phase::from(nd.phase())).collect()
    }

    /// The complex voltages of each bus node.
    fn vs(&self) -> Vec<c64> {
        self.inner.borrow().nodes().map(|nd| nd.v()).collect()
    }

    /// Set the complex voltages of each bus node.
    fn set_vs(&self, vs: Vec<c64>) {
        for (nd, v) in self.inner.borrow_mut().nodes_mut().zip(vs) {
            nd.set_v(v);
        }
    }

    fn __str__(&self) -> String {
        format!("{:?}", &self.inner.borrow())
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other.cast::<Bus>().is_ok_and(|o| Rc::ptr_eq(&self.inner, &o.borrow().inner))
    }

    fn __hash__(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.inner.borrow().uid().hash(&mut hasher);
        hasher.finish()
    }
}

py_handle_wrapper!(
    /// An element is a set of current carrying connections netween terminals. It can include several different types of
    /// connection, such as constant y or constant s.
    Element,
    gr::Element, subclass
);

// Wrap an element as an instance of its specific Python class (e.g. `Load`), or `Element` if there is none.
fn typed_element<'py>(py: Python<'py>, elem: &gr::Element) -> PyResult<Bound<'py, Element>> {
    macro_rules! try_types {
        ($($t:ty),*) => {
            $(
                if let Some(x) = <$t>::try_from_elem(elem) {
                    return Ok(x.into_py_object(py)?.into_bound(py).into_super());
                }
            )*
        };
    }
    try_types!(Connector, GenericElement, Grounding, Line, Load, Source, Transformer);
    Bound::new(py, Element { inner: elem.clone() })
}

#[gen_stub_pymethods]
#[pymethods]
impl Element {
    /// The element's ID.
    #[getter]
    fn uid(&self) -> String {
        self.inner.borrow().uid().to_string()
    }

    /// The element's type string.
    #[getter]
    fn element_type(&self) -> String {
        self.inner.borrow().element_type().to_string()
    }

    /// The number of terminals on the element.
    ///
    /// Each terminal connects to a bus node i.e. a single phase of a bus.
    #[getter]
    pub fn n_terms(&self) -> usize {
        self.inner.borrow().n_terms()
    }

    /// The number of branches in the element.
    ///
    /// Each branch is a current path between two of the element's terminals.
    #[getter]
    pub fn n_branches(&self) -> usize {
        self.inner.borrow().n_branches()
    }

    /// The start and end terminals of each branch.
    ///
    /// Each branch is a current path between two of the element's terminals.
    pub fn branch_wiring(&self) -> Vec<(usize, usize)> {
        self.inner.borrow().branch_wiring()
    }

    /// Is the element live (functioning).
    ///
    /// Reasons for not being live could be that it is not in service, or that
    /// its switch state is not closed.
    #[getter]
    pub fn is_live(&self) -> bool {
        self.inner.borrow().is_live()
    }

    /// Is the element in service.
    #[getter]
    pub fn is_in_service(&self) -> bool {
        self.inner.borrow().is_in_service()
    }

    /// Set whether the element is in service.
    #[setter]
    pub fn set_is_in_service(&self, is_in_service: bool) {
        self.inner.borrow_mut().set_is_in_service(is_in_service)
    }

    /// The branches of the element; empty if the element is not live.
    pub fn branches(&self) -> Vec<Branch> {
        (0..self.inner.borrow().n_branches()).map(|idx| Branch { elem: self.inner.clone(), idx }).collect()
    }

    /// The constant branch impedance matrix of the element.
    ///
    /// Specified as a list of nonzero elements, ((branch_idx_i, branch_idx_j), value)
    pub fn y_const(&self) -> CooMat<c64> {
        self.inner.borrow().y_const()
    }

    /// The constant branch current vector of the element.
    ///
    /// Specified as a list of nonzero elements, (branch_idx, value)
    pub fn i_const(&self) -> Vec<(usize, c64)> {
        self.inner.borrow().i_const()
    }

    /// The constant branch complex power vector of the element.
    ///
    /// Specified as a list of nonzero elements, (branch_idx, value)
    pub fn s_const(&self) -> Vec<(usize, c64)> {
        self.inner.borrow().s_const()
    }

    /// The controlled constant voltage magnitude vector of the element.
    ///
    /// Specified as a list of nonzero elements, (branch_idx, value)
    pub fn vmag_const(&self) -> Vec<(usize, f64)> {
        self.inner.borrow().vmag_const()
    }

    /// The controlled constant voltage angle vector of the element.
    ///
    /// Specified as a list of nonzero elements, (branch_idx, value)
    pub fn vang_const(&self) -> Vec<(usize, f64)> {
        self.inner.borrow().vang_const()
    }

    /// The copperplated terminals of the element.
    ///
    /// Specified as a list of copperplated terminal groups, each group being a list of terminal indices.
    pub fn copper_plate(&self) -> Vec<Vec<usize>> {
        self.inner.borrow().copper_plate()
    }

    /// The grounded terminals of the element.
    pub fn grounding(&self) -> Vec<usize> {
        self.inner.borrow().grounding()
    }

    fn __str__(&self) -> String {
        format!("{}", self.inner.borrow())
    }

    fn __eq__(&self, other: &Bound<'_, PyAny>) -> bool {
        other.cast::<Element>().is_ok_and(|o| self.inner.ptr_eq(&o.borrow().inner))
    }

    fn __hash__(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.inner.borrow().uid().hash(&mut hasher);
        hasher.finish()
    }
}

py_wrapper!(
    /// A Network represents an entire electricity network.
    ///
    /// Returns:
    ///     An empty Network object.
    Network,
    gr::Network
);

impl Network {
    pub(crate) fn new_with_inner(inner: gr::Network) -> Network {
        Network { inner: inner.into_shared() }
    }
}

#[gen_stub_pymethods]
#[pymethods]
impl Network {
    #[new]
    pub fn new() -> Network {
        Network::new_with_inner(gr::Network::new())
    }

    /// The number of `Bus`es in the network.
    #[getter]
    fn n_buses(&self) -> usize {
        self.inner.borrow().n_buses()
    }

    /// The `Bus`es in the network.
    fn buses(&self) -> Vec<Bus> {
        self.inner.borrow().buses().map(|b| Bus {inner: b.clone()}).collect()
    }

    /// The `Bus` with given uid in the network.
    ///
    /// Args:
    ///     uid: The ID of the returned bus.
    /// Returns:
    ///     The `Bus` object for the bus with the given ID.
    fn bus(&self, uid: &str) -> Option<Bus> {
        self.inner.borrow().bus(uid)
            .map(|inner| Bus { inner: inner.clone() })
    }

    /// The `Bus` with given index in the network.
    ///
    /// Args:
    ///     i: The index of the returned bus.
    /// Returns:
    ///     The `Bus` object for the bus with the given index.
    fn bus_i(&self, i: usize) -> Option<Bus> {
        self.inner.borrow().bus_i(i)
            .map(|inner| Bus { inner: inner.clone() })
    }

    /// The number of `Element`s in the network.
    #[getter]
    fn n_elements(&self) -> usize {
        self.inner.borrow().n_elements()
    }

    /// The `Element`s in the network, each as an instance of its specific type, e.g. `Load`.
    fn elements<'py>(&self, py: Python<'py>) -> PyResult<Vec<Bound<'py, Element>>> {
        self.inner.borrow().elements().map(|e| typed_element(py, &e)).collect()
    }

    /// The `Element` with given uid in the network.
    ///
    /// Args:
    ///     uid: The ID of the returned element.
    /// Returns:
    ///     The element with the given ID, as an instance of its specific type, e.g. `Load`.
    fn element<'py>(&self, py: Python<'py>, uid: &str) -> PyResult<Option<Bound<'py, Element>>> {
        self.inner.borrow().element(uid).map(|e| typed_element(py, &e)).transpose()
    }

    /// The `Element` with given index in the network.
    ///
    /// Args:
    ///     i: The index of the returned element.
    /// Returns:
    ///     The element with the given index, as an instance of its specific type, e.g. `Load`.
    fn element_i<'py>(&self, py: Python<'py>, i: usize) -> PyResult<Option<Bound<'py, Element>>> {
        self.inner.borrow().element_i(i).map(|e| typed_element(py, &e)).transpose()
    }

    /// The `Element`s in the network of the given type.
    ///
    /// Args:
    ///     cls: The element class, e.g. `Transformer`.
    /// Returns:
    ///     The elements of that type, as instances of `cls`.
    fn elements_of_type<'py>(&self, py: Python<'py>, cls: &Bound<'_, PyType>) -> PyResult<Vec<Bound<'py, Element>>> {
        let mut result = Vec::new();
        for elem in self.inner.borrow().elements() {
            let obj = typed_element(py, &elem)?;
            if obj.is_instance(cls)? {
                result.push(obj);
            }
        }
        Ok(result)
    }

    /// Add a bus to the network.
    ///
    /// Args:
    ///     bus: The bus to add.
    /// Returns:
    ///     The same `bus`, which is now part of the network.
    fn add_bus<'py>(&self, bus: Bound<'py, Bus>) -> PyResult<Bound<'py, Bus>> {
        // Python can't move `bus` into the network, so instead point it at the network's copy.
        let gr_bus = bus.borrow().inner.borrow().clone();
        let shared = self.inner.borrow_mut().add_bus(gr_bus).map_err(PyValueError::new_err)?;
        bus.borrow_mut().inner = shared;
        Ok(bus)
    }

    /// Add an element to the network.
    ///
    /// Args:
    ///     element: The element to add, e.g. a `Line` or `Load`.
    /// Returns:
    ///     The same `element`, which is now part of the network.
    fn add_element<'py>(&self, element: Bound<'py, Element>) -> PyResult<Bound<'py, Element>> {
        let inner = element.borrow().inner.clone();
        self.inner.borrow_mut().add_element(inner).map_err(PyValueError::new_err)?;
        Ok(element)
    }

    fn __str__(&self) -> String {
        format!("{}", self.inner.borrow())
    }
}

// KLUDGE-ish: generate stubs involging &mut Network.
impl pyo3_stub_gen::PyStubType for &mut Network {
    fn type_input() -> pyo3_stub_gen::TypeInfo {
        <Network as pyo3_stub_gen::PyStubType>::type_input()
    }
    fn type_output() -> pyo3_stub_gen::TypeInfo {
        <Network as pyo3_stub_gen::PyStubType>::type_output()
    }
}

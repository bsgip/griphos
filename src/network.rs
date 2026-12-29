//! Network modelling.
//!
//! [`Network`]s comprise a list of [`Bus`]es and a list of [`Element`]s.
//!
//! Buses are nodes of the network, and consist of one or more blobs or bars of conductor with negligible resistance,
//! the bus nodes, or [`Node`]s. [`Node`]s contain a [`Phase`] label and a voltage. Each [`Node`] is
//! uniquely labelled by a [`NodeId`], recording the bus's UID and the phase.
//!
//! [`Bus`]es are connected together by [`Element`]s of various types, which provide conductive pathways (termed
//! *branches* in griphos) between pairs of bus nodes. Each [`Element`] has a given number of *terminals* (connection
//! points), and is connected to the [`Network`] by assigning to each terminal a particular [`NodeId`]. Each of the
//! element's branches then provides a conductive pathway between a start terminal and an end terminal.
//!
//! For example, a three phase line with no neutral wire will have six terminals: three at the start of the line, and
//! three at the end. It will have three branches, each corresponding to a wire of the line. For the griphos terminal
//! ordering found in [`Line`](crate::Line) elements, the first branch will connect terminal 0 to terminal 3, the second
//! will connect terminal 1 to terminal 4, and the third will connect terminal 2 to terminal 5. Thus the [`Element`]'s
//! branches can be specified as `[(0, 3), (1, 4), (2, 5)]`
//!
//! The impedance of an [`Element`]'s branches can depend in various ways on their voltage drops. For example, there can
//! be a constant admittance (*y_const*) relationship, or a constant complex power (*s_const*) component. In addition,
//! they can apply voltage control across some or all of their branches, or ground some or all of their terminals.
//!
//! The configuration and behaviour of the element with respect to its terminals and branches is governed by the
//! *element type*. This is technically handled by [`Element`] being a handle to an object that contains a private
//! dynamic `spec` member, implementing a special [`ElementSpec`] trait. There are several such structs that implemet
//! [`ElementSpec`], such as [`Line`](crate::Line) and [`Transformer`](crate::Transformer) and each [`Element`] derives
//! its polymorphic behaviour from its own particular [`ElementSpec`], be it a line, transformer, or whatever.
//!
//! To access the specialised behaviour of an element (for example, the taps of a transformer element), we can, for
//! example downcast a bare [`Element`] to an [`Element`]`<`[`Transformer`](crate::Transformer)`>`. They are both
//! handles to the same underlying object, but the latter gives access to all the transformer specific internals.
//!
//! # Examples
//!
//! <details>
//! <summary>Network tutorial example</summary>
//!
//! ```
#![allow(clippy::needless_doctest_main)]
#![doc = include_str!("../examples/network_tutorial.rs")]
//! ```
//! </details>

use std::any::Any;
use std::collections::HashSet;
use std::fmt;
use std::fmt::Display;
use std::hash::{BuildHasher, Hash, Hasher};
use std::ops::{Deref, DerefMut};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU64, Ordering};
use std::vec::Vec;

use indexmap::map::Entry;
use indexmap::{IndexMap};

use serde::ser::SerializeStruct;
use serde::Serialize;

use crate::foundation::*;

/// Encodes the state of a switch if present, or the lack of any switch.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum SwitchState {
    /// There is no switch.
    NoSwitch,
    /// There is a switch and it is closed (on).
    Closed,
    /// There is a switch and it is open (off).
    Open,
}

impl_g_serialize!(SwitchState);

impl fmt::Display for SwitchState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Remove quotation marks
        let s = serde_json::to_string(self).map_err(|_| fmt::Error)?;
        write!(f, "{}", &s[1..s.len()-1])
    }
}

/// Line or bus phase: A, B, C or N, or a numbered variant of one of them (e.g. A1 or N2), for additional conductors of
/// the same kind (e.g. several neutrals) at a bus.
///
/// A, B, C are assumed to form a positive sequence, and N is assumed to be a (possibly grounded) neutral. A numbered
/// variant behaves like its unnumbered phase (see [`kind`](Phase::kind)).
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum Phase {
    A, B, C, N,
    A1, B1, C1, N1,
    A2, B2, C2, N2,
    A3, B3, C3, N3,
}

impl Phase {
    /// Returns the unnumbered phase, A, B, C or N, that this phase is a variant of.
    pub fn kind(&self) -> Phase {
        match self {
            Phase::A | Phase::A1 | Phase::A2 | Phase::A3 => Phase::A,
            Phase::B | Phase::B1 | Phase::B2 | Phase::B3 => Phase::B,
            Phase::C | Phase::C1 | Phase::C2 | Phase::C3 => Phase::C,
            Phase::N | Phase::N1 | Phase::N2 | Phase::N3 => Phase::N,
        }
    }

    /// Returns the standard phase angle of a phase, assuming ABC form a positive sequence set and A is the reference.
    ///
    /// N is arbitrarily assumed to have a standard phase angle of zero.
    pub fn va_nom(&self) -> f64 {
        match self.kind() {
            Phase::B => 4.0 * std::f64::consts::PI / 3.0,
            Phase::C => 2.0 * std::f64::consts::PI / 3.0,
            _ => 0.0,
        }
    }

    /// Returns the standard pu voltage of a phase, assuming ABC form a positive sequence set and A is the reference.
    pub fn v_nom_pu(&self) -> c64 {
        if self.kind() == Phase::N {c!(0.0, 0.0)} else {p!(1.0, self.va_nom())}
    }
}

impl_g_serialize!(Phase);

impl fmt::Display for Phase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Remove quotation marks
        let s = serde_json::to_string(self).map_err(|_| fmt::Error)?;
        write!(f, "{}", &s[1..s.len()-1])
    }
}

/// Returns terminal connections for a standard wye connection. Neutral is always considered to come last by convention.
pub fn wye_connection(n_phases: usize) -> Result<Vec<(usize, usize)>, String> {
    match n_phases {
        1 => Ok(vec![(0, 1)]),
        2 => Ok(vec![(0, 2), (1, 2)]),
        3 => Ok(vec![(0, 3), (1, 3), (2, 3)]),
        _ => Err(String::from("a wye connection must have 1, 2 or 3 phases"))
    }
}

/// Returns terminal connections for a standard wye connection. Neutral is always considered to come last by convention.
pub fn delta_connection(n_phases: usize) -> Result<Vec<(usize, usize)>, String> {
    match n_phases {
        1 => Ok(vec![(0, 1)]),
        3 => Ok(vec![(0, 1), (1, 2), (2, 0)]),
        _ => Err(String::from("a delta connection must have 1 or 3 phases"))
    }
}

/// A bus UID / phase pair, that together serve to identify a single bus node.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct NodeId {
    /// Bus uid.
    pub b: String,
    /// Phase.
    pub p: Phase
}

impl_g_serialize!(NodeId);
impl fmt::Display for NodeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Remove quotation marks
        write!(f, "{}:{}", self.b, self.p)
    }
}

/// Macro to create a [`NodeId`]
///
/// # Examples
///
/// ```
/// # use griphos::{nd_id, Phase};
/// let node = nd_id!("bus_1", Phase::A);
/// ```
#[macro_export]
macro_rules! nd_id {
    ($b:expr, $p:expr) => {
        $crate::NodeId {b: $b.to_string(), p: $p}
    }
}

/// An element UID / branch index pair, that together serve to identify a particular branch of a particular element.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct BranchId {
    /// Element uid.
    pub e: String,
    /// Branch index.
    pub b: usize
}

impl_g_serialize!(BranchId);

impl fmt::Display for BranchId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Remove quotation marks
        write!(f, "{}:{}", self.e, self.b)
    }
}

/// Macro to create an [`BranchId`]
///
/// # Examples
///
/// ```
/// # use griphos::{br_id, BranchId};
/// let br_id = br_id!("element_1", 3);
/// ```
#[macro_export]
macro_rules! br_id {
    ($e:expr, $b:expr) => {
        $crate::BranchId {e: $e.to_string(), b: $b}
    }
}

/// Identifies a delta or wye connection.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum Wiring {
    DELTA,
    WYE,
}

impl_g_serialize!(Wiring);

impl fmt::Display for Wiring {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Remove quotation marks
        let s = serde_json::to_string(self).map_err(|_| fmt::Error)?;
        write!(f, "{}", &s[1..s.len()-1])
    }
}

/// Per-phase data of a bus.
#[derive(Clone, Debug, Serialize)]
pub struct Node {
    /// The phase
    phase: Phase,

    /// Voltage
    v: c64,
}

impl Node {
    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn v(&self) -> c64 {
        self.v
    }

    pub fn set_v(&mut self, v: c64) {
        self.v = v
    }
}

impl_g_serialize!(Node);
impl_disp_from_fmt!(Node);

/// A bus is a collection of one or more nodes, each distinguished by a different phase.
#[derive(Clone, Debug, Serialize)]
pub struct Bus {
    /// Unique ID
    uid: String,

    /// Base voltage in chosen units.
    v_base: f64,

    /// Nodes
    nodes: Vec<Node>,
}

impl Bus {
    /// Creates a new [`Bus`].
    pub fn new(uid: &str, phases: Vec<Phase>, v_base: f64) -> Bus {
        let nodes: Vec<Node> = phases.iter().map(|phase| Node {phase: *phase, v: v_base * phase.v_nom_pu()}).collect();
        Bus {uid: uid.to_string(), v_base, nodes}
    }

    /// Returns the unique ID of the Bus.
    pub fn uid(&self) -> &str {
        &self.uid
    }

    /// Returns the base voltage of the Bus.
    pub fn v_base(&self) -> f64 {
        self.v_base
    }

    /// Returns an iterator over the bus's nodes.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter()
    }

    /// Returns a mutable iterator over the bus's nodes.
    pub fn nodes_mut(&mut self) -> impl Iterator<Item = &mut Node> {
        self.nodes.iter_mut()
    }

    /// Searches for the terminal of a bus that has phase `p`.
    pub fn node(&self, p: Phase) -> Option<&Node> {
        self.nodes.iter().find(|x| x.phase == p)
    }

    /// Searches for the node of a bus that has phase `p`, mutable version.
    pub fn node_mut(&mut self, p: Phase) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|x| x.phase == p)
    }

    /// Searches for the terminal index of a bus that has phase `p`.
    pub fn i_node(&self, p: Phase) -> Option<usize> {
        self.nodes.iter().position(|x| x.phase == p)
    }

    /// Returns the terminal voltages as an [`Iterator`].
    pub fn vs(&self) -> impl Iterator<Item = c64> {
        self.nodes.iter().map(|nd| nd.v)
    }

    /// Sets the terminal voltages using an [`Iterator`].
    pub fn set_vs(&mut self, vs: impl Iterator<Item=c64>) {
        self.nodes.iter_mut().zip(vs).for_each(|(nd, v)| nd.v = v);
    }
}

impl_g_serialize!(Bus);
impl_disp_from_fmt!(Bus);

/// Per-branch data of an element
#[derive(Clone, Debug, Default, Serialize)]
pub struct BranchState {
    /// Branch voltage. For branch (i, j), v is defined v_i - v_j.
    pub v: c64,
    /// Branch current. For branch (i, j), i has directionality i -> j.
    pub i: c64,
}

impl_g_serialize!(BranchState);
impl_disp_from_fmt!(BranchState);

static NEXT_STRUCTURE_VERSION: AtomicU64 = AtomicU64::new(1);

/// Returns a new structure version, greater than any returned before: see [`Network::structure_version`].
pub fn new_structure_version() -> u64 {
    NEXT_STRUCTURE_VERSION.fetch_add(1, Ordering::Relaxed)
}

/// Common data of all elements.
#[derive(Debug)]
pub struct ElementCommon {
    /// The unique ID of the element.
    pub uid: String,                    // Unique ID

    /// Is the element in service / operational.
    pub is_in_service: bool,

    /// Key of which bus/phases the terminals are connected to.
    pub node_ids: Vec<NodeId>,

    /// The branch info, a vector of [`BranchState`] of the element.
    pub branch_states: Vec<BranchState>,

    /// Updated (see [`new_structure_version`]) when the element's in service status changes.
    structure_version: u64,
}

/// Trait for types that have an associated type_str string. Each ElementSpec must implement this, normally using
/// [`impl_type_str_of!`](crate::impl_type_str_of).
pub trait TypeStrOf {
    fn type_str_of() -> String where Self: Sized;
}

/// Implements [`TypeStrOf`] for a type, using the type's name as its type string.
///
/// ```
/// struct MyElement;
/// griphos::impl_type_str_of!(MyElement);
/// assert_eq!(<MyElement as griphos::TypeStrOf>::type_str_of(), "MyElement");
/// ```
#[macro_export]
macro_rules! impl_type_str_of {
    ($t:ident) => {
        impl $crate::TypeStrOf for $t {
            fn type_str_of() -> String {
                stringify!($t).to_string()
            }
        }
    };
}

/// Bridge to allow calling on an instance; don't re-implement, machinery to allow dynamic type strings.
pub trait TypeStr {
    fn type_str(&self) -> String;
}

/// Blanket implementation of TypeStr for all types, machinery to allow dynamic type strings.
impl<T: TypeStrOf> TypeStr for T {
    fn type_str(&self) -> String {
        T::type_str_of()
    }
}

/// An [`ElementSpec`] collects together electrical connections of various types such as constant y or constant s.
pub trait ElementSpec: Any + std::fmt::Debug + Send + Sync + TypeStrOf + TypeStr {
    /// Returns the number of terminals (connection points).
    fn n_terms(&self) -> usize;

    /// Returns the spec's structure version: 0, or the value from [`new_structure_version`] when the spec's structure
    /// (see [`Network::structure_hash`]) last changed. Specs that can change their structure must override this.
    fn structure_version(&self) -> u64 {
        0
    }

    /// Returns the number of branches (node-node connections)
    ///
    /// This is the value that applies when the element is live, regardless of whether it is live at the moment.
    /// The element's [`n_branches()`](ElementBorrowed::n_branches) gives the value currently in effect.
    fn live_n_branches(&self) -> usize;

    /// Branch wiring, term_idx_i -> term_idx_j.
    ///
    /// This is the value that applies when the element is live, regardless of whether it is live at the moment.
    /// The element's [`branch_wiring()`](ElementBorrowed::branch_wiring) gives the value currently in effect.
    fn live_branch_wiring(&self) -> Vec<(usize, usize)>;

    /// Is the element live (e.g. switched on)?
    fn is_live(&self) -> bool {true}

    /// Branch impedance matrix; I_i = y_ij V_j where i and j index branches.
    ///
    /// This is the value that applies when the element is live, regardless of whether it is live at the moment.
    /// The element's [`y_const()`](ElementBorrowed::y_const) gives the value currently in effect.
    fn live_y_const(&self) -> CooMat<c64> {vec![]}

    /// Branch constant currents, where the index is a branch index.
    ///
    /// This is the value that applies when the element is live, regardless of whether it is live at the moment.
    /// The element's [`i_const()`](ElementBorrowed::i_const) gives the value currently in effect.
    fn live_i_const(&self) -> Vec<(usize, c64)> {vec![]}

    /// Branch constant power, where the index is a branch index.
    ///
    /// This is the value that applies when the element is live, regardless of whether it is live at the moment.
    /// The element's [`s_const()`](ElementBorrowed::s_const) gives the value currently in effect.
    fn live_s_const(&self) -> Vec<(usize, c64)> {vec![]}

    /// Branch voltage magnitude setpoint, where the index is a branch index.
    ///
    /// This is the value that applies when the element is live, regardless of whether it is live at the moment.
    /// The element's [`vmag_const()`](ElementBorrowed::vmag_const) gives the value currently in effect.
    fn live_vmag_const(&self) -> Vec<(usize, f64)> {vec![]}

    /// Branch voltage angle setpoint, where the index is a branch index.
    ///
    /// This is the value that applies when the element is live, regardless of whether it is live at the moment.
    /// The element's [`vang_const()`](ElementBorrowed::vang_const) gives the value currently in effect.
    fn live_vang_const(&self) -> Vec<(usize, f64)> {vec![]}

    /// List of (list of terminals that are copper plated together).
    ///
    /// This is the value that applies when the element is live, regardless of whether it is live at the moment.
    /// The element's [`copper_plate()`](ElementBorrowed::copper_plate) gives the value currently in effect.
    fn live_copper_plate(&self) -> Vec<Vec<usize>> {vec![]}

    /// Terminal grounding as a list of indices of grounded terminals.
    ///
    /// This is the value that applies when the element is live, regardless of whether it is live at the moment.
    /// The element's [`grounding()`](ElementBorrowed::grounding) gives the value currently in effect.
    fn live_grounding(&self) -> Vec<usize> {vec![]}

    /// Generic element validation code.
    fn validate(&self) -> Result<(), String> {
        let n_terms = self.n_terms();
        let branch_wiring = self.live_branch_wiring();
        let n_branches = branch_wiring.len();

        for (i, j) in &branch_wiring {
            if i == j {
                return Err("A branch (i, j) must not have i == j".to_string());
            }
            if *i >= n_terms || *j >= n_terms {
                return Err("A branch (i, j) must i < n_terms and j < n_terms".to_string());
            }
        }

        let s: HashSet<(usize, usize)> = branch_wiring.iter().cloned().collect();
        if s.len() != n_branches {
            return Err("Duplicate branches are not allowed".to_string());
        }

        fn check_indices<I: Iterator<Item = usize>, C: std::fmt::Debug>(
            iter: I, container: &C, idx_max: usize, name: &str, idx_name: &str
        ) -> Result<(), String> {
            for i in iter {
                if i >= idx_max {
                    return Err(if idx_max == 0 {
                        format!("{name} must be empty, since there are no {idx_name}s: {container:?}")
                    } else {
                        format!(
                            "{name} entries must contain {idx_name} indices in the range [0, {}]: {container:?}",
                            idx_max - 1
                        )
                    });
                }
            }
            Ok(())
        }
        check_indices(
            self.live_y_const().iter().flat_map(|&((i, j), _)| [i, j]),
            &self.live_y_const(),
            n_branches,
            "y_const", "branch",
        )?;
        check_indices(
            self.live_i_const().iter().map(|&(i, _)| i),
            &self.live_i_const(),
            n_branches,
            "i_const", "branch",
        )?;
        check_indices(
            self.live_s_const().iter().map(|&(i, _)| i),
            &self.live_s_const(),
            n_branches,
            "s_const", "branch",
        )?;
        check_indices(
            self.live_vmag_const().iter().map(|&(i, _)| i),
            &self.live_vmag_const(),
            n_branches,
            "vmag_const", "branch",
        )?;
        check_indices(
            self.live_vang_const().iter().map(|&(i, _)| i),
            &self.live_vang_const(),
            n_branches,
            "vang_const", "branch",
        )?;
        check_indices(self.live_grounding().iter().copied(), &self.live_grounding(), n_terms, "grounding", "terminal")?;
        check_indices(self.live_copper_plate().iter().flatten().copied(), &self.live_copper_plate(), n_terms,
            "copper_plate", "terminal")?;

        Ok(())
    }
}

impl dyn ElementSpec {
    /// Returns true if the `dyn `[`ElementSpec`] has type `S` or false otherwise.
    pub fn is<S: ElementSpec>(&self) -> bool {
        let any: &dyn Any = self;
        any.is::<S>()
    }

    /// Downcasts a `dyn `[`ElementSpec`] to `Option<&S>`, returning `None` if the downcast fails.
    pub fn downcast_ref<S: ElementSpec>(&self) -> Option<&S> {
        let any: &dyn Any = self;
        any.downcast_ref()
    }

    /// Downcasts a `dyn `[`ElementSpec`] to `Option<&mut S>`, returning `None` if the downcast fails.
    pub fn downcast_mut<S: ElementSpec>(&mut self) -> Option<&mut S> {
        let any: &mut dyn Any = self;
        any.downcast_mut()
    }
}

/// Convenience parameter bundle that includes constraints needed to define parametrised [`ElementSpec`]s.
///
/// The machinery here simply means any parametrised `ElementSpec`, say `Foo<T: ElementSpecParam>`, will work, so long
/// as T obeys the necessary constraints, `Debug + Send + Sync + 'static`.
pub trait ElementSpecParam: std::fmt::Debug + Send + Sync + 'static {}
impl<T: std::fmt::Debug + Send + Sync + 'static> ElementSpecParam for T {}

// Private inner storage layour  for an Element handle.
#[derive(Debug)]
struct ElementInner {
    // The common data.
    common: ElementCommon,

    // The specialised (dynamic) behaviour of the element.
    spec: Box<dyn ElementSpec>,
}

/// An element is a set of current carrying connections netween terminals. It can include several different types of
/// connection, such as constant y or constant s.
#[derive(Debug)]
pub struct Element<S: ElementSpec + ?Sized = dyn ElementSpec> {
    inner: Shared<ElementInner>,
    _m: PhantomData<fn(&S)>,
}

// Implementation on a generic (dyn) element.
impl Element {
    /// Returns true if the [`Element`]'s type ([`ElementSpec`]) is `S` or false otherwise.
    pub fn is<S: ElementSpec>(&self) -> bool {
        self.borrow().spec.is::<S>()
    }

    /// Downcast a bare (`dyn`) [`Element`] to [`Element`]`<S>`.
    pub fn downcast<S: ElementSpec>(&self) -> Option<Element<S>> {
        self.is::<S>().then(|| Element::from_inner(self.inner.clone()))
    }

    /// Returns a borrow guard.
    ///
    /// Like `Rc<RefCell<T>>`, we call `.borrow()` to access the members and member functions of an element.
    pub fn borrow(&self) -> ElementBorrowed<'_> {
        let (common, spec) = Borrowed::map_split(self.inner.borrow(), |i| {(&i.common, i.spec.as_ref())});
        ElementBorrowed { common, spec }
    }

    /// Returns a mutable borrow guard.
    ///
    /// Like `Rc<RefCell<T>>`, we call `.borrow_mut()` to mutably access the members and member functions of an element.
    pub fn borrow_mut(&self) -> ElementBorrowedMut<'_> {
        let (common, spec) = BorrowedMut::map_split(self.inner.borrow_mut(), |i| {(&mut i.common, i.spec.as_mut())});
        ElementBorrowedMut { common, spec }
    }
}

// Implementation on all elements, generic or specific.
impl<S: ElementSpec + ?Sized> Element<S> {
    // Wrap an ElementInner in an Element.
    fn from_inner(inner: Shared<ElementInner>) -> Element<S> {
        Element { inner, _m: PhantomData }
    }

    /// Upcasts an [`Element`]`<S>` to a generic Element.
    pub fn erase(&self) -> Element {
        Element::from_inner(self.inner.clone())
    }

    /// Returns true if `self` and `other` are handles to the same element.
    pub fn ptr_eq<T: ElementSpec + ?Sized>(&self, other: &Element<T>) -> bool {
        std::rc::Rc::ptr_eq(&self.inner, &other.inner)
    }
}

/// Convenience struct that gathers all the information about the branches of an [`Element`].
#[derive(Debug, Clone, Copy)]
pub struct BranchView<'a, S> {
    term_idxs: (usize, usize),
    node_ids: (&'a NodeId, &'a NodeId),
    state: S,
}

impl<'a, S: Deref<Target = BranchState>> BranchView<'a, S> {
    pub fn term_idxs(&self) -> &(usize, usize) {
        &self.term_idxs
    }

    pub fn node_ids(&self) -> &(&'a NodeId, &'a NodeId) {
        &self.node_ids
    }

    pub fn v(&self) -> c64 {
        self.state.v
    }

    pub fn i(&self) -> c64 {
        self.state.i
    }
}

impl<'a, S: DerefMut<Target = BranchState>> BranchView<'a, S> {
    pub fn set_v(&mut self, v: c64) {
        self.state.v = v;
    }

    pub fn set_i(&mut self, i: c64) {
        self.state.i = i;
    }
}

/// Convenience struct that gathers all the information about the branches of an [`Element`].
///
/// Read-only view of a branch.
pub type Branch<'a> = BranchView<'a, &'a BranchState>;

/// Convenience struct that gathers all the information about the branches of an [`Element`].
///
/// View of a branch with mutable access to `state` only.
pub type BranchMut<'a> = BranchView<'a, &'a mut BranchState>;

// Implementation on specific elements.
impl<S: ElementSpec> Element<S> {
    /// Creates a new [`Element`], given the unique ID, the bus/phase connectivity, and the [`ElementSpec`] of type `S`.
    pub fn new(
        uid: String, node_ids: Vec<NodeId>, spec: S,
    ) -> Self {
        spec.validate().expect("tried to create an element with a bad ElementSpec");
        let n_terms = spec.n_terms();
        assert!(node_ids.len() == n_terms, "Element expects {} node_ids", n_terms);
        let n_branches = spec.live_n_branches();
        let branch_states = vec![BranchState::default(); n_branches];
        let common = ElementCommon { uid, is_in_service: true, node_ids, branch_states, structure_version: 0 };
        Self::from_inner(ElementInner { common, spec: Box::new(spec) }.into_shared())
    }

    /// Returns a borrow guard.
    ///
    /// Like `Rc<RefCell<T>>`, we call `.borrow()` to access the members and member functions of an element.
    pub fn borrow(&self) -> ElementBorrowed<'_, S> {
        let (common, spec) = Borrowed::map_split(self.inner.borrow(), |i| {
            (&i.common, i.spec.as_ref().downcast_ref::<S>().expect("spec type invariant"))
        });
        ElementBorrowed { common, spec }
    }

    /// Returns a mutable borrow guard.
    ///
    /// Like `Rc<RefCell<T>>`, we call `.borrow_mut()` to mutably access the members and member functions of an element.
    pub fn borrow_mut(&self) -> ElementBorrowedMut<'_, S> {
        let (common, spec) = BorrowedMut::map_split(self.inner.borrow_mut(), |i| {
            (&mut i.common, i.spec.as_mut().downcast_mut::<S>().expect("spec type invariant"))
        });
        ElementBorrowedMut { common, spec }
    }
}

impl<S: ElementSpec + ?Sized> Clone for Element<S> {
    // We need a special clone due to the phantom data.
    fn clone(&self) -> Self {
        Element { inner: self.inner.clone(), _m: PhantomData }
    }
}

/// Generic borrow guard for [`Element`]s, the result of calling `.borrow()` (see [`ElementBorrowed`]) or
/// `.borrow_mut()` (see [`ElementBorrowedMut`]) on an element.
///
/// The non-mutable alias is [`ElementBorrowed`], and the mutable alias is [`ElementBorrowedMut`]. Prefer these in your
/// own code. The read-only API is available for both, whereas the write-API is available only for
/// [`ElementBorrowedMut`].
pub struct ElementBorrowedGeneric<C, P> {
    common: C, // Borrowed<ElementCommon> or BorrowedMut<ElementCommon>
    spec: P,   // Borrowed<S> or BorrowedMut<S>
}

/// Alias for a non-mutable [`ElementBorrowedGeneric`], the result of calling `.borrow()` on an element to access it.
///
/// See [`ElementBorrowedGeneric`] for documentation
pub type ElementBorrowed<'a, S = dyn ElementSpec> = ElementBorrowedGeneric<Borrowed<'a, ElementCommon>, Borrowed<'a, S>>;

/// Alias for a mutable [`ElementBorrowedGeneric`], the result of calling `.borrow()` on an element to access it.
///
/// See [`ElementBorrowedGeneric`] for additional documentation of the read-only API.
pub type ElementBorrowedMut<'a, S = dyn ElementSpec> = ElementBorrowedGeneric<BorrowedMut<'a, ElementCommon>, BorrowedMut<'a, S>>;

impl<C, P> ElementBorrowedGeneric<C, P>
where
    C: Deref<Target = ElementCommon>,
    P: Deref,
    P::Target: ElementSpec,
{
    /// Returns the unique ID of the element.
    pub fn uid(&self) -> &str {
        &self.common.uid
    }

    /// Returns the in_service status of the element.
    pub fn is_in_service(&self) -> bool {
        self.common.is_in_service
    }

    /// Returns the element's structure version: see [`Network::structure_version`].
    pub fn structure_version(&self) -> u64 {
        self.common.structure_version.max(self.spec.structure_version())
    }

    /// Returns a reference to the [`NodeId`]s of the element.
    pub fn node_ids(&self) -> &[NodeId] {
        &self.common.node_ids
    }

    /// Convenience function that returns a mutable state view into branch `i`.
    pub fn branch(&self, i: usize) -> Option<Branch<'_>> {
        let &term_idxs = self.branch_wiring().get(i)?;
        let common = &*self.common;
        let bnis = &common.node_ids;
        let state = common.branch_states.get(i)?;
        Some(Branch {term_idxs, node_ids: (&bnis[term_idxs.0], &bnis[term_idxs.1]), state })
    }

    /// Convenience function that returns a view into the branches that encodes all relevant data.
    pub fn branches(&self) -> impl Iterator<Item = Branch<'_>> {
        let bnis = self.node_ids();
        self.branch_wiring().into_iter().zip(self.common.branch_states.iter()).map(
            move |((i, j), state)|
            Branch {
                term_idxs: (i, j),
                node_ids: (&bnis[i], &bnis[j]),
                state
            }
        )
    }

    /// Type string of an element, corresponding to the dynamic type of its `spec`.
    pub fn element_type(&self) -> String {
        self.spec.type_str()
    }

    /// Returns the number of terminals of the element.
    pub fn n_terms(&self) -> usize {
        self.spec.n_terms()
    }

    /// Returns the number of branches of the element.
    ///
    /// This counts the branches currently in effect, so it is zero when the element isn't live (see
    /// [`is_live`](Self::is_live)). See also [`live_n_branches()`](ElementSpec::live_n_branches).
    pub fn n_branches(&self) -> usize {
        if self.is_live() {self.spec.live_n_branches()} else {0}
    }

    /// Returns the branch wiring as a vector of (i, j) terminal connections.
    ///
    /// This is the wiring currently in effect, which is empty when the element isn't live (see
    /// [`is_live`](Self::is_live)), e.g. because it is out of service or switched off. The element's
    /// underlying wiring, [`live_branch_wiring()`](ElementSpec::live_branch_wiring), is unchanged.
    pub fn branch_wiring(&self) -> Vec<(usize, usize)> {
        if self.is_live() {self.spec.live_branch_wiring()} else {vec![]}
    }

    /// Is the element live (in service and switched on if there is a swtich).
    pub fn is_live(&self) -> bool {
        self.is_in_service() && self.spec.is_live()
    }

    /// Returns the constant y branch impedance matrix.
    ///
    /// The row and column indices correspond to branch indices. Off diagonal elements can occur e.g. due to magnetic
    /// coupling in lines for example. In a line, y_const is the phase impedance matrix, as distinct from the nodal
    /// impedance matrix. For a three-phase line, the former is a 3x3 matrix, and the latter is a 6x6 matrix.
    ///
    /// This is the value currently in effect, which is empty when the element isn't live (see
    /// [`is_live`](Self::is_live)). The value that applies when it is live is given by
    /// [`live_y_const()`](ElementSpec::live_y_const).
    pub fn y_const(&self) -> CooMat<c64> {
        if self.is_live() {self.spec.live_y_const()} else {vec![]}
    }

    /// Returns the constant I component, where the indices are branch indices and the value is the constant current
    /// component.
    ///
    /// This is the value currently in effect, which is empty when the element isn't live (see
    /// [`is_live`](Self::is_live)). The value that applies when it is live is given by
    /// [`live_i_const()`](ElementSpec::live_i_const).
    pub fn i_const(&self) -> Vec<(usize, c64)> {
        if self.is_live() {self.spec.live_i_const()} else {vec![]}
    }

    /// Returns the constant S component, where the indices are branch indices and the value is the constant S
    /// component.
    ///
    /// This is the value currently in effect, which is empty when the element isn't live (see
    /// [`is_live`](Self::is_live)). The value that applies when it is live is given by
    /// [`live_s_const()`](ElementSpec::live_s_const).
    pub fn s_const(&self) -> Vec<(usize, c64)> {
        if self.is_live() {self.spec.live_s_const()} else {vec![]}
    }

    /// Returns the constant voltage magnitude, where the indices are branch indices and the values are the voltage
    /// magnitudes.
    ///
    /// This is the value currently in effect, which is empty when the element isn't live (see
    /// [`is_live`](Self::is_live)). The value that applies when it is live is given by
    /// [`live_vmag_const()`](ElementSpec::live_vmag_const).
    pub fn vmag_const(&self) -> Vec<(usize, f64)> {
        if self.is_live() {self.spec.live_vmag_const()} else {vec![]}
    }

    /// Returns the constant voltage angle, where the indices are branch indices and the values are the voltage angles.
    ///
    /// This is the value currently in effect, which is empty when the element isn't live (see
    /// [`is_live`](Self::is_live)). The value that applies when it is live is given by
    /// [`live_vang_const()`](ElementSpec::live_vang_const).
    pub fn vang_const(&self) -> Vec<(usize, f64)> {
        if self.is_live() {self.spec.live_vang_const()} else {vec![]}
    }

    /// Returns indices of copper-plated branches, where the terminals of each such branch are shorted together.
    ///
    /// This is the value currently in effect, which is empty when the element isn't live (see
    /// [`is_live`](Self::is_live)). The value that applies when it is live is given by
    /// [`live_copper_plate()`](ElementSpec::live_copper_plate).
    pub fn copper_plate(&self) -> Vec<Vec<usize>> {
        if self.is_live() {self.spec.live_copper_plate()} else {vec![]}
    }

    /// Returns the indices of grounded terminals.
    ///
    /// This is the value currently in effect, which is empty when the element isn't live (see
    /// [`is_live`](Self::is_live)). The value that applies when it is live is given by
    /// [`live_grounding()`](ElementSpec::live_grounding).
    pub fn grounding(&self) -> Vec<usize> {
        if self.is_live() {self.spec.live_grounding()} else {vec![]}
    }

    /// Writes the fields common to every element into an open struct serializer.
    fn serialize_common_fields<T: SerializeStruct>(&self, state: &mut T) -> Result<(), T::Error> {
        state.serialize_field("uid", &self.common.uid)?;
        state.serialize_field("element_type", &self.element_type())?;
        state.serialize_field("is_in_service", &self.is_in_service())?;
        state.serialize_field("node_ids", &self.node_ids())?;
        state.serialize_field("n_terms", &self.n_terms())?;
        state.serialize_field("branch_states", &self.common.branch_states)?;
        state.serialize_field("branch_wiring", &self.branch_wiring())?;
        state.serialize_field("y_const", &self.y_const())?;
        state.serialize_field("i_const", &self.i_const())?;
        state.serialize_field("s_const", &self.s_const())?;
        state.serialize_field("vmag_const", &self.vmag_const())?;
        state.serialize_field("vang_const", &self.vang_const())?;
        state.serialize_field("copper_plate", &self.copper_plate())?;
        state.serialize_field("grounding", &self.grounding())?;
        Ok(())
    }
}

impl<'a, S: ElementSpec + ?Sized> ElementBorrowedMut<'a, S> {
    /// Sets the in_service status of the element.
    pub fn set_is_in_service(&mut self, is_in_service: bool) {
        if is_in_service != self.common.is_in_service {
            self.common.is_in_service = is_in_service;
            self.common.structure_version = new_structure_version();
        }
    }

    /// Convenience function that returns a mutable state view into branch `i`.
    pub fn branch_mut(&mut self, i: usize) -> Option<BranchMut<'_>> {
        let &term_idxs = self.branch_wiring().get(i)?;
        let common = &mut *self.common;
        let bnis = &common.node_ids;
        let state = common.branch_states.get_mut(i)?;
        Some(BranchMut { term_idxs, node_ids: (&bnis[term_idxs.0], &bnis[term_idxs.1]), state })
    }

    /// Convenience function that returns a mutable state view into the branches that encodes all relevant data.
    pub fn branches_mut(&mut self) -> impl Iterator<Item = BranchMut<'_>> {
        let wiring = self.branch_wiring();
        let common = &mut *self.common;
        let bnis = &common.node_ids;
        let states = &mut common.branch_states;
        wiring.into_iter().zip(states.iter_mut()).map(
            move |((i, j), state)| BranchView {
                term_idxs: (i, j),
                node_ids: (&bnis[i], &bnis[j]),
                state,
            }
        )
    }
}

impl<C, P> Deref for ElementBorrowedGeneric<C, P>
where
    P: Deref,
{
    type Target = P::Target;
    fn deref(&self) -> &P::Target { &self.spec }
}

impl<C, P> DerefMut for ElementBorrowedGeneric<C, P>
where
    P: DerefMut,
{
    fn deref_mut(&mut self) -> &mut P::Target { &mut self.spec }
}

impl<'a> GSerialize for ElementBorrowed<'a> {
    fn g_serialize<T>(&self, serializer: T) -> Result<T::Ok, T::Error> where T: serde::Serializer {
        let mut state = serializer.serialize_struct("Element", 15)?;
        self.serialize_common_fields(&mut state)?;
        state.end()
    }
}

impl<'a> Display for ElementBorrowed<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.g_format(f)
    }
}

impl<'a, S: ElementSpec + GSerialize> GSerialize for ElementBorrowed<'a, S> {
    fn g_serialize<T>(&self, serializer: T) -> Result<T::Ok, T::Error> where T: serde::Serializer {
        let mut state = serializer.serialize_struct("Element", 15)?;
        self.serialize_common_fields(&mut state)?;
        state.serialize_field("spec", &Wrap(&*self.spec))?;
        state.end()
    }
}

impl<'a, S: ElementSpec + GSerialize> Display for ElementBorrowed<'a, S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.g_format(f)
    }
}

impl GSerialize for Element {
    fn g_serialize<T: serde::Serializer>(&self, serializer: T) -> Result<T::Ok, T::Error> {
        self.borrow().g_serialize(serializer)
    }
}

impl<S: ElementSpec + GSerialize> GSerialize for Element<S> {
    fn g_serialize<T: serde::Serializer>(&self, serializer: T) -> Result<T::Ok, T::Error> {
        self.borrow().g_serialize(serializer)
    }
}

/// An electricity network.
///
/// Modelled as a list of [`Bus`]es and a list of [`Element`]s of differing types. The elements provide various types
/// of connections (e.g. constant admittance, constant voltage magnitude) between the phases of the buses.
#[derive(Debug, Serialize)]
pub struct Network {
    /// Master list of buses.
    #[serde(serialize_with="serialize_with_wrap")]
    buses: IndexMap<String, Shared<Bus>>,

    /// Master list of elements.
    #[serde(serialize_with="serialize_with_wrap")]
    elements: IndexMap<String, Element>,

    /// Updated (see [`new_structure_version`]) when buses or elements are added.
    #[serde(skip)]
    structure_version: u64,
}

impl Network {
    /// Creates an new empty [`Network`].
    pub fn new() -> Network {
        Network {
            buses: IndexMap::new(),
            elements: IndexMap::new(),
            structure_version: 0,
        }
    }

    /// Returns the number of [`Bus`]es in the network.
    pub fn n_buses(&self) -> usize {
        self.buses.len()
    }

    /// Returns the [`Bus`]es as an iterator.
    pub fn buses(&self) -> impl Iterator<Item = Shared<Bus>> {
        self.buses.values().cloned()
    }

    /// Returns the bus with the given uid.
    pub fn bus(&self, bus_uid: &str) -> Option<Shared<Bus>> {
        self.buses.get(bus_uid).cloned()
    }

    /// Returns the bus at the given index.
    pub fn bus_i(&self, bus_idx: usize) -> Option<Shared<Bus>> {
        self.buses.get_index(bus_idx).map(|x| x.1).cloned()
    }

    /// Returns the number of elements in the network.
    pub fn n_elements(&self) -> usize {
        self.elements.len()
    }

    /// Returns the elements in the network as an iterator.
    pub fn elements(&self) -> impl Iterator<Item = Element> {
        self.elements.values().cloned()
    }

    /// Returns the elements whose spec is of type `S`, as typed handles.
    pub fn elements_of_type<S: ElementSpec>(&self) -> impl Iterator<Item = Element<S>> + '_ {
        self.elements().filter_map(|e| e.downcast::<S>())
    }

    /// Retrns the element with the given uid.
    pub fn element(&self, elem_uid: &str) -> Option<Element> {
        self.elements.get(elem_uid).cloned()
    }

    /// Returns the element with the given index.
    pub fn element_i(&self, elem_idx: usize) -> Option<Element> {
        self.elements.get_index(elem_idx).map(|x| x.1).cloned()
    }

    /// Adds a bus to the network.
    pub fn add_bus(&mut self, bus: Bus) -> Result<Shared<Bus>, String> {
        let existing = self.buses.entry(bus.uid.to_string());
        match existing {
            Entry::Occupied(_entry) => {
                Err(format!("Bus {} already exists", bus.uid))
            },
            Entry::Vacant(entry) => {
                let bus = entry.insert(bus.into_shared());
                self.structure_version = new_structure_version();
                Ok(bus.clone())
            }
        }
    }

    /// Adds an element to the network.
    pub fn add_element<S: ElementSpec + ?Sized>(&mut self, element: Element<S>) -> Result<Element<S>, String> {
        let erased = element.erase();
        let uid = erased.borrow().uid().to_string();
        let existing = self.elements.entry(uid);
        match existing {
            Entry::Occupied(entry) => {
                Err(format!("Element {} already exists", entry.key()))
            },
            Entry::Vacant(entry) => {
                entry.insert(erased);
                self.structure_version = new_structure_version();
                Ok(element.clone())
            }
        }
    }

    /// Returns the network's structure version, which increases whenever its structure (see [`Self::structure_hash`])
    /// may have changed: when buses or elements are added, and when elements change their structure, e.g. by being
    /// switched or taken out of service. Solvers record the version of the network they were created from, so they can
    /// be reused only while it is unchanged. It's much cheaper than [`Self::structure_hash`].
    pub fn structure_version(&self) -> u64 {
        self.elements.values().map(|e| e.borrow().structure_version()).fold(self.structure_version, u64::max)
    }

    /// Returns a hash of the network's structure: everything that solvers depend on, other than values such as powers,
    /// admittances and voltage setpoints.
    ///
    /// The structure consists of the buses (uid, phases and `v_base`) and, for each element, its uid, whether it is
    /// live, its terminal connections, wiring, grounding and copperplating, and which branches have `y_const`,
    /// `i_const`, `s_const`, `vmag_const` and `vang_const` entries. Solvers record the hash of the network they were
    /// created from, so they can be reused only while it is unchanged. The hash is only meaningful within a single
    /// process.
    pub fn structure_hash(&self) -> u64 {
        fn hash_idxs<T: Hash>(idxs: impl ExactSizeIterator<Item = T>, h: &mut impl Hasher) {
            idxs.len().hash(h);
            idxs.for_each(|x| x.hash(h));
        }

        // A fast, good quality, non-cryptographic hasher, with a fixed seed so the hash is deterministic.
        let mut h = foldhash::quality::FixedState::with_seed(0).build_hasher();
        self.buses.len().hash(&mut h);
        for bus in self.buses.values() {
            let bus = bus.borrow();
            bus.uid.hash(&mut h);
            bus.v_base.to_bits().hash(&mut h);
            hash_idxs(bus.nodes.iter().map(|nd| nd.phase), &mut h);
        }
        self.elements.len().hash(&mut h);
        for elem in self.elements.values() {
            let elem = elem.borrow();
            elem.uid().hash(&mut h);
            elem.is_live().hash(&mut h);
            elem.node_ids().hash(&mut h);
            elem.branch_wiring().hash(&mut h);
            elem.grounding().hash(&mut h);
            elem.copper_plate().hash(&mut h);
            hash_idxs(elem.y_const().into_iter().map(|(ij, _)| ij), &mut h);
            hash_idxs(elem.i_const().into_iter().map(|(i, _)| i), &mut h);
            hash_idxs(elem.s_const().into_iter().map(|(i, _)| i), &mut h);
            hash_idxs(elem.vmag_const().into_iter().map(|(i, _)| i), &mut h);
            hash_idxs(elem.vang_const().into_iter().map(|(i, _)| i), &mut h);
        }
        h.finish()
    }
}

impl Default for Network {
    fn default() -> Self {
        Self::new()
    }
}

impl_g_serialize!(Network);
impl_disp_from_fmt!(Network);

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    pub struct Foo<T> {
        pub t: T,
    }

    impl<T: ElementSpecParam> TypeStrOf for Foo<T> {
        fn type_str_of() -> String where Self: Sized {
            std::any::type_name::<T>().to_string()
        }
    }

    impl<T: ElementSpecParam> ElementSpec for Foo<T> {
        fn n_terms(&self) -> usize {
            2
        }

        fn live_n_branches(&self) -> usize {
            1
        }

        fn live_branch_wiring(&self) -> Vec<(usize, usize)> {
            vec![(0, 1)]
        }
    }

    impl<T: ElementSpecParam> Foo<T> {
        pub fn into_element(self, uid: &str, node_ids: Vec<NodeId>) -> Element<Self> {
            Element::<Self>::new(uid.to_string(), node_ids, self)
        }
    }

    #[test]
    fn downcast_roundtrip() {
        let e = Foo::<i32> { t: 7 }.into_element(
            "foo",
            vec![nd_id!("bus_1", Phase::A), nd_id!("bus_1", Phase::B)],
        );
        assert!(e.borrow().spec.t == 7);
        let e: Element = e.erase();
        assert!(e.is::<Foo<i32>>());
        assert!(e.downcast::<Foo<i32>>().is_some());
        assert!(e.downcast::<Foo<f64>>().is_none());
    }
}

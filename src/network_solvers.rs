//! Generic network solver code.

use std::any::Any;
use std::fmt;
use std::ops::Deref;

use bitflags::bitflags;
use log::{debug, info};
use sprs::{CsMat, CsMatBase, CsVecBase};

use crate::foundation::PrettyPrint;
use crate::foundation::c64;
use crate::network::{BranchId, Network, NodeId};
use crate::network_model::{NetworkModel, NetworkModels};

bitflags! {
    /// Flags for generic network solver status.
    #[derive(Default, Debug, Clone, Copy, PartialEq)]
    pub struct SolverStatusFlags : u8 {
        const SUCCESS = 0b0000_0001;
        const FAILURE = 0b0000_0010;
        const LINEAR_SOLVER_FAILURE = 0b0000_0100;
        const TIMEOUT = 0b0000_1000;
        const MAX_ITER_EXCEEDED = 0b0001_0000;
        /// The solver decided that the island isn't supplied (e.g. it has no slack), so didn't solve it: it's treated
        /// as de-energised, with zero voltages and currents. This is set together with `SUCCESS`.
        const UNSUPPLIED = 0b0010_0000;
    }
}

const SOLVER_STATUS_ORS: SolverStatusFlags = SolverStatusFlags::from_bits(0b0011_1110).unwrap();
const SOLVER_STATUS_ANDS: SolverStatusFlags = SolverStatusFlags::from_bits(0b0000_0001).unwrap();

impl SolverStatusFlags {
    /// Combines two flag sets into a joint flags.
    pub fn combine(self, other: Self) -> Self {
        let self_ands = self.intersection(SOLVER_STATUS_ANDS);
        let other_ands = other.intersection(SOLVER_STATUS_ANDS);
        let self_ors = self.intersection(SOLVER_STATUS_ORS);
        let other_ors = other.intersection(SOLVER_STATUS_ORS);
        self_ands.intersection(other_ands).union(self_ors.union(other_ors))
    }
}

/// The solver status for a single iteration or the result of all iterations.
#[derive(Default, Debug, Clone)]
pub struct SolverStatusItem {
    pub flags: SolverStatusFlags,
    pub initial_residual: f64,
    pub final_residual: f64,
    pub total_time_s: f64,
    pub linear_solver_time_s: f64,
}

/// The solver status, including all iterations and the end result.
#[derive(Default, Debug, Clone)]
pub struct SolverStatus {
    pub status: SolverStatusItem,
    pub iteration_statuses: Vec<SolverStatusItem>,
}

impl SolverStatus {
    /// Creates the final overall solver status based on the combined iterations.
    pub fn finalize(mut self, maybe_combine_final_flags: Option<SolverStatusFlags>) -> Self {
        self.status.flags = self.iteration_statuses
            .iter()
            .map(|x| x.flags)
            .fold(SolverStatusFlags::SUCCESS, SolverStatusFlags::combine);

        if !self.iteration_statuses.is_empty() {
            self.status.linear_solver_time_s = self.iteration_statuses.iter().map(|x| x.linear_solver_time_s).sum();
            self.status.initial_residual = self.iteration_statuses.first().unwrap().initial_residual;
            self.status.final_residual = self.iteration_statuses.last().unwrap().final_residual;
        } else {
            self.status.linear_solver_time_s = 0.0;
            self.status.initial_residual = 0.0;
            self.status.final_residual = 0.0;
        }

        if let Some(combine_final_flags) = maybe_combine_final_flags {
            self.status.flags = self.status.flags.combine(combine_final_flags);
        }

        self
    }
}

/// Utility function that logs a CsMat sparse matrix, along with row and column names.
#[allow(unused)]
pub(crate) fn log_csmat<T, I, IptrStorage, IndStorage, DataStorage>(
    mat: &CsMatBase<T, I, IptrStorage, IndStorage, DataStorage>,
    mat_name: Option<&str>,
    row_names: Option<&[String]>,
    col_names: Option<&[String]>,
    log: impl Fn(std::fmt::Arguments),
) where
    T: std::fmt::Display + std::fmt::Debug + Copy,
    I: sprs::SpIndex,
    IptrStorage: std::ops::Deref<Target = [I]>,
    IndStorage: std::ops::Deref<Target = [I]>,
    DataStorage: std::ops::Deref<Target = [T]>,
{
    let mat_name = if let Some(mat_name) = mat_name { format!("{mat_name}:\n") } else { "\n".to_string() };
    log(format_args!("{mat_name}{}", PrettyPrint(mat, (row_names, col_names))));
}

/// Utility function that logs a CsMat sparse matrix to debug, along with row and column names.
#[allow(unused)]
pub(crate) fn debug_csmat<T, I, IptrStorage, IndStorage, DataStorage>(
    mat: &CsMatBase<T, I, IptrStorage, IndStorage, DataStorage>,
    mat_name: Option<&str>,
    row_names: Option<&[String]>,
    col_names: Option<&[String]>,
) where
    T: std::fmt::Display + std::fmt::Debug + Copy,
    I: sprs::SpIndex,
    IptrStorage: std::ops::Deref<Target = [I]>,
    IndStorage: std::ops::Deref<Target = [I]>,
    DataStorage: std::ops::Deref<Target = [T]>,
{
    log_csmat(mat, mat_name, row_names, col_names, |args| debug!("{}", args));
}

/// Utility function that logs a CsMat sparse matrix to info, along with row and column names.
#[allow(unused)]
pub(crate) fn info_csmat<T, I, IptrStorage, IndStorage, DataStorage>(
    mat: &CsMatBase<T, I, IptrStorage, IndStorage, DataStorage>,
    mat_name: Option<&str>,
    row_names: Option<&[String]>,
    col_names: Option<&[String]>,
) where
    T: std::fmt::Display + std::fmt::Debug + Copy,
    I: sprs::SpIndex,
    IptrStorage: std::ops::Deref<Target = [I]>,
    IndStorage: std::ops::Deref<Target = [I]>,
    DataStorage: std::ops::Deref<Target = [T]>,
{
    log_csmat(mat, mat_name, row_names, col_names, |args| info!("{}", args));
}

/// Utility function that logs a CsVec sparse vector, along with index names.
#[allow(unused)]
pub(crate) fn log_csvec<T, IStorage, DStorage>(
    vec: &CsVecBase<IStorage, DStorage, T>,
    vec_name: Option<&str>,
    row_names: Option<&[String]>,
    log: impl Fn(std::fmt::Arguments),
) where
    T: std::fmt::Display + std::fmt::Debug + Copy,
    IStorage: Deref<Target = [usize]>,
    DStorage: Deref<Target = [T]>,
{
    let mat = CsMat::new((1, vec.dim()), vec![0, vec.nnz()], vec.indices().to_vec(), vec.data().to_vec());
    log_csmat(&mat, vec_name, row_names, None, log)
}

/// Utility function that logs a CsVec sparse vector to debug, along with index names.
#[allow(unused)]
pub(crate) fn debug_csvec<T, IStorage, DStorage>(
    vec: &CsVecBase<IStorage, DStorage, T>,
    vec_name: Option<&str>,
    row_names: Option<&[String]>,
) where
    T: std::fmt::Display + std::fmt::Debug + Copy,
    IStorage: Deref<Target = [usize]>,
    DStorage: Deref<Target = [T]>,
{
    log_csvec(vec, vec_name, row_names, |args| debug!("{}", args));
}

/// Utility function that logs a CsVec sparse vector to info, along with index names.
#[allow(unused)]
pub(crate) fn info_csvec<T, IStorage, DStorage>(
    vec: &CsVecBase<IStorage, DStorage, T>,
    vec_name: Option<&str>,
    row_names: Option<&[String]>,
) where
    T: std::fmt::Display + std::fmt::Debug + Copy,
    IStorage: Deref<Target = [usize]>,
    DStorage: Deref<Target = [T]>,
{
    log_csvec(vec, vec_name, row_names, |args| info!("{}", args));
}

/// A [`NetworkSolver`] solver solves for the currents and voltages in the network, incluing solving and modifying the
/// network based on the solution.
pub trait NetworkSolver: Any {
    /// Solves power flow (or whatever), using the current values (powers, admittances, setpoints etc.) from `netw`.
    ///
    /// `netw` must have the same structure (see [`Network::structure_hash`]) as the network the solver was created
    /// from; [`solve_network`] ensures this.
    fn solve(&mut self, netw: &Network) -> SolverStatus;
    /// Propagates the solution to the network after solving.
    fn propagate_to_network(&self, netw: &mut Network);

    /// Solves the steps of a batch for this solver's island (see [`NetworkSolvers::solve_batch`], which validates
    /// `spec`), writing the outputs for the island's nodes and branches, in `result.nodes` and `result.branches`, into
    /// `result`, and returning a status for each step. By default, batches aren't supported.
    fn solve_batch(
        &mut self, netw: &Network, spec: &BatchSpec, result: &mut BatchResult,
    ) -> Result<Vec<SolverStatus>, SolverError> {
        let _ = (netw, spec, result);
        Err(SolverError::Unsupported("batch solves".to_string()))
    }
}

/// The constant power components of an element at each step of a batch: see [`NetworkSolvers::solve_batch`].
#[derive(Clone, Debug)]
pub struct ElementSeries {
    /// The element's uid.
    pub uid: String,
    /// The element's constant power components at each step, in MW, step by step: `n_steps × n_entries` values,
    /// where the entries are those of the element's `s_const()`, in order (for a load, one per branch).
    pub s: Vec<c64>,
}

/// A batch solve: see [`NetworkSolvers::solve_batch`].
#[derive(Clone, Debug, Default)]
pub struct BatchSpec {
    /// The number of steps.
    pub n_steps: usize,
    /// The elements whose constant power components change, with their values at each step.
    pub series: Vec<ElementSeries>,
    /// The bus nodes whose voltages are output, or `None` for all of them, in the network's order.
    pub nodes: Option<Vec<NodeId>>,
    /// The element branches whose voltages and currents are output, or `None` for all of the branches in effect
    /// (which excludes those of elements that aren't live), in the network's order.
    pub branches: Option<Vec<BranchId>>,
}

/// The results of a batch solve: see [`NetworkSolvers::solve_batch`]. The outputs are given step by step, in the
/// order of `nodes` and `branches`, and are NaN for steps at which their island's solve failed.
#[derive(Clone, Debug, Default)]
pub struct BatchResult {
    /// The output nodes.
    pub nodes: Vec<NodeId>,
    /// The output branches.
    pub branches: Vec<BranchId>,
    /// For each step, the solve statuses, per island, in the same order as [`NetworkSolvers::solvers`].
    pub statuses: Vec<Vec<SolverStatus>>,
    /// The voltages of the output nodes, in kV: `n_steps × nodes.len()` values.
    pub node_vs: Vec<c64>,
    /// The voltages of the output branches, in kV: `n_steps × branches.len()` values.
    pub branch_vs: Vec<c64>,
    /// The currents of the output branches, in kA: `n_steps × branches.len()` values.
    pub branch_is: Vec<c64>,
}

impl dyn NetworkSolver {
    pub fn is<T: NetworkSolver>(&self) -> bool {
        (self as &dyn Any).is::<T>()
    }

    pub fn downcast_ref<T: NetworkSolver>(&self) -> Option<&T> {
        (self as &dyn Any).downcast_ref::<T>()
    }

    pub fn downcast_mut<T: NetworkSolver>(&mut self) -> Option<&mut T> {
        (self as &mut dyn Any).downcast_mut::<T>()
    }
}

/// A funtion used to autoregister solvers that will be chosen and constructed using a key. It's given the solver's
/// parameters (JSON null for defaults), and returns an error if they're invalid.
pub type SolverConstructor = fn(NetworkModel, &serde_json::Value) -> Result<Box<dyn NetworkSolver>, String>;

/// Struct that allows solvers to autoregister themselves.
pub struct SolverPlugin {
    pub key: &'static str,
    pub constructor: SolverConstructor,
}

// Creates the means to autoregister solvers.
inventory::collect!(SolverPlugin);

/// Lists all the autoregistered solvers.
pub fn list_solvers() -> Vec<&'static str> {
    let mut keys: Vec<&'static str> = inventory::iter::<SolverPlugin>.into_iter().map(|e| e.key).collect();
    keys.sort_unstable();
    keys
}

/// Error type for creating solvers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SolverError {
    /// No solver is registered with the given key.
    UnknownSolver(String),
    /// The solver's parameters are invalid.
    InvalidParams(String),
    /// The solver doesn't support something, e.g. batch solves.
    Unsupported(String),
    /// A batch solve's specification is invalid: see [`NetworkSolvers::solve_batch`].
    InvalidBatch(String),
}

impl fmt::Display for SolverError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SolverError::UnknownSolver(key) => {
                write!(f, "unknown solver: {key}")?;
                let available = list_solvers();
                if available.is_empty() {
                    write!(f, " (no solvers registered)")
                } else {
                    write!(f, " (available: {})", available.join(", "))
                }
            }
            SolverError::InvalidParams(msg) => write!(f, "invalid solver parameters: {msg}"),
            SolverError::Unsupported(what) => write!(f, "the solver doesn't support {what}"),
            SolverError::InvalidBatch(msg) => write!(f, "invalid batch: {msg}"),
        }
    }
}

impl std::error::Error for SolverError {}

/// Constructs the correct solver that matches the supplied key.
pub fn solver_constructor(key: &str) -> Result<SolverConstructor, SolverError> {
    inventory::iter::<SolverPlugin>
        .into_iter()
        .find(|e| e.key == key)
        .map(|e| e.constructor)
        .ok_or_else(|| SolverError::UnknownSolver(key.to_owned()))
}

/// The solvers for a network, one per island, as returned by [`solve_network`] for reuse in later calls.
///
/// Records the [`Network::structure_hash`] of the network the solvers were created from, so that [`solve_network`] can
/// tell whether they can be reused.
pub struct NetworkSolvers {
    solver_name: String,
    params: serde_json::Value,
    structure_hash: u64,
    solvers: Vec<Box<dyn NetworkSolver>>,
}

impl NetworkSolvers {
    /// Creates new solvers for `netw`, one per island, using the solver with the given key and parameters (JSON null
    /// for defaults).
    pub fn new(netw: &Network, solver_name: &str, params: &serde_json::Value) -> Result<NetworkSolvers, SolverError> {
        let ctor = solver_constructor(solver_name)?;
        let structure_hash = netw.structure_hash();
        let solvers = NetworkModels::new(netw).islands.into_iter()
            .map(|nmod| ctor(nmod, params))
            .collect::<Result<_, _>>()
            .map_err(SolverError::InvalidParams)?;
        Ok(NetworkSolvers { solver_name: solver_name.to_string(), params: params.clone(), structure_hash, solvers })
    }

    /// The [`Network::structure_hash`] of the network the solvers were created from.
    pub fn structure_hash(&self) -> u64 {
        self.structure_hash
    }

    /// Solves a batch of steps, in which only the constant power components of some elements change, as given in
    /// `spec`, and returns the voltages of the chosen nodes and the voltages and currents of the chosen branches at
    /// each step, without changing the network. It's much faster than solving the network at each step, since
    /// nothing is read from or written to the network between steps.
    ///
    /// `netw` must have the same structure as the network the solvers were created from, and its values, other than
    /// the constant power components in `spec`, apply at every step. The solvers' parameters apply as usual, e.g.
    /// with `warm_start`, each step starts from the previous one's solution. Afterwards, the solvers can be reused as
    /// usual, e.g. by [`solve_network`].
    pub fn solve_batch(&mut self, netw: &Network, spec: &BatchSpec) -> Result<BatchResult, SolverError> {
        let invalid = |msg: String| Err(SolverError::InvalidBatch(msg));
        if netw.structure_hash() != self.structure_hash {
            return invalid("the network's structure has changed since the solvers were created".to_string());
        }
        for series in &spec.series {
            let Some(elem) = netw.element(&series.uid) else {
                return invalid(format!("no element {}", series.uid));
            };
            let n_entries = elem.borrow().s_const().len();
            if series.s.len() != spec.n_steps * n_entries {
                return invalid(format!(
                    "element {}: expected {} constant power values ({} steps of {n_entries}), not {}",
                    series.uid, spec.n_steps * n_entries, spec.n_steps, series.s.len()
                ));
            }
        }
        for nd in spec.nodes.iter().flatten() {
            if !netw.bus(&nd.b).is_some_and(|b| b.borrow().node(nd.p).is_some()) {
                return invalid(format!("no node {nd}"));
            }
        }
        for br in spec.branches.iter().flatten() {
            if !netw.element(&br.e).is_some_and(|e| br.b < e.borrow().live_n_branches()) {
                return invalid(format!("no branch {} of element {}", br.b, br.e));
            }
        }
        let nodes = spec.nodes.clone().unwrap_or_else(|| {
            netw.buses().flat_map(|b| {
                let b = b.borrow();
                b.nodes().map(|nd| NodeId {b: b.uid().to_string(), p: nd.phase()}).collect::<Vec<_>>()
            }).collect()
        });
        let branches = spec.branches.clone().unwrap_or_else(|| {
            netw.elements().flat_map(|e| {
                let e = e.borrow();
                (0..e.n_branches()).map(|b| BranchId {e: e.uid().to_string(), b}).collect::<Vec<_>>()
            }).collect()
        });

        // Outputs not in any island's model, e.g. the branches of elements that aren't live, stay zero.
        let n = spec.n_steps;
        let mut result = BatchResult {
            statuses: (0..n).map(|_| Vec::with_capacity(self.solvers.len())).collect(),
            node_vs: vec![c64::new(0.0, 0.0); n * nodes.len()],
            branch_vs: vec![c64::new(0.0, 0.0); n * branches.len()],
            branch_is: vec![c64::new(0.0, 0.0); n * branches.len()],
            nodes,
            branches,
        };
        for solver in self.solvers.iter_mut() {
            let statuses = solver.solve_batch(netw, spec, &mut result)?;
            for (step_statuses, status) in result.statuses.iter_mut().zip(statuses) {
                step_statuses.push(status);
            }
        }
        Ok(result)
    }

    /// The solvers, one per island.
    pub fn solvers(&self) -> &[Box<dyn NetworkSolver>] {
        &self.solvers
    }

    /// Mutable access to the solvers, one per island.
    pub fn solvers_mut(&mut self) -> &mut [Box<dyn NetworkSolver>] {
        &mut self.solvers
    }
}

/// Return value for solve_network.
///
/// [`solve_network`] splits the problem into network into islands, and records results for each island. It also returns
/// the solvers that were used by the [`solve_network`] call, for possible later reuse.
pub struct SolveNetworkResult {
    /// The solve statuses, per island, in the same order as [`NetworkSolvers::solvers`].
    pub statuses: Vec<SolverStatus>,
    /// The solvers that were used by the call.
    ///
    /// These are either the solvers passed into the call, or new ones if none were passed in or the network's
    /// structure had changed.
    pub solvers: NetworkSolvers,
}

/// Solves the network using the given solver (specified as a key), with the given parameters, as JSON, if any. The
/// parameters depend on the solver: for `nodal_rect`, see [`crate::nodal_rect_solver::Params`], e.g.
/// `{"method": "nr", "tol": 1e-8}`.
///
/// Accepts as the `solvers` argument optional [`NetworkSolvers`] from a previous call, which, if supplied, will be used
/// for the new solve call, meaning that we don't need to do the work of creating solvers from scratch. This makes it
/// much more efficient to perform multiple solve calls, e.g. solve the network every five minutes during a day long
/// horizon.
///
/// Each island is solved by its own solver, and if successful, the solution is propagated to the network; otherwise,
/// the island's voltages and currents are left as they were. A solver may decide that its island isn't supplied (e.g.
/// the `nodal_rect` solver requires a slack); it then doesn't solve it, but reports it as unsupplied (see
/// [`SolverStatusFlags::UNSUPPLIED`]), and treats it as de-energised, with zero voltages and currents.
///
/// Between calls, values in the network such as load powers and source setpoints may change, and reused solvers will
/// pick up the changes. Supplied solvers are only reused if they're for the same solver and parameters, and the
/// network's [`Network::structure_hash`] matches the one they were created from. Otherwise, e.g. if the structure has
/// changed (e.g. an element was added or taken out of service), new solvers are created instead.
///
/// # Examples
///
/// ```
/// # use griphos::{parse_ejson_file, solve_network, SolveNetworkResult};
/// let mut netw = parse_ejson_file("test_data/netw-i1l1s1.json").unwrap();
/// let SolveNetworkResult { statuses, solvers } = solve_network(&mut netw, "nodal_rect", None, None).unwrap();
/// // Can modify the network here...
/// let SolveNetworkResult { statuses, solvers } =
///     solve_network(&mut netw, "nodal_rect", Some(solvers), None).unwrap(); // Reuse solvers.
/// // With parameters:
/// let params = serde_json::json!({"method": "nr"});
/// let SolveNetworkResult { statuses, solvers } = solve_network(&mut netw, "nodal_rect", None, Some(&params)).unwrap();
/// ```
pub fn solve_network(
    netw: &mut Network,
    solver_name: &str,
    solvers: Option<NetworkSolvers>,
    params: Option<&serde_json::Value>,
) -> Result<SolveNetworkResult, SolverError> {
    let params = params.unwrap_or(&serde_json::Value::Null);
    let mut solvers = match solvers {
        Some(solvers)
            if solvers.solver_name == solver_name && &solvers.params == params
                && solvers.structure_hash == netw.structure_hash() => solvers,
        solvers => {
            if solvers.is_some() {
                info!("Solver, parameters or network structure changed: creating new solvers.");
            }
            NetworkSolvers::new(netw, solver_name, params)?
        }
    };
    let mut statuses: Vec<SolverStatus> = vec![];
    for solver in solvers.solvers.iter_mut() {
        let results = solver.solve(netw);
        if results.status.flags.contains(SolverStatusFlags::SUCCESS) {
            solver.propagate_to_network(netw);
        }
        statuses.push(results);
    }
    Ok(SolveNetworkResult { statuses, solvers })
}

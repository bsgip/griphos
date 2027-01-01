//! Nodal Rect Solver - a particular power flow solver.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use log::{debug, info};
use serde::Deserialize;
use petgraph::prelude::NodeIndex;
use petgraph::visit::EdgeRef;

use crate::foundation::*;
use crate::klu::KluFactors;
use crate::network::*;
use crate::network_model::*;
use crate::network_solvers::debug_csmat;
use crate::{
    BatchResult, BatchSpec, BranchId, NetworkSolver, SolverError, SolverPlugin, SolverStatus, SolverStatusFlags,
    SolverStatusItem,
};

fn name_maybe_idx(idx: Option<usize>) -> String {
    match idx {Some(i) => format!("{i}"), None => "*".to_string()}
}

fn name_vr(idx: Option<usize>) -> String {
    format!("vr_{}", name_maybe_idx(idx))
}

fn name_vi(idx: Option<usize>) -> String {
    format!("vi_{}", name_maybe_idx(idx))
}

fn name_ps_nd(idx: Option<usize>) -> String {
    format!("psn_{}", name_maybe_idx(idx))
}

fn name_qs_nd(idx: Option<usize>) -> String {
    format!("qsn_{}", name_maybe_idx(idx))
}

fn name_ps_br(idx: Option<usize>) -> String {
    format!("psb_{}", name_maybe_idx(idx))
}

fn name_qs_br(idx: Option<usize>) -> String {
    format!("qsb_{}", name_maybe_idx(idx))
}

fn name_eqn_kcl_re(idx: Option<usize>) -> String {
    format!("kclr_{}", name_maybe_idx(idx))
}

fn name_eqn_kcl_im(idx: Option<usize>) -> String {
    format!("kcli_{}", name_maybe_idx(idx))
}

fn name_eqn_vm_c_nd(idx: Option<usize>) -> String {
    format!("vmcn_{}", name_maybe_idx(idx))
}

fn name_eqn_vr_c_br(idx: Option<usize>) -> String {
    format!("vrcb_{}", name_maybe_idx(idx))
}

fn name_eqn_vi_c_br(idx: Option<usize>) -> String {
    format!("vicb_{}", name_maybe_idx(idx))
}

fn name_eqn_vm_c_br(idx: Option<usize>) -> String {
    format!("vmcb_{}", name_maybe_idx(idx))
}

/// Vc stands for Variable or Constant
#[derive(Clone, Debug)]
pub enum Vc {
    /// Variable with index i
    Var {i: usize},
    /// Constant with value x
    Const {x: f64},
}

impl Default for Vc {
    fn default() -> Self {
        Vc::Const {x: 0.0}
    }
}

impl Vc {
    fn val(&self, vars: &[f64]) -> f64 {
        match self {
            Vc::Var {i, ..} => vars[*i],
            Vc::Const {x} => *x,
        }
    }
}

/// Additional info all nodes.
#[derive(Clone, Debug)]
pub struct NodeInfo {
    pub vr: Vc,
    pub vi: Vc,
    pub ieqn_kcl_re: Option<usize>,
    pub ieqn_kcl_im: Option<usize>,
}

/// Additional info for PV or SL sources at branches.
#[derive(Clone, Debug, Default)]
pub struct BranchSrcInfo {
    pub ps: Vc,
    pub qs: Vc,
    pub ieqn_vr_c: Option<usize>,
    pub ieqn_vi_c: Option<usize>,
    pub ieqn_vm_c: Option<usize>,
}

/// Additional info for SL sources at nodes.
#[derive(Clone, Debug)]
pub struct SlNodeSrcInfo {
    m_br: usize,
}

/// Additional info for Pv sources at nodes.
#[derive(Clone, Debug)]
pub struct PvNodeSrcInfo {
    m_br: usize,
    pub ivar_qs: usize,
    pub ieqn_vm_c: usize,
}

/// Enum for different kinds of variables.
pub enum VarKind {
    // A real voltage variable.
    Vr {nd_idx: usize},
    // An imaginary voltage variable.
    Vi {nd_idx: usize},
    // A real voltage-controlled source power on a node.
    PsNd {nd_idx: usize},
    // A reactive voltage-controlled source power on a node.
    QsNd {nd_idx: usize},
    // A real voltage-controlled source power on a branch.
    PsBr {br_idx: usize},
    // A reactive voltage-controlled source power on a branch.
    QsBr {br_idx: usize},
}

/// Variable information.
pub struct VarInfo {
    /// The kind of the variable.
    kind: VarKind,
    /// The starting or nominal value of the variable.
    x0: f64,
}

impl VarInfo {
    /// Returns a display name for the variable.
    fn name(&self) -> String {
        match &self.kind {
            VarKind::Vr {nd_idx} => {name_vr(Some(*nd_idx))},
            VarKind::Vi {nd_idx} => {name_vi(Some(*nd_idx))},
            VarKind::PsNd {nd_idx} => {name_ps_nd(Some(*nd_idx))},
            VarKind::QsNd {nd_idx} => {name_qs_nd(Some(*nd_idx))},
            VarKind::PsBr {br_idx} => {name_ps_br(Some(*br_idx))},
            VarKind::QsBr {br_idx} => {name_qs_br(Some(*br_idx))},
        }
    }
}

/// Enum for different kinds of equations.
pub enum EqnKind {
    /// Real part of the KCL equation, for a given node.
    KclRe {nd_idx: usize},
    /// Imaginary part of the KCL equation, for a given node.
    KclIm {nd_idx: usize},
    /// Constant voltage magnitude constraint at a node.
    VmConstNd {nd_idx: usize, vm: f64},
    /// Real voltage constraint at a branch.
    VrConstBr {br_idx: usize, vr: f64},
    /// Imaginary voltage constraint at a branch.
    ViConstBr {br_idx: usize, vi: f64},
    /// Voltage magnitude constraint at a branch.
    VmConstBr {br_idx: usize, vm: f64},
}

impl EqnKind {
    /// Returns the display name for an [`EqnKind`].
    fn name(&self) -> String {
        match self {
            EqnKind::KclRe {nd_idx} => {name_eqn_kcl_re(Some(*nd_idx))},
            EqnKind::KclIm {nd_idx} => {name_eqn_kcl_im(Some(*nd_idx))},
            EqnKind::VmConstNd {nd_idx, ..} => {name_eqn_vm_c_nd(Some(*nd_idx))},
            EqnKind::VrConstBr {br_idx, ..} => {name_eqn_vr_c_br(Some(*br_idx))},
            EqnKind::ViConstBr {br_idx, ..} => {name_eqn_vi_c_br(Some(*br_idx))},
            EqnKind::VmConstBr {br_idx, ..} => {name_eqn_vm_c_br(Some(*br_idx))},
        }
    }
}

/// The solution method: see [`Params::method`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Method {
    /// Newton-Raphson: a fresh Jacobian is factorised at every iteration.
    Nr,
    /// A chord (simplified Newton) method: see [`Params::method`].
    Chord,
}

/// Solver parameters, which can be given as JSON (see [`crate::solve_network`]), e.g. `{"method": "nr", "tol": 1e-8}`.
/// Omitted parameters take their default values.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Params {
    /// Maximum iterations before giving up.
    pub max_iter: u32,
    /// Allowable tolerance for solution.
    pub tol: f64,
    /// Run in debug mode if true.
    pub debug_mode: bool,
    /// The solution method. With `chord` (the default), the Jacobian's factorisation is kept across iterations and
    /// solves, and only refactorised, with a fresh Jacobian, when an iteration doesn't reduce the residual by at least
    /// `chord_ratio`.
    pub method: Method,
    /// See `method`.
    pub chord_ratio: f64,
    /// As well as the residuals being below `tol`, convergence requires that the last step changed no voltage by more
    /// than `vtol_chord`, in pu of its bus's base voltage, if it used a kept factorisation (see `method`), or `vtol_nr`
    /// if it used a fresh Jacobian. The residuals alone don't measure voltage errors consistently: e.g. a residual just
    /// under `tol` can leave large voltage errors in weakly grounded sections. Steps with a kept factorisation converge
    /// only linearly, so they need the tighter `vtol_chord`, whereas the error after a Newton step is of the order of
    /// the square of the step.
    pub vtol_chord: f64,
    /// See `vtol_chord`.
    pub vtol_nr: f64,
    /// Start each solve from the previous solve's solution, if it succeeded, rather than from nominal voltages.
    pub warm_start: bool,
    /// Start cold solves from the no-load solution (without constant current and power components), which accounts
    /// for e.g. transformer phase shifts, rather than from nominal voltages. It's found at the first cold solve, and
    /// kept for later ones.
    pub no_load_start: bool,
}

impl Default for Params {
    /// Default parameters.
    fn default() -> Self {
        Params {
            max_iter: 50,
            tol: 1e-6,
            debug_mode: false,
            method: Method::Chord,
            chord_ratio: 0.5,
            vtol_chord: 1e-8,
            vtol_nr: 1e-3,
            warm_start: false,
            no_load_start: true,
        }
    }
}

/// The largest absolute value in `xs`, or 0 if it's empty.
fn max_abs(xs: &[f64]) -> f64 {
    xs.iter().fold(0.0, |m, x| m.max(x.abs()))
}

/// Calls `rhs(ieqn, x)` for each of the `y_const` terms in the KCL residuals, with voltages from `vars`, and
/// `jac(ieqn, ivar, x)` for each of their Jacobian terms, which don't depend on `vars`.
fn y_const_terms(
    nmod: &NetworkModel, node_infos: &[NodeInfo], vars: &[f64], mut rhs: impl FnMut(usize, f64),
    mut jac: impl FnMut(usize, usize, f64),
) {
    for (&c64 {re: gmn, im: bmn}, (m, n)) in nmod.y_const.iter() {
        let br_m = &nmod.nm_branches[m];
        let nd_info_im0 = &node_infos[br_m.nd_0_idx];
        let nd_info_im1 = &node_infos[br_m.nd_1_idx];

        let br_n = &nmod.nm_branches[n];
        let nd_info_in0 = &node_infos[br_n.nd_0_idx];
        let nd_info_in1 = &node_infos[br_n.nd_1_idx];

        let v_n_re = nd_info_in0.vr.val(vars) - nd_info_in1.vr.val(vars);
        let v_n_im = nd_info_in0.vi.val(vars) - nd_info_in1.vi.val(vars);

        for (nd_info_im, sgn_im) in [(&nd_info_im0, 1.0), (&nd_info_im1, -1.0)] {
            if let &Some(ieqn) = &nd_info_im.ieqn_kcl_re {
                rhs(ieqn, sgn_im * (gmn * v_n_re - bmn * v_n_im));

                for (nd_info_in, sgn_n) in [(&nd_info_in0, 1.0), (&nd_info_in1, -1.0)] {
                    let sgn = sgn_im * sgn_n;
                    if let &Vc::Var {i: ivar} = &nd_info_in.vr {
                        jac(ieqn, ivar, sgn * gmn);
                    }
                    if let &Vc::Var {i: ivar} = &nd_info_in.vi {
                        jac(ieqn, ivar, -sgn * bmn);
                    }
                }
            }

            if let Some(ieqn) = nd_info_im.ieqn_kcl_im {
                rhs(ieqn, sgn_im * (gmn * v_n_im + bmn * v_n_re));

                for (nd_info_in, sgn_n) in [(&nd_info_in0, 1.0), (&nd_info_in1, -1.0)] {
                    let sgn = sgn_im * sgn_n;
                    if let &Vc::Var {i: ivar} = &nd_info_in.vr {
                        jac(ieqn, ivar, sgn * bmn);
                    }
                    if let &Vc::Var {i: ivar} = &nd_info_in.vi {
                        jac(ieqn, ivar, sgn * gmn);
                    }
                }
            }
        }
    }
}

/// Rectangular nodal solver.
pub struct NodalRectSolver {
    params: Params,

    /// The [`NetworkModel`] for this solver.
    pub nmod: NetworkModel,

    /// The [`NodeInfo`]s.
    pub node_infos: Vec<NodeInfo>,

    /// The [`SlNodeSrcInfo`]s indexed by node index.
    pub sl_node_src_infos: HashMap<usize, SlNodeSrcInfo>,

    /// The [`PvNodeSrcInfo`]s indexed by node index.
    pub pv_node_src_infos: HashMap<usize, PvNodeSrcInfo>,

    /// The [`BranchSrcInfo`]s indexed by node index.
    pub branch_src_infos: HashMap<usize, BranchSrcInfo>,

    /// The variable infos.
    pub var_infos: Vec<VarInfo>,

    /// The equation kinds.
    pub eqn_kinds: Vec<EqnKind>,

    /// The variable values.
    pub vars: Vec<f64>,

    /// The RHS (equality constraint) values.
    pub rhs: Vec<f64>,

    /// CSC representation of the Jacobian matrix.
    pub jac_csc: CsMatI<f64, i32>, // i32 indexing for compatibility with KLU.

    /// The ordered indices into the CSC storage, for more efficient re-creation of the Jacobian.
    pub jac_csc_idxs: Vec<usize>,

    /// The linear (`y_const`) terms of the Jacobian, aligned with `jac_csc`'s data, which are the first `n_lin_adds`
    /// terms added to it; and their constant contributions to the residuals. See [`Self::assemble_linear`]. They're
    /// `None` until assembled, which is done once per solve.
    jac_lin: Option<Vec<f64>>,
    rhs_lin: Option<Vec<f64>>,
    n_lin_adds: usize,

    /// For each variable, the reciprocal of its bus's base voltage if it's a voltage, and otherwise 0, for measuring
    /// voltage changes in pu.
    var_v_base_inv: Vec<f64>,

    /// Whether the last solve succeeded, so its solution can be a warm start.
    last_solve_succeeded: bool,

    /// The no-load solution, used as the starting point for cold solves if `no_load_start`; `None` until it's been
    /// tried, and `Some(None)` if finding it failed.
    no_load_vars: Option<Option<Vec<f64>>>,

    /// For the chord method's fast steps (see [`Self::fast_chord_step`]): the nonzero entries of the nonlinear part
    /// of the factorised Jacobian `J₀`, `J_nlin = J₀ − J_lin`, as (row, column, value), and the `jac_lin` they were
    /// found with, since they're only valid while that's unchanged.
    j_nlin: Option<(Vec<(usize, usize, f64)>, Vec<f64>)>,

    /// The KLU factorisation of the Jacobian, kept between iterations and solves while its sparsity pattern is the
    /// same; created when first needed.
    klu: Option<KluFactors>,

    /// True if `nmod`'s values are known to be current, so the next solve needn't update them from the network.
    values_are_current: bool,

    /// True if the island has a slack. If not, it isn't supplied: it isn't solved, but reported as unsupplied (see
    /// [`SolverStatusFlags::UNSUPPLIED`]), and its voltages and currents are set to zero.
    supplied: bool,
}

impl NodalRectSolver {
    /// Creates a new solver with the given [`NetworkModel`].
    ///
    /// The first solve uses the values in `nmod` as they are, rather than updating them from the network; later solves
    /// update them first.
    ///
    /// If `nmod` has no slack, it isn't supplied, so the solver isn't set up: solving reports the island as unsupplied,
    /// and propagating sets its voltages and currents to zero.
    pub fn new(nmod: NetworkModel) -> NodalRectSolver {
        Self::with_params(nmod, Params::default())
    }

    /// Creates a new solver with the given [`NetworkModel`] and parameters: see [`Self::new`].
    pub fn with_params(nmod: NetworkModel, params: Params) -> NodalRectSolver {
        let supplied = has_slack(&nmod);
        let mut solver = NodalRectSolver {
            params,
            nmod,
            node_infos: vec![],
            sl_node_src_infos: HashMap::new(),
            pv_node_src_infos: HashMap::new(),
            branch_src_infos: HashMap::new(),
            var_infos: vec![],
            eqn_kinds: vec![],
            vars: vec![],
            rhs: vec![],
            jac_csc: CsMatI::empty(CompressedStorage::CSC, 0),
            jac_csc_idxs: vec![],
            jac_lin: None,
            rhs_lin: None,
            n_lin_adds: 0,
            var_v_base_inv: vec![],
            last_solve_succeeded: false,
            no_load_vars: None,
            j_nlin: None,
            klu: None,
            values_are_current: true,
            supplied,
        };

        if supplied {
            solver.init();
        }
        solver
    }

    /// Returns the number of variables or equivalently equations.
    pub fn ndim(&self) -> usize {
        self.vars.len()
    }

    /// Gathers the voltage source setpoints from `vmag_const` and `vang_const`.
    ///
    /// Returns, per node, the source branch and [vmag, vang] setpoints of any source between the node and ground, and,
    /// per branch, the [vmag, vang] setpoints of any source on an ungrounded branch.
    #[allow(clippy::type_complexity)]
    fn src_setpoints(&self) -> (Vec<(Option<usize>, [Option<f64>; 2])>, Vec<[Option<f64>; 2]>) {
        let mut nd_src_info: Vec<(Option<usize>, [Option<f64>; 2])> = vec![
            (None, [None, None]); self.nmod.nm_nodes.len()
        ];
        let mut br_src_info: Vec<[Option<f64>; 2]> = vec![[None, None]; self.nmod.nm_branches.len()];

        let mut f = |v: &CsVec<f64>, i: usize| {
            for (m_br, &x) in v.iter() {
                let br = &self.nmod.nm_branches[m_br];
                let nd0 = &self.nmod.nm_nodes[br.nd_0_idx];
                let nd1 = &self.nmod.nm_nodes[br.nd_1_idx];
                match (nd0.is_grounded, nd1.is_grounded) {
                    (false, false) => {
                        br_src_info[m_br][i] = Some(x);
                    },
                    (false, true) => {
                        nd_src_info[br.nd_0_idx].0 = Some(m_br);
                        assert!(nd_src_info[br.nd_0_idx].1[i].is_none(), "two node sources for node {i}");
                        nd_src_info[br.nd_0_idx].1[i] = Some(x);
                    },
                    (true, false) => {
                        nd_src_info[br.nd_0_idx].0 = Some(m_br);
                        assert!(nd_src_info[br.nd_1_idx].1[i].is_none(), "two node sources for node {i}");
                        nd_src_info[br.nd_1_idx].1[i] = Some(-x);
                    },
                    (true, true) => {
                        panic!("Voltage controlled branch with both nodes grounded.");
                    }
                }
            }
        };
        f(&self.nmod.vmag_const, 0);
        f(&self.nmod.vang_const, 1);

        (nd_src_info, br_src_info)
    }

    /// Initialize the solver to a starting state.
    pub fn init(&mut self) {
        if self.nmod.nm_nodes.is_empty() {return;}

        let (nd_src_info, br_src_info) = self.src_setpoints();

        let n_ground = self.nmod.nm_nodes.iter().filter(|nd| nd.is_grounded).count();
        let n_nd_sl = nd_src_info.iter().filter(|(_, [vmc, vac])| vmc.is_some() && vac.is_some()).count();
        let n_nd_pv = nd_src_info.iter().filter(|(_, [vmc, vac])| vmc.is_some() && vac.is_none()).count();
        let n_br_sl = br_src_info.iter().filter(|[vmc, vac]| vmc.is_some() && vac.is_some()).count();
        let n_br_pv = br_src_info.iter().filter(|[vmc, vac]| vmc.is_some() && vac.is_none()).count();
        let n_not_const = self.nmod.nm_nodes.len() - n_ground - n_nd_sl;
        let ndim = 2 * n_not_const + n_nd_pv + 2 * n_br_sl + n_br_pv;

        debug!("Nodal Solver");
        debug!("n_ground = {n_ground}");
        debug!("n_nd_sl = {n_nd_sl}");
        debug!("n_nd_pv = {n_nd_pv}");
        debug!("n_br_sl = {n_br_sl}");
        debug!("n_br_pv = {n_br_pv}");
        debug!("n_not_const = {n_not_const}");
        debug!("ndim = {ndim}");

        self.node_infos.clear(); self.node_infos.reserve(self.nmod.nm_nodes.len());

        self.sl_node_src_infos.clear();
        self.pv_node_src_infos.clear();
        self.branch_src_infos.clear();

        self.var_infos.clear(); self.var_infos.reserve(ndim);
        self.eqn_kinds.clear(); self.eqn_kinds.reserve(ndim);

        let mut idim: usize = 0;

        for (i_nd, (nd, nsi)) in self.nmod.nm_nodes.iter().zip(nd_src_info.iter()).enumerate() {
            if nd.is_grounded {
                // Ground node
                self.node_infos.push(
                    NodeInfo {vr: Vc::Const {x: 0.0}, vi: Vc::Const {x: 0.0}, ieqn_kcl_re: None, ieqn_kcl_im: None}
                );
            }
            else {
                match nsi {
                    (Some(m_br), [Some(vmc), Some(vac)]) => {
                        // Slack node
                        let c64 {re: vrc, im: vic} = p!(*vmc, *vac);
                        self.node_infos.push(
                            NodeInfo {
                                vr: Vc::Const {x: vrc},
                                vi: Vc::Const {x: vic},
                                ieqn_kcl_re: None,
                                ieqn_kcl_im: None,
                            }
                        );

                        self.sl_node_src_infos.insert(
                            i_nd,
                            SlNodeSrcInfo {
                                m_br: *m_br,
                            }
                        );
                    },
                    (Some(m_br), [Some(vmc), None]) => {
                        // PV node
                        let x0 = vmc * nd.v_nom / nd.v_nom.abs();
                        self.node_infos.push(
                            NodeInfo {
                                vr: Vc::Var {i: idim},
                                vi: Vc::Var {i: idim + 1},
                                ieqn_kcl_re: Some(idim),
                                ieqn_kcl_im: Some(idim + 1)
                            }
                        );

                        self.pv_node_src_infos.insert(
                            i_nd,
                            PvNodeSrcInfo {
                                m_br: *m_br,
                                ivar_qs: idim + 2,
                                ieqn_vm_c: idim + 2,
                            }
                        );

                        self.var_infos.push(VarInfo {kind:VarKind::Vr {nd_idx: i_nd}, x0: x0.re});
                        self.var_infos.push(VarInfo {kind: VarKind::Vi {nd_idx: i_nd}, x0: x0.im});
                        self.var_infos.push(VarInfo {kind: VarKind::QsNd {nd_idx: i_nd}, x0: 0.0});

                        self.eqn_kinds.push(EqnKind::KclRe {nd_idx: i_nd});
                        self.eqn_kinds.push(EqnKind::KclIm {nd_idx: i_nd});
                        self.eqn_kinds.push(EqnKind::VmConstNd {nd_idx: i_nd, vm: *vmc});

                        idim += 3;
                    },
                    (None, [None, None]) => {
                        // PQ Node
                        self.node_infos.push(
                            NodeInfo {
                                vr: Vc::Var {i: idim},
                                vi: Vc::Var {i: idim + 1},
                                ieqn_kcl_re: Some(idim),
                                ieqn_kcl_im: Some(idim + 1),
                            }
                        );

                        self.var_infos.push(VarInfo {kind: VarKind::Vr {nd_idx: i_nd}, x0: nd.v_nom.re});
                        self.var_infos.push(VarInfo {kind: VarKind::Vi {nd_idx: i_nd}, x0: nd.v_nom.im});

                        self.eqn_kinds.push(EqnKind::KclRe {nd_idx: i_nd});
                        self.eqn_kinds.push(EqnKind::KclIm {nd_idx: i_nd});

                        idim += 2;
                    },
                    _ => panic!("Unexpected ctrl type")
                }
            }
        }

        for (m_br, bgi) in br_src_info.iter().enumerate() {
            match bgi {
                [Some(vmc), Some(vac)] => {
                    // Slack branch
                    let c64 {re: vr, im: vi} = p!(*vmc, *vac);
                    self.branch_src_infos.insert(
                        m_br,
                        BranchSrcInfo {
                            ps: Vc::Var { i: idim },
                            qs: Vc::Var { i: idim + 1 },
                            ieqn_vr_c: Some(idim),
                            ieqn_vi_c: Some(idim),
                            ..Default::default()
                        }
                    );

                    self.var_infos.push(VarInfo {kind: VarKind::PsBr {br_idx: m_br}, x0: 0.0});
                    self.var_infos.push(VarInfo {kind: VarKind::QsBr {br_idx: m_br}, x0: 0.0});

                    self.eqn_kinds.push(EqnKind::VrConstBr {br_idx: m_br, vr});
                    self.eqn_kinds.push(EqnKind::ViConstBr {br_idx: m_br, vi});

                    idim += 2;
                },
                [Some(vmc), None] => {
                    // PV branch
                    self.branch_src_infos.insert(
                        m_br,
                        BranchSrcInfo {
                            qs: Vc::Var { i: idim },
                            ieqn_vm_c: Some(idim),
                            ..Default::default()
                        }
                    );

                    self.var_infos.push(VarInfo {kind: VarKind::QsBr {br_idx: m_br}, x0: 0.0});

                    self.eqn_kinds.push(EqnKind::VmConstBr {br_idx: m_br, vm: *vmc});

                    idim += 1;
                },
                _ => {}
            }
        }

        self.vars = vec![0.0; ndim];
        self.rhs = vec![0.0; ndim];
        self.jac_csc = CsMatI::empty(CompressedStorage::CSC, 0);
        self.jac_csc_idxs.clear();
        self.jac_lin = None;
        self.rhs_lin = None;
        self.n_lin_adds = 0;
        self.klu = None;
        self.var_v_base_inv = self.var_infos.iter().map(|vi| match vi.kind {
            VarKind::Vr {nd_idx} | VarKind::Vi {nd_idx} => {
                let v_base = self.nmod.nm_nodes[nd_idx].v_base;
                if v_base > 0.0 {1.0 / v_base} else {0.0}
            },
            _ => 0.0,
        }).collect();
        self.last_solve_succeeded = false;
        self.no_load_vars = None;
        self.j_nlin = None;

        assert!(idim == ndim);
        assert!(self.node_infos.len() == self.nmod.nm_nodes.len());
        assert!(self.sl_node_src_infos.len() == n_nd_sl);
        assert!(self.pv_node_src_infos.len() == n_nd_pv);
        assert!(self.branch_src_infos.len() == n_br_sl + n_br_pv);
        assert!(self.var_infos.len() == ndim);
        assert!(self.eqn_kinds.len() == ndim);
    }

    /// Finds the no-load solution, without the constant current and power components, by Newton's method from nominal
    /// voltages, returning `None` if that fails.
    fn find_no_load_vars(&mut self) -> Option<Vec<f64>> {
        let (i_const, s_const) = (self.nmod.i_const.clone(), self.nmod.s_const.clone());
        self.nmod.i_const.map_inplace(|_| C_ZERO);
        self.nmod.s_const.map_inplace(|_| C_ZERO);
        self.init_vars();
        let mut converged = false;
        for _ in 0..self.params.max_iter {
            self.prepare_for_iter(true);
            if self.rhs.iter().all(|x| x.abs() < self.params.tol) {
                converged = true;
                break;
            }
            let klu = match self.klu.as_mut() {
                Some(klu) => Ok(klu),
                None => KluFactors::new(&self.jac_csc).map(|klu| self.klu.insert(klu)),
            };
            if klu.and_then(|klu| klu.solve(&mut self.jac_csc, &mut self.rhs)).is_err() {
                break;
            }
            self.update_vars_after_solve();
        }
        (self.nmod.i_const, self.nmod.s_const) = (i_const, s_const);
        converged.then(|| self.vars.clone())
    }

    fn init_vars(&mut self) {
        debug!("init_vars");

        for (var, var_info) in self.vars.iter_mut().zip(self.var_infos.iter()) {
            *var = var_info.x0;
        }
    }

    /// Refreshes the voltage source setpoints that [`Self::init`] copied out of `vmag_const` and `vang_const`.
    ///
    /// Assumes that only setpoint values, not the structure, have changed since [`Self::init`]. Unlike calling
    /// [`Self::init`] again, this preserves the Jacobian sparsity pattern and ordering.
    fn update_setpoints(&mut self) {
        debug!("update_setpoints");

        let (nd_src_info, br_src_info) = self.src_setpoints();

        for &i_nd in self.sl_node_src_infos.keys() {
            let (_, [Some(vmc), Some(vac)]) = nd_src_info[i_nd] else {
                unreachable!("slack node {i_nd} lost its setpoints");
            };
            let c64 {re: vrc, im: vic} = p!(vmc, vac);
            self.node_infos[i_nd].vr = Vc::Const {x: vrc};
            self.node_infos[i_nd].vi = Vc::Const {x: vic};
        }

        for var_info in self.var_infos.iter_mut() {
            let (VarKind::Vr {nd_idx} | VarKind::Vi {nd_idx}) = var_info.kind else { continue };
            if !self.pv_node_src_infos.contains_key(&nd_idx) { continue; }
            let (_, [Some(vmc), None]) = nd_src_info[nd_idx] else {
                unreachable!("PV node {nd_idx} lost its setpoint");
            };
            let v_nom = self.nmod.nm_nodes[nd_idx].v_nom;
            let x0 = vmc * v_nom / v_nom.abs();
            var_info.x0 = if matches!(var_info.kind, VarKind::Vr {..}) {x0.re} else {x0.im};
        }

        for eqn_kind in self.eqn_kinds.iter_mut() {
            match eqn_kind {
                EqnKind::KclRe {..} | EqnKind::KclIm {..} => {},
                EqnKind::VmConstNd {nd_idx, vm} => {
                    *vm = nd_src_info[*nd_idx].1[0].expect("PV node lost its setpoint");
                },
                EqnKind::VrConstBr {br_idx, vr} => {
                    let [Some(vmc), Some(vac)] = br_src_info[*br_idx] else { unreachable!("slack branch lost setpoints") };
                    *vr = p!(vmc, vac).re;
                },
                EqnKind::ViConstBr {br_idx, vi} => {
                    let [Some(vmc), Some(vac)] = br_src_info[*br_idx] else { unreachable!("slack branch lost setpoints") };
                    *vi = p!(vmc, vac).im;
                },
                EqnKind::VmConstBr {br_idx, vm} => {
                    *vm = br_src_info[*br_idx][0].expect("PV branch lost its setpoint");
                },
            }
        }
    }

    /// Assembles the linear (`y_const`) terms of the Jacobian, in the existing sparsity pattern, into `jac_lin`, and
    /// their constant contributions to the KCL residuals (from known voltages) into `rhs_lin`.
    fn assemble_linear(&mut self) {
        let mut jac_lin = vec![0.0; self.jac_csc.nnz()];
        let mut rhs_lin = vec![0.0; self.ndim()];
        let zeros = vec![0.0; self.vars.len()];
        let idxs = &self.jac_csc_idxs;
        let mut pos = 0;
        y_const_terms(&self.nmod, &self.node_infos, &zeros, |i, x| rhs_lin[i] += x, |_, _, x| {
            jac_lin[idxs[pos]] += x;
            pos += 1;
        });
        debug_assert_eq!(pos, self.n_lin_adds);
        self.jac_lin = Some(jac_lin);
        self.rhs_lin = Some(rhs_lin);
    }

    /// Records `J_nlin = J₀ − J_lin` for fast chord steps, after factorising the Jacobian `J₀` in `jac_csc`.
    fn capture_j_nlin(&mut self) {
        if self.jac_lin.is_none() {
            self.assemble_linear();
        }
        let jac_lin = self.jac_lin.as_ref().unwrap();
        let (indptr, indices, data) = (self.jac_csc.indptr(), self.jac_csc.indices(), self.jac_csc.data());
        let mut j_nlin = vec![];
        for j in 0..self.jac_csc.cols() {
            for k in indptr.outer_inds_sz(j) {
                let x = data[k] - jac_lin[k];
                if x != 0.0 {
                    j_nlin.push((indices[k] as usize, j, x));
                }
            }
        }
        self.j_nlin = Some((j_nlin, jac_lin.clone()));
    }

    /// Takes a fast chord step, returning the largest voltage change, in pu. It solves
    /// `J₀ x' = J_nlin x − rhs_lin − g(x)` for the new variables `x'`, using the kept factorisation of `J₀`, where
    /// `g(x)` are the residual terms other than the linear ones. That's the same as the chord step
    /// `x' = x − J₀⁻¹ r(x)`, where `r(x) = J_lin x + rhs_lin + g(x)` are the residuals, but the linear terms `J_lin x`
    /// cancel, so its cost depends on the number of nonlinear (e.g. load and source) terms rather than the size of the
    /// network.
    fn fast_chord_step(&mut self) -> Result<f64, String> {
        if self.rhs_lin.is_none() {
            self.assemble_linear();
        }
        self.prepare_nonlinear();
        let rhs_lin = self.rhs_lin.as_ref().unwrap();
        for (r, l) in self.rhs.iter_mut().zip(rhs_lin) {
            *r = -*r - l;
        }
        let (j_nlin, _) = self.j_nlin.as_ref().unwrap();
        for &(i, j, x) in j_nlin {
            self.rhs[i] += x * self.vars[j];
        }
        self.klu.as_mut().unwrap().solve_existing(&mut self.rhs)?;
        let mut dv_max: f64 = 0.0;
        for ((var, &x_new), v_base_inv) in self.vars.iter_mut().zip(&self.rhs).zip(&self.var_v_base_inv) {
            dv_max = dv_max.max((x_new - *var).abs() * v_base_inv);
            *var = x_new;
        }
        Ok(dv_max)
    }

    /// Computes the residuals into `rhs` and, if `with_jac` (or if the Jacobian's sparsity pattern hasn't been
    /// established yet), the Jacobian into `jac_csc`.
    fn prepare_for_iter(&mut self, with_jac: bool) {
        self.prepare_terms(with_jac, true);
    }

    /// Computes into `rhs` only the residual terms other than the linear (`y_const`) ones, which
    /// [`Self::fast_chord_step`] needs. The Jacobian's sparsity pattern must already be established.
    fn prepare_nonlinear(&mut self) {
        assert!(self.jac_csc.nnz() > 0, "the Jacobian's sparsity pattern isn't established");
        self.prepare_terms(false, false);
    }

    /// See [`Self::prepare_for_iter`] and [`Self::prepare_nonlinear`].
    fn prepare_terms(&mut self, with_jac: bool, with_linear: bool) {
        debug!("prepare_for_iter");

        let ndim = self.ndim();

        // Initialize rhs to 0.0
        for x in self.rhs.iter_mut() {
            *x = 0.0
        }

        enum JacTarget {
            Tri {
                tri: TriMatI<f64, i32>,
                order: Vec<(usize, usize)>,
            },
            Existing {
                pos: usize,
            },
            /// The Jacobian isn't wanted.
            Skip,
        }

        impl JacTarget {
            fn add(&mut self, jac_csc: &mut CsMatI<f64, i32>, ordered_indices: &[usize], i: usize, j: usize, x: f64) {
                match self {
                    JacTarget::Tri { tri, order } => {
                        tri.add_triplet(i, j, x);
                        order.push((i, j));
                    }
                    JacTarget::Existing { pos } => {
                        let idx = ordered_indices[*pos];
                        jac_csc.data_mut()[idx] += x;
                        *pos += 1;
                    }
                    JacTarget::Skip => {}
                }
            }

            fn finalize(self, jac_csc: &mut CsMatI<f64, i32>, ordered_indices: &mut Vec<usize>) {
                match self {
                    JacTarget::Tri { tri, order } => {
                        *jac_csc = tri.to_csc();
                        ordered_indices.clear();
                        ordered_indices.reserve(order.len());
                        for (i, j) in order {
                            let idx = jac_csc
                                .nnz_index(i, j)
                                .expect("triplet (i,j) must exist in the finalized pattern")
                            .0;
                            ordered_indices.push(idx);
                        }
                    }
                    JacTarget::Existing { pos } => {
                        debug_assert_eq!(
                            pos,
                            ordered_indices.len(),
                            "call count changed between iterations — ordered_indices assumes a stable call order"
                        );
                    }
                    JacTarget::Skip => {}
                }
            }
        }

        let mut jac_target = if self.jac_csc.nnz() == 0 {
            JacTarget::Tri { tri: TriMatI::new((ndim, ndim)), order: vec![] }
        } else if with_jac {
            JacTarget::Existing { pos: self.n_lin_adds }
        } else {
            JacTarget::Skip
        };

        // Terms involving y_const in KCL. These are linear: their Jacobian entries don't depend on the variables, so
        // after the first iteration, which establishes the Jacobian's sparsity pattern, they're assembled once per
        // solve (see [`Self::assemble_linear`]), and their residuals are found by multiplying by the variables.
        if let JacTarget::Tri {tri, order} = &mut jac_target {
            let rhs = &mut self.rhs;
            y_const_terms(&self.nmod, &self.node_infos, &self.vars, |i, x| rhs[i] += x, |i, j, x| {
                tri.add_triplet(i, j, x);
                order.push((i, j));
            });
            self.n_lin_adds = order.len();
        } else if with_linear {
            if self.jac_lin.is_none() || self.rhs_lin.is_none() {
                self.assemble_linear();
            }
            let (jac_lin, rhs_lin) = (self.jac_lin.as_ref().unwrap(), self.rhs_lin.as_ref().unwrap());
            if with_jac {
                self.jac_csc.data_mut().copy_from_slice(jac_lin);
            }
            self.rhs.copy_from_slice(rhs_lin);
            let (indptr, indices) = (self.jac_csc.indptr(), self.jac_csc.indices());
            for (j, &x) in self.vars.iter().enumerate() {
                if x != 0.0 {
                    for k in indptr.outer_inds_sz(j) {
                        self.rhs[indices[k] as usize] += jac_lin[k] * x;
                    }
                }
            }
        }

        // Terms involving i_const in KCL
        for (m, c64 {re: cm, im: dm}) in self.nmod.i_const.iter() {
            let br_m = &self.nmod.nm_branches[m];
            let nd_info_im0 = &self.node_infos[br_m.nd_0_idx];
            let nd_info_im1 = &self.node_infos[br_m.nd_1_idx];

            let v_m_re = nd_info_im0.vr.val(&self.vars) - nd_info_im1.vr.val(&self.vars);
            let v_m_im = nd_info_im0.vi.val(&self.vars) - nd_info_im1.vi.val(&self.vars);
            let v_m_mag_2 = v_m_re.powi(2) + v_m_im.powi(2);
            let v_m_mag = v_m_mag_2.sqrt();
            let v_m_mag_n3 = v_m_mag.powi(-3);

            let add_kclr0 = (cm * v_m_re + dm * v_m_im) / v_m_mag;
            let add_kcli0 = (-dm * v_m_re + cm * v_m_im) / v_m_mag;
            let temp = v_m_mag_n3 * (cm * v_m_im - dm * v_m_re);
            let d_kclr0_dvr0 = v_m_im * temp;
            let d_kclr0_dvi0 = -v_m_re * temp;
            let temp = v_m_mag_n3 * (dm * v_m_im + cm * v_m_re);
            let d_kcli0_dvr0 = -v_m_im * temp;
            let d_kcli0_dvi0 = v_m_re * temp;

            for (nd_info_ima, sgn_ima) in [(&nd_info_im0, 1.0), (&nd_info_im1, -1.0)] {
                if let Some(ieqn) = nd_info_ima.ieqn_kcl_re {
                    self.rhs[ieqn] += sgn_ima * add_kclr0;
                    for (nd_info_imb, sgn_imb) in [(&nd_info_im0, 1.0), (&nd_info_im1, -1.0)] {
                        let sgn = sgn_ima * sgn_imb;

                        if let &Vc::Var {i: ivar} = &nd_info_imb.vr {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, sgn * d_kclr0_dvr0);
                        }

                        if let &Vc::Var {i: ivar} = &nd_info_imb.vi {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, sgn * d_kclr0_dvi0);
                        }
                    }
                }
                if let Some(ieqn) = nd_info_ima.ieqn_kcl_im {
                    self.rhs[ieqn] += sgn_ima * add_kcli0;
                    for (nd_info_imb, sgn_imb) in [(&nd_info_im0, 1.0), (&nd_info_im1, -1.0)] {
                        let sgn = sgn_ima * sgn_imb;

                        if let &Vc::Var {i: ivar} = &nd_info_imb.vr {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, sgn * d_kcli0_dvr0);
                        }

                        if let &Vc::Var {i: ivar} = &nd_info_imb.vi {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, sgn * d_kcli0_dvi0);
                        }

                    }
                }
            }
        }

        // Terms involving s_const in KCL
        for (m, c64 {re: pm, im: qm}) in self.nmod.s_const.iter() {
            let br_m = &self.nmod.nm_branches[m];
            let nd_info_im0 = &self.node_infos[br_m.nd_0_idx];
            let nd_info_im1 = &self.node_infos[br_m.nd_1_idx];

            let v_m_re = nd_info_im0.vr.val(&self.vars) - nd_info_im1.vr.val(&self.vars);
            let v_m_im = nd_info_im0.vi.val(&self.vars) - nd_info_im1.vi.val(&self.vars);
            let v_m_mag_2 = v_m_re.powi(2) + v_m_im.powi(2);
            let v_m_mag_n4 = v_m_mag_2.powi(-2);

            let add_kclr0 = (pm * v_m_re + qm * v_m_im) / v_m_mag_2;
            let add_kcli0 = (pm * v_m_im - qm * v_m_re) / v_m_mag_2;
            let d_kclr0_dvr0 = (-pm * (v_m_re.powi(2) - v_m_im.powi(2)) - 2.0 * qm * v_m_im * v_m_re) * v_m_mag_n4;
            let d_kclr0_dvi0 = (qm * (v_m_re.powi(2) - v_m_im.powi(2)) - 2.0 * pm * v_m_im * v_m_re) * v_m_mag_n4;
            let d_kcli0_dvr0 = d_kclr0_dvi0;
            let d_kcli0_dvi0 = -d_kclr0_dvr0;

            for (nd_info_ima, sgn_ima) in [(&nd_info_im0, 1.0), (&nd_info_im1, -1.0)] {
                if let Some(ieqn) = nd_info_ima.ieqn_kcl_re {
                    self.rhs[ieqn] += sgn_ima * add_kclr0;

                    for (nd_info_imb, sgn_imb) in [(&nd_info_im0, 1.0), (&nd_info_im1, -1.0)] {
                        let sgn = sgn_ima * sgn_imb;

                        if let &Vc::Var {i: ivar} = &nd_info_imb.vr {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, sgn * d_kclr0_dvr0);
                        }

                        if let &Vc::Var {i: ivar} = &nd_info_imb.vi {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, sgn * d_kclr0_dvi0);
                        }
                    }
                }

                if let Some(ieqn) = nd_info_ima.ieqn_kcl_im {
                    self.rhs[ieqn] += sgn_ima * add_kcli0;

                    for (nd_info_imb, sgn_imb) in [(&nd_info_im0, 1.0), (&nd_info_im1, -1.0)] {
                        let sgn = sgn_ima * sgn_imb;

                        if let &Vc::Var {i: ivar} = &nd_info_imb.vr {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, sgn * d_kcli0_dvr0);
                        }

                        if let &Vc::Var {i: ivar} = &nd_info_imb.vi {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, sgn * d_kcli0_dvi0);
                        }
                    }
                }

            }
        }

        // Terms involving node qs in KCL; constant voltage magnitude for nodes.
        // Note we're being a bit more general here to accommodate some possible small future design changes.
        // It should make almost zero difference computationally.
        for (&i, nsi_i) in self.pv_node_src_infos.iter() {
            let nd_info_i = &self.node_infos[i];
            let vr_i = nd_info_i.vr.val(&self.vars);
            let vi_i = nd_info_i.vi.val(&self.vars);
            let vr_i_2 = vr_i.powi(2);
            let vi_i_2 = vi_i.powi(2);
            let vm_i_2 = vr_i_2 + vi_i_2;
            let v2_i_diff = vr_i_2 - vi_i_2;
            let vm_i_n4 = vm_i_2.powi(-2);

            let qs = self.vars[nsi_i.ivar_qs];

            if let Some(ieqn) = nd_info_i.ieqn_kcl_re {
                self.rhs[ieqn] += -qs * vi_i / vm_i_2;

                jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, nsi_i.ivar_qs, -vi_i / vm_i_2);

                if let Vc::Var {i: ivar} = nd_info_i.vr {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, 2.0 * qs * vi_i * vr_i * vm_i_n4);
                }

                if let Vc::Var {i: ivar} = nd_info_i.vi {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, -qs * v2_i_diff * vm_i_n4);
                }
            }

            if let Some(ieqn) = nd_info_i.ieqn_kcl_im {
                self.rhs[ieqn] += qs * vr_i / vm_i_2;

                jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, nsi_i.ivar_qs, vr_i / vm_i_2);

                if let Vc::Var {i: ivar} = nd_info_i.vr {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, -qs * v2_i_diff * vm_i_n4);
                }

                if let Vc::Var {i: ivar} = nd_info_i.vi {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, -2.0 * qs * vi_i * vr_i * vm_i_n4);
                }
            }

            let EqnKind::VmConstNd { nd_idx: _, vm } = self.eqn_kinds[nsi_i.ieqn_vm_c] else {
                unreachable!("expected VmCOnstNd");
            };
            self.rhs[nsi_i.ieqn_vm_c] = vr_i.powi(2) + vi_i.powi(2) - vm.powi(2);

            if let Vc::Var {i: ivar} = nd_info_i.vr {
                jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, nsi_i.ieqn_vm_c, ivar, 2.0 * vr_i);
            }

            if let Vc::Var {i: ivar} = nd_info_i.vi {
                jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, nsi_i.ieqn_vm_c, ivar, 2.0 * vi_i);
            }
        }

        // Terms involving branch ps and qs in KCL
        for (&m, bgi_m) in self.branch_src_infos.iter() {
            let br_m = &self.nmod.nm_branches[m];
            let nd_info_im0 = &self.node_infos[br_m.nd_0_idx];
            let nd_info_im1 = &self.node_infos[br_m.nd_0_idx];
            let vr_m = nd_info_im0.vr.val(&self.vars) - nd_info_im1.vr.val(&self.vars);
            let vi_m = nd_info_im0.vr.val(&self.vars) - nd_info_im1.vr.val(&self.vars);
            let vr_m_2 = vr_m.powi(2);
            let vi_m_2 = vi_m.powi(2);
            let vm_m_2 = vr_m_2 + vi_m_2;
            let vm_m_n4 = vm_m_2.powi(-2);
            let v2_m_diff = vr_m_2 - vi_m_2;

            let ps_m = bgi_m.ps.val(&self.vars);
            let qs_m = bgi_m.qs.val(&self.vars);

            for (nd_info_ima, sgn_ima) in [(&nd_info_im0, 1.0), (&nd_info_im1, -1.0)] {
                if let Some(ieqn) = nd_info_ima.ieqn_kcl_re {
                    self.rhs[ieqn] += sgn_ima * (-ps_m * vr_m - qs_m * vi_m) / vm_m_2;

                    for (nd_info_imb, sgn_imb) in [(&nd_info_im0, 1.0), (&nd_info_im1, -1.0)] {
                        let sgn = sgn_ima * sgn_imb;
                        if let Vc::Var{i: ivar} = bgi_m.ps {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, -sgn * vr_m / vm_m_2);
                        }

                        if let Vc::Var{i: ivar} = bgi_m.qs {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, -sgn * vi_m / vm_m_2);
                        }

                        if let Vc::Var {i: ivar} = nd_info_imb.vr {
                            jac_target.add(
                                &mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar,
                                (ps_m * v2_m_diff + 2.0 * qs_m * vi_m * vr_m) * vm_m_n4
                            );
                        }

                        if let Vc::Var {i: ivar} = nd_info_imb.vi {
                            jac_target.add(
                                &mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar,
                                (-qs_m * v2_m_diff + 2.0 * ps_m * vi_m * vr_m) * vm_m_n4
                            );
                        }
                    }
                }
                if let Some(ieqn) = nd_info_ima.ieqn_kcl_im {
                    self.rhs[ieqn] += sgn_ima * (qs_m * vr_m - ps_m * vi_m) / vm_m_2;

                    for (nd_info_imb, sgn_imb) in [(&nd_info_im0, 1.0), (&nd_info_im1, -1.0)] {
                        let sgn = sgn_ima * sgn_imb;
                        if let Vc::Var{i: ivar} = bgi_m.ps {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, -sgn * vi_m / vm_m_2);
                        }

                        if let Vc::Var{i: ivar} = bgi_m.qs {
                            jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, sgn * vr_m / vm_m_2);
                        }

                        if let Vc::Var {i: ivar} = nd_info_imb.vr {
                            jac_target.add(
                                &mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar,
                                (-qs_m * v2_m_diff + 2.0 * ps_m * vi_m * vr_m) * vm_m_n4
                            );
                        }

                        if let Vc::Var {i: ivar} = nd_info_imb.vi {
                            jac_target.add(
                                &mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar,
                                (-ps_m * v2_m_diff - 2.0 * qs_m * vi_m * vr_m) * vm_m_n4
                            );
                        }
                    }
                }
            }

            if let Some(ieqn) = bgi_m.ieqn_vr_c && let EqnKind::VrConstBr{br_idx: _, vr} = self.eqn_kinds[ieqn] {
                self.rhs[ieqn] = vr_m - vr;

                if let Vc::Var {i: ivar} = nd_info_im0.vr {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, 1.0);
                }

                if let Vc::Var {i: ivar} = nd_info_im1.vr {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, -1.0);
                }
            }

            if let Some(ieqn) = bgi_m.ieqn_vi_c && let EqnKind::ViConstBr{br_idx: _, vi} = self.eqn_kinds[ieqn] {
                self.rhs[ieqn] = vi_m - vi;

                if let Vc::Var {i: ivar} = nd_info_im0.vi {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, 1.0);
                }

                if let Vc::Var {i: ivar} = nd_info_im1.vi {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, -1.0);
                }
            }

            if let Some(ieqn) = bgi_m.ieqn_vm_c && let EqnKind::VmConstBr{br_idx: _, vm} = self.eqn_kinds[ieqn] {
                self.rhs[ieqn] = vm_m_2 - vm.powi(2);

                if let Vc::Var {i: ivar} = nd_info_im0.vr {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, 2.0 * vr_m);
                }

                if let Vc::Var {i: ivar} = nd_info_im1.vr {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, -2.0 * vr_m);
                }

                if let Vc::Var {i: ivar} = nd_info_im0.vi {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, 2.0 * vi_m);
                }

                if let Vc::Var {i: ivar} = nd_info_im1.vi {
                    jac_target.add(&mut self.jac_csc, &self.jac_csc_idxs, ieqn, ivar, -2.0 * vi_m);
                }
            }
        }

        jac_target.finalize(&mut self.jac_csc, &mut self.jac_csc_idxs);
    }

    /// Updates the variables after solving, returning the largest change in a voltage, in pu.
    fn update_vars_after_solve(&mut self) -> f64 {
        // On exit, RHS will contain the solution to J Delta x = rhs. Since NR normally solves J Delta x = -rhs
        // to determine the update, the solution to this system is actually the negative of the update, that we
        // need to *subtract* rather than add to the variables.
        let mut dv_max: f64 = 0.0;
        for ((vari, rhsi), v_base_inv) in self.vars.iter_mut().zip(self.rhs.iter()).zip(&self.var_v_base_inv) {
            *vari -= rhsi;
            dv_max = dv_max.max(rhsi.abs() * v_base_inv);
        }
        dv_max
    }

    fn v_br(&self, m_br: usize) -> c64 {
        let br_m = &self.nmod.nm_branches[m_br];
        let nd_info_im0 = &self.node_infos[br_m.nd_0_idx];
        let nd_info_im1 = &self.node_infos[br_m.nd_1_idx];
        c![
            nd_info_im0.vr.val(&self.vars) - nd_info_im1.vr.val(&self.vars),
            nd_info_im0.vi.val(&self.vars) - nd_info_im1.vi.val(&self.vars)
        ]
    }

    /// The current in model branch `m`, as [`Self::propagate_to_model`] finds for every branch, given the rows of
    /// `y_const` in `y_csr` and the model's slack node for each slack source branch in `sl_nodes`.
    fn i_br(&self, m: usize, y_csr: &CsMat<c64>, sl_nodes: &HashMap<usize, usize>) -> c64 {
        if let Some(&i_nd) = sl_nodes.get(&m) {
            // As in propagate_to_model: the current drawn is the mismatch of the currents from the node's branches.
            let mut tot_i_in = C_ZERO;
            for edge in self.nmod.structure_graph.edges(NodeIndex::new(i_nd)) {
                let m_e = edge.id().index();
                let sgn = if i_nd == self.nmod.nm_branches[m_e].nd_0_idx {-1.0} else {1.0};
                tot_i_in += sgn * self.i_br_excl_slack(m_e, y_csr);
            }
            let sgn = if i_nd == self.nmod.nm_branches[m].nd_0_idx {1.0} else {-1.0};
            self.i_br_excl_slack(m, y_csr) + sgn * tot_i_in
        } else {
            self.i_br_excl_slack(m, y_csr)
        }
    }

    /// The current in model branch `m`, excluding any from a slack node source: see [`Self::i_br`].
    fn i_br_excl_slack(&self, m: usize, y_csr: &CsMat<c64>) -> c64 {
        let mut i = C_ZERO;
        if let Some(row) = y_csr.outer_view(m) {
            for (n, &y_mn) in row.iter() {
                i += y_mn * self.v_br(n);
            }
        }
        if let Some(&i_m) = self.nmod.i_const.get(m) {
            let v_m = self.v_br(m);
            i += i_m.conj() * v_m / v_m.norm();
        }
        if let Some(&s_m) = self.nmod.s_const.get(m) {
            i += s_m.conj() / self.v_br(m).conj();
        }
        if let Some(bsi) = self.branch_src_infos.get(&m) {
            if let Vc::Var {i: ivar_ps} = bsi.ps {
                i -= self.vars[ivar_ps] / self.v_br(m).conj();
            }
            if let Vc::Var {i: ivar_qs} = bsi.qs {
                i += c!(0.0, self.vars[ivar_qs]) / self.v_br(m).conj();
            }
        }
        for nsi in self.pv_node_src_infos.values().filter(|nsi| nsi.m_br == m) {
            i -= c!(0.0, self.vars[nsi.ivar_qs]) / self.v_br(m).conj();
        }
        i
    }

    fn propagate_to_model(&mut self) {
        for (nd, nd_info) in self.nmod.nm_nodes.iter_mut().zip(self.node_infos.iter()) {
            nd.v = Some(c!(nd_info.vr.val(&self.vars), nd_info.vi.val(&self.vars)))
        }

        for br in self.nmod.nm_branches.iter_mut() {
            if let Some(v0) = self.nmod.nm_nodes[br.nd_0_idx].v && let Some(v1) = self.nmod.nm_nodes[br.nd_1_idx].v {
                br.v_01 = Some(v0 - v1);
            }
            br.i_01 = Some(C_ZERO);
        }

        // Terms involving y_const
        for (&y_mn, (m, n)) in self.nmod.y_const.iter() {
            let v_n = self.v_br(n);
            let br_m = &mut self.nmod.nm_branches[m];
            let br_m_i = br_m.i_01.as_mut().expect("invariant violated for branch current");
            *br_m_i += y_mn * v_n;
        }

        // Terms involving i_const
        for (m, &i_m) in self.nmod.i_const.iter() {
            let v_m = self.v_br(m);
            let br_m_i = self.nmod.nm_branches[m].i_01.as_mut().expect("invariant violated for branch current");
            *br_m_i += i_m.conj() * v_m / v_m.norm();
        }

        // Terms involving s_const
        for (m, &s_m) in self.nmod.s_const.iter() {
            let v_m = self.v_br(m);
            let br_m_i = self.nmod.nm_branches[m].i_01.as_mut().expect("invariant violated for branch current");
            *br_m_i += s_m.conj() / v_m.conj();
        }

        // Current from branch sources
        for (&m, bsi) in self.branch_src_infos.iter() {
            if let Vc::Var { i: ivar_ps } = bsi.ps {
                let v_m = self.v_br(m);
                let br_m_i = self.nmod.nm_branches[m].i_01.as_mut().expect("invariant violated for branch current");
                *br_m_i -= self.vars[ivar_ps] / v_m.conj();
            }

            if let Vc::Var { i: ivar_qs } = bsi.qs {
                let v_m = self.v_br(m);
                let br_m_i = self.nmod.nm_branches[m].i_01.as_mut().expect("invariant violated for branch current");
                *br_m_i += c!(0.0, self.vars[ivar_qs]) / v_m.conj();
            }
        }

        // Current from PV nodes.
        for nsi in self.pv_node_src_infos.values() {
            let br = &mut self.nmod.nm_branches[nsi.m_br];
            let br_v_conj = br.v_01.as_ref().expect("invariant violated for branch voltage").conj();
            let br_i = br.i_01.as_mut().expect("invariant violated for branch current");
            let qs = self.vars[nsi.ivar_qs];
            *br_i -= c!(0.0, qs) / br_v_conj;
        }

        // Current from SL nodes. These are special and the only way we have to calculate them is to work out the
        // mismatch of the current entering the slack node from other branches.
        // TODO: This is rather tricky and brittle. Another plan would be to just add the variables for i_r and i_i to
        // the slack node.
        for (&i_nd, nsi) in self.sl_node_src_infos.iter() {
            let mut tot_i_in = C_ZERO;
            for edge in self.nmod.structure_graph.edges(NodeIndex::new(i_nd)) {
                let m = edge.id().index();
                let br_m = &self.nmod.nm_branches[m];
                assert!(i_nd == br_m.nd_0_idx || i_nd == br_m.nd_1_idx);
                let sgn = if i_nd == br_m.nd_0_idx {-1.0} else {1.0}; // Sign for injection into i_nd.
                tot_i_in += sgn * br_m.i_01.expect("invariant violated for branch current");
            }
            let br_m = &mut self.nmod.nm_branches[nsi.m_br];
            assert!(i_nd == br_m.nd_0_idx || i_nd == br_m.nd_1_idx);
            let sgn = if i_nd == br_m.nd_0_idx {1.0} else {-1.0}; // Sign for draw out of i_nd.
            let br_i = br_m.i_01.as_mut().expect("invariant violated for branch current");
            *br_i += sgn * tot_i_in;
        }
    }

    fn log_node_infos(&self, log: impl Fn(std::fmt::Arguments)) {
        log(format_args!("Nodes:"));
        for (i, nd_info) in self.node_infos.iter().enumerate() {
            log(
                format_args!(
                    "    {: <4}: vr = {: <24} vi = {: <24}",
                    i, format!("{:?}", nd_info.vr), format!("{:?}", nd_info.vi)
                )
            );
        }
    }

    /// Prints the node infos to debug log.
    pub fn debug_node_infos(&self) {
        if log::log_enabled!(log::Level::Debug) {
            self.log_node_infos(|args| debug!("{}", args));
        }
    }

    /// Prints the node infos to info log.
    pub fn info_node_infos(&self) {
        if log::log_enabled!(log::Level::Info) {
            self.log_node_infos(|args| info!("{}", args));
        }
    }

    fn log_node_src_infos(&self, log: impl Fn(std::fmt::Arguments)) {
        log(format_args!("Node Srcs:"));
        for (i_ns, (i_nd, ns_info)) in self.pv_node_src_infos.iter().enumerate() {
            log(format_args!(
                "    {: <4}: nd = {: <4} qs = {: <24}", i_ns, i_nd, format!("{:?}", ns_info.ivar_qs)
            ));
        }
    }

    /// Prints the node-src infos to debug log.
    pub fn debug_node_src_infos(&self) {
        if log::log_enabled!(log::Level::Debug) {
            self.log_node_src_infos(|args| debug!("{}", args));
        }
    }

    /// Prints the node-src infos to info log.
    pub fn info_node_src_infos(&self) {
        if log::log_enabled!(log::Level::Info) {
            self.log_node_src_infos(|args| info!("{}", args));
        }
    }

    fn log_branch_src_infos(&self, log: impl Fn(std::fmt::Arguments)) {
        log(format_args!("Branch Srcs:"));
        for (i_bg, (i_nd, bg_info)) in self.branch_src_infos.iter().enumerate() {
            log(format_args!(
                "    {: <4}: br = {: <4} ps = {: <24} qs = {: <24}",
                i_bg, i_nd, format!("{:?}", bg_info.ps), format!("{:?}", bg_info.qs)
            ));
        }
    }

    /// Prints the branch-src infos to debug log.
    pub fn debug_branch_src_infos(&self) {
        if log::log_enabled!(log::Level::Debug) {
            self.log_branch_src_infos(|args| debug!("{}", args));
        }
    }

    /// Prints the branch-src infos to info log.
    pub fn info_branch_src_infos(&self) {
        if log::log_enabled!(log::Level::Info) {
            self.log_branch_src_infos(|args| info!("{}", args));
        }
    }

    fn log_vars(&self, log: impl Fn(std::fmt::Arguments)) {
        log(format_args!("Variables:"));
        for (var_info, var) in self.var_infos.iter().zip(self.vars.iter()) {
            log(format_args!("    {:>10} = {:<16.8}", var_info.name(), var));
        }
    }

    /// Prints the variable infos to debug log.
    pub fn debug_vars(&self) {
        if log::log_enabled!(log::Level::Debug) {
            self.log_vars(|args| debug!("{}", args));
        }
    }

    /// Prints the variable infos to info log.
    pub fn info_vars(&self) {
        if log::log_enabled!(log::Level::Info) {
            self.log_vars(|args| info!("{}", args));
        }
    }

    fn log_eqns(&self, log: impl Fn(std::fmt::Arguments)) {
        log(format_args!("Equations:"));
        for (eqn_kind, eqn) in self.eqn_kinds.iter().zip(self.rhs.iter()) {
            log(format_args!("    {:>10} = {:<16.8}", eqn_kind.name(), eqn));
        }
    }

    /// Prints the equation infos to debug log.
    pub fn debug_eqns(&self) {
        if log::log_enabled!(log::Level::Debug) {
            self.log_eqns(|args| debug!("{}", args));
        }
    }

    /// Prints the equation infos to info log.
    pub fn info_eqns(&self) {
        if log::log_enabled!(log::Level::Info) {
            self.log_eqns(|args| info!("{}", args));
        }
    }

    /// Using a small delta x, compares the delta rhs computed using jac with that computed directly from RHS
    ///
    /// Returns (delta_jac, delta_rhs, error)
    pub fn test_jac_against_rhs_ij(&mut self, i: usize, j: usize) -> (f64, f64, bool, f64) {

        let dxj = 1e-8;
        let max_allowed_err = 1e-6;

        let x0: Vec<f64> = self.vars.clone();
        let reset_x = |vars: &mut [f64]| {for (xi, x0i) in vars.iter_mut().zip(x0.iter()) {*xi = *x0i;}};

        reset_x(&mut self.vars);
        self.prepare_for_iter(true);
        let jij: f64 = self.jac_csc.get(i, j).copied().unwrap_or(0.0);
        debug!("i {} j {} jij {}", i, j, jij);
        let answer_jac = jij * dxj;

        reset_x(&mut self.vars);
        self.prepare_for_iter(true);
        let rhsma: f64 = self.rhs[i];
        debug!("RHS A {i} {rhsma}");

        self.vars[j] += dxj;
        self.prepare_for_iter(true);
        let rhsmb: f64 = self.rhs[i];
        debug!("RHS B {i} {rhsmb}");

        let answer_rhs = rhsmb - rhsma;
        let err = (answer_jac - answer_rhs).abs();
        if err > max_allowed_err {debug!("ERR! {i} {j} {err:e}")};
        debug!("TEST_JAC_AGAINST_RHS ({i}, {j}): jac: {} rhs: {} err: {}", answer_jac, answer_rhs, err);
        (answer_jac, answer_rhs, err <= max_allowed_err, err)
    }
}

impl NetworkSolver for NodalRectSolver {
    fn solve(&mut self, netw: &Network) -> SolverStatus {
        debug!("solve");

        if !self.supplied {
            // De-energised: zero voltages and currents, which are then propagated to the network as usual.
            self.nmod.nm_nodes.iter_mut().for_each(|nd| nd.v = Some(C_ZERO));
            self.nmod.nm_branches.iter_mut().for_each(|br| (br.v_01, br.i_01) = (Some(C_ZERO), Some(C_ZERO)));
            let mut status = SolverStatus::default();
            status.status.flags = SolverStatusFlags::SUCCESS | SolverStatusFlags::UNSUPPLIED;
            return status;
        }

        let start = Instant::now();
        self.refresh_values(netw);
        let mut status = self.solve_values();
        if status.status.flags.contains(SolverStatusFlags::SUCCESS) {
            self.propagate_to_model();
        }
        status.status.total_time_s = start.elapsed().as_secs_f64();
        status
    }

    fn propagate_to_network(&self, netw: &mut Network) {
        self.nmod.propagate_to_network(netw);
    }

    fn solve_batch(
        &mut self, netw: &Network, spec: &BatchSpec, result: &mut BatchResult,
    ) -> Result<Vec<SolverStatus>, SolverError> {
        // The outputs in this island, as (output index, model node or branch index).
        let nodes: Vec<(usize, usize)> = result.nodes.iter().enumerate()
            .filter_map(|(k, nd_id)| self.nmod.nd_id_to_nd_idx.get(nd_id).map(|&i| (k, i)))
            .collect();
        let branches: Vec<(usize, usize)> = result.branches.iter().enumerate()
            .filter_map(|(k, br_id)| self.nmod.eb_to_br_idx.get(br_id).map(|&m| (k, m)))
            .collect();
        let (n_nodes, n_branches) = (result.nodes.len(), result.branches.len());

        if !self.supplied {
            // De-energised: the outputs stay zero.
            let mut status = SolverStatus::default();
            status.status.flags = SolverStatusFlags::SUCCESS | SolverStatusFlags::UNSUPPLIED;
            return Ok(vec![status; spec.n_steps]);
        }

        // The series values in this island, as (series index, entries per step, entry index, model branch index).
        let mut entries = vec![];
        for (i_series, series) in spec.series.iter().enumerate() {
            let s_const = netw.element(&series.uid).expect("validated").borrow().s_const();
            for (i_entry, &(b, _)) in s_const.iter().enumerate() {
                let br_id = BranchId {e: series.uid.clone(), b};
                if let Some(&m) = self.nmod.eb_to_br_idx.get(&br_id) {
                    entries.push((i_series, s_const.len(), i_entry, m));
                }
            }
        }

        self.refresh_values(netw);
        let y_csr = self.nmod.y_const.to_csr();
        let sl_nodes: HashMap<usize, usize> =
            self.sl_node_src_infos.iter().map(|(&i_nd, nsi)| (nsi.m_br, i_nd)).collect();

        let mut statuses = Vec::with_capacity(spec.n_steps);
        for t in 0..spec.n_steps {
            for &(i_series, n_entries, i_entry, m) in &entries {
                *self.nmod.s_const.get_mut(m).expect("constant power entry") =
                    spec.series[i_series].s[t * n_entries + i_entry];
            }
            let start = Instant::now();
            let mut status = self.solve_values();
            let ok = status.status.flags.contains(SolverStatusFlags::SUCCESS);
            let nan = c64::new(f64::NAN, f64::NAN);
            for &(k, i_nd) in &nodes {
                let nd_info = &self.node_infos[i_nd];
                result.node_vs[t * n_nodes + k] =
                    if ok {c!(nd_info.vr.val(&self.vars), nd_info.vi.val(&self.vars))} else {nan};
            }
            for &(k, m) in &branches {
                (result.branch_vs[t * n_branches + k], result.branch_is[t * n_branches + k]) =
                    if ok {(self.v_br(m), self.i_br(m, &y_csr, &sl_nodes))} else {(nan, nan)};
            }
            status.status.total_time_s = start.elapsed().as_secs_f64();
            statuses.push(status);
        }

        // The next solve updates the values from the network again.
        self.values_are_current = false;
        Ok(statuses)
    }
}

impl NodalRectSolver {
    /// Updates the model's values from the network (unless they're current), and resets what depends on them.
    fn refresh_values(&mut self, netw: &Network) {
        if !self.values_are_current {
            self.nmod.update_values(netw);
            self.update_setpoints();
        }
        self.values_are_current = false;
        self.jac_lin = None;
        self.rhs_lin = None;
        if self.j_nlin.is_some() {
            self.assemble_linear();
            if self.j_nlin.as_ref().map(|(_, jac_lin)| jac_lin) != self.jac_lin.as_ref() {
                // The linear part has changed since the factorisation, so fast chord steps can't be used until the
                // next one.
                self.j_nlin = None;
            }
        }
    }

    /// Solves with the model's current values, from the starting point that the parameters choose, returning the
    /// status.
    fn solve_values(&mut self) -> SolverStatus {
        let mut status = SolverStatus::default();

        if !(self.params.warm_start && self.last_solve_succeeded) {
            if self.params.no_load_start && self.no_load_vars.is_none() {
                self.no_load_vars = Some(self.find_no_load_vars());
            }
            match &self.no_load_vars {
                Some(Some(vars)) => self.vars.copy_from_slice(vars),
                _ => self.init_vars(),
            }
        }

        let mut converged: bool = self.ndim() == 0; // It's possible to set up problems with no vars and eqs.

        if !converged {
            // Only for debug output, and costly to build for large networks.
            let names = log::log_enabled!(log::Level::Debug).then(|| {
                let var_names: Vec<String> = self.var_infos.iter().map(|vi| vi.name()).collect();
                let eqn_names: Vec<String> = self.eqn_kinds.iter().map(|ei| ei.name()).collect();
                (var_names, eqn_names)
            });

            // The largest voltage change in the last step, in pu, and whether the next step needs a fresh Jacobian.
            let mut prev_dv: Option<f64> = None;
            let mut need_fresh = false;

            // Each iteration takes a step, except the last, which only records the final status: either the
            // convergence check, or exceeding max_iter.
            for i in 0..=self.params.max_iter {
                info!("Iteration {i}");

                let start_iter = Instant::now();
                status.iteration_statuses.push(SolverStatusItem::default());

                if i == self.params.max_iter {
                    info!("Exceeded max iter");
                    self.prepare_for_iter(false);
                    let iter_status = status.iteration_statuses.last_mut().unwrap();
                    let residual = max_abs(&self.rhs);
                    (iter_status.initial_residual, iter_status.final_residual) = (residual, residual);
                    iter_status.flags |= SolverStatusFlags::MAX_ITER_EXCEEDED;
                    converged = false;
                    break;
                }

                // A fresh Jacobian is needed unless we're keeping the factorisation (chord) and there is one. Chord
                // steps are fast (see [`Self::fast_chord_step`]) if possible.
                let factorised = self.klu.as_ref().is_some_and(|klu| klu.is_factorised());
                let fresh = self.params.method == Method::Nr || !factorised || need_fresh;
                let fast = !fresh && self.j_nlin.is_some();
                let mut residual = f64::NAN;
                let mut linear_solver_time_s = 0.0;
                let result = if fast {
                    self.fast_chord_step()
                } else {
                    self.prepare_for_iter(fresh);
                    self.debug_node_infos();
                    self.debug_node_src_infos();
                    self.debug_branch_src_infos();
                    self.debug_vars();
                    self.debug_eqns();
                    if let Some((var_names, eqn_names)) = &names {
                        debug_csmat(&self.jac_csc, Some("J"), Some(eqn_names), Some(var_names));
                    }
                    residual = max_abs(&self.rhs);
                    info!("residual = {residual}");
                    let start_ls = Instant::now();
                    let klu = match self.klu.as_mut() {
                        Some(klu) => Ok(klu),
                        None => KluFactors::new(&self.jac_csc).map(|klu| self.klu.insert(klu)),
                    };
                    let result = klu.and_then(|klu| {
                        if fresh {klu.solve(&mut self.jac_csc, &mut self.rhs)} else {klu.solve_existing(&mut self.rhs)}
                    });
                    linear_solver_time_s = start_ls.elapsed().as_secs_f64();
                    result.map(|()| {
                        if fresh && self.params.method == Method::Chord {
                            self.capture_j_nlin();
                        }
                        self.update_vars_after_solve()
                    })
                };

                let iter_status = status.iteration_statuses.last_mut().unwrap();
                (iter_status.initial_residual, iter_status.final_residual) = (residual, f64::NAN);
                iter_status.linear_solver_time_s = linear_solver_time_s;
                let dv = match result {
                    Ok(dv) => dv,
                    Err(e) => {
                        info!("solve_klu failed: {e}");
                        iter_status.flags |= SolverStatusFlags::FAILURE | SolverStatusFlags::LINEAR_SOLVER_FAILURE;
                        break;
                    }
                };
                iter_status.flags |= SolverStatusFlags::SUCCESS;
                info!("largest voltage change = {dv:e} pu (fresh Jacobian: {fresh}, fast: {fast})");
                debug!("Updated vars:");
                self.debug_vars();

                // If the kept factorisation isn't converging well enough, refactorise with a fresh Jacobian.
                need_fresh = !fresh && prev_dv.is_some_and(|dv0| dv > self.params.chord_ratio * dv0);
                prev_dv = Some(dv);

                // If the step was small enough, check the residuals.
                if dv < if fresh {self.params.vtol_nr} else {self.params.vtol_chord} {
                    self.prepare_for_iter(false);
                    let residual = max_abs(&self.rhs);
                    status.iteration_statuses.last_mut().unwrap().final_residual = residual;
                    if residual < self.params.tol {
                        info!("Converged, with residual = {} vs tolerance {}", residual, self.params.tol);
                        status.iteration_statuses.last_mut().unwrap().total_time_s = start_iter.elapsed().as_secs_f64();
                        let mut final_status = SolverStatusItem::default();
                        (final_status.initial_residual, final_status.final_residual) = (residual, residual);
                        final_status.flags |= SolverStatusFlags::SUCCESS;
                        status.iteration_statuses.push(final_status);
                        converged = true;
                        break;
                    }
                    need_fresh |= !fresh;
                }

                status.iteration_statuses.last_mut().unwrap().total_time_s = start_iter.elapsed().as_secs_f64();
            }
        }

        let combine_final_flags = if converged {
            SolverStatusFlags::SUCCESS
        } else {
            SolverStatusFlags::FAILURE | SolverStatusFlags::MAX_ITER_EXCEEDED
        };
        status = status.finalize(Some(combine_final_flags));

        let iteration_residuals: Vec<_> = status.iteration_statuses.iter()
            .map(|x| (x.initial_residual, x.final_residual)).collect();

        info!("Converged = {:?}", converged);
        info!("iteration_residuals = {:?}", iteration_residuals);
        debug!("Final vars:");
        self.debug_vars();
        self.last_solve_succeeded = converged;
        status
    }
}

// Does the model have a slack branch, i.e. one with both a controlled voltage magnitude and angle?
fn has_slack(nmod: &NetworkModel) -> bool {
    let vang_idxs: HashSet<usize> = nmod.vang_const.indices().iter().copied().collect();
    nmod.vmag_const.indices().iter().any(|i| vang_idxs.contains(i))
}

inventory::submit! {
    SolverPlugin {
        key: "nodal_rect",
        constructor: |nmod, params| {
            let params = if params.is_null() {
                Params::default()
            } else {
                Params::deserialize(params).map_err(|e| e.to_string())?
            };
            Ok(Box::new(NodalRectSolver::with_params(nmod, params)))
        },
    }
}

#[cfg(test)]
mod tests {
    use rand::RngExt;
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use crate::nodal_rect_solver::*;
    use crate::test_networks::*;
    use crate::graph::graph_dot;
    use crate::{NetworkSolver, SolverStatusFlags};

    fn test_network(netw: Network) {
        let master = NetworkModel::new_master(&netw).unwrap();
        let islands = master.islands().unwrap();
        debug!("There are {} islands", islands.len());
        for nmod in islands.into_iter() {
            debug!("Solve network island");
            debug!("structure_graph:\n{:}", graph_dot(&nmod.structure_graph));
            debug!("network:\n{:?}", netw);
            let mut solver = NodalRectSolver::new(nmod);
            let result = solver.solve(&netw);
            assert!(result.status.flags.contains(SolverStatusFlags::SUCCESS));
        }
    }

    #[test] fn test_solver_y() {
        configure_logging();
        test_network(test_netw_y(c!(1.0, 0.0)));
    }

    #[test] fn test_solver_y_cplx() {
        configure_logging();
        test_network(test_netw_y(c!(1.0, 1.2)));
    }

    #[test] fn test_solver_s() {
        configure_logging();
        test_network(test_netw_s(c!(0.123, 0.0)));
    }

    #[test] fn test_solver_s_cplx() {
        configure_logging();
        test_network(test_netw_s(c!(0.123, 0.0234)));
    }

    // Solves an unsupplied network, and checks that it's reported as unsupplied (and successful), with zero voltages.
    // Without the check for a slack, the solver would "converge" with nonsense voltages: for a single constant S
    // connection, each iteration doubles the voltage and halves the residual until it's below the tolerance; for two
    // connections with opposite powers, any voltage solves the equations, so it stays at its initial value.
    fn check_unsupplied(mut netw: Network) {
        let result = crate::solve_network(&mut netw, "nodal_rect", None, None).unwrap();
        assert!(!result.statuses.is_empty());
        for status in result.statuses.iter() {
            assert!(status.status.flags.contains(SolverStatusFlags::SUCCESS | SolverStatusFlags::UNSUPPLIED));
        }
        for bus in netw.buses() {
            assert!(bus.borrow().vs().all(|v| v == C_ZERO), "bus {} has non-zero voltages", bus.borrow().uid());
        }
    }

    #[test] fn test_solver_unsupplied_s() {
        configure_logging();
        check_unsupplied(test_netw_unsupplied_s(c!(0.123, 0.0)));
    }

    #[test] fn test_solver_unsupplied_s_pair() {
        configure_logging();
        check_unsupplied(test_netw_unsupplied_s_pair(c!(0.123, 0.0), c!(-0.123, 0.0)));
    }

    #[test] fn test_solver_yy() {
        configure_logging();
        test_network(test_netw_yy(c!(0.123, 0.0)));
    }

    #[test] fn test_solver_yy_cplx() {
        configure_logging();
        test_network(test_netw_yy(c!(0.123, 0.123)));
    }

    #[test] fn test_solver_ys() {
        configure_logging();
        test_network(test_netw_ys(c!(1.0, 0.0), c!(0.1, 0.0)));
    }

    #[test] fn test_solver_ys_cplx() {
        configure_logging();
        test_network(test_netw_ys(c!(3.15, 1.0), c!(0.123, 0.11)));
    }

    #[test] fn test_solver_tx() {
        configure_logging();
        test_network(test_netw_tx());
    }

    // A constant current component draws a current of constant magnitude, whose angle follows its voltage, so the power
    // it draws is |v| i. This is checked for all three phases, since the voltage angles of phases B and C aren't zero.
    // The load is behind a line, so that its voltages are solved for rather than fixed by the source.
    #[test] fn test_solver_i_const_phasing() {
        configure_logging();
        let mut netw = Network::new();
        let abcn = vec![Phase::A, Phase::B, Phase::C, Phase::N];
        netw.add_bus(Bus::new("bus", abcn.clone(), 1.0)).unwrap();
        netw.add_bus(Bus::new("bus_ld", abcn.clone(), 1.0)).unwrap();
        let nodes: Vec<NodeId> = abcn.iter().map(|p| nd_id!("bus", *p)).collect();
        let nodes_ld: Vec<NodeId> = abcn.iter().map(|p| nd_id!("bus_ld", *p)).collect();
        netw.add_element(crate::Source::new_wye_slack(1.0, 3, true).into_element("src", nodes.clone(), true)).unwrap();
        let line = crate::Line::new_from_sym_seq(c!(0.1, 0.3), c!(0.3, 0.9), 3).unwrap();
        netw.add_element(line.into_element("line", nodes[..3].to_vec(), nodes_ld[..3].to_vec())).unwrap();
        let i = vec![c!(0.1, 0.02), c!(0.2, -0.03), c!(0.15, 0.01)];
        netw.add_element(crate::Load::new_wye(3, None, Some(i.clone()), None, true).into_element("ld", nodes_ld)).unwrap();

        let result = crate::solve_network(&mut netw, "nodal_rect", None, None).unwrap();
        assert!(result.statuses.iter().all(|s| s.status.flags.contains(SolverStatusFlags::SUCCESS)));

        let ld = netw.element("ld").unwrap();
        let line = netw.element("line").unwrap();
        for ((br, br_line), i_m) in ld.borrow().branches().zip(line.borrow().branches()).zip(&i) {
            let (s, s_expected) = (br.v() * br.i().conj(), br.v().norm() * i_m);
            assert!((s - s_expected).norm() < 1e-9, "power drawn {s} vs |v| i = {s_expected}");
            assert!((br_line.i() - br.i()).norm() < 1e-6, "line current {} vs load current {}", br_line.i(), br.i());
        }
    }

    #[test] fn test_solver_large_a() {
        configure_logging();
        test_network(test_netw_large_a());
    }

    #[test] fn test_solver_large_b() {
        configure_logging();
        test_network(test_netw_large_b());
    }

    fn test_jac_against_rhs(netw: Network) {
        let mut rng = StdRng::seed_from_u64(42);

        let master = NetworkModel::new_master(&netw).unwrap();
        let islands = master.islands().unwrap();
        debug!("There are {} islands", islands.len());
        for nmod in islands.into_iter() {
            debug!("Solve network island");
            debug!("structure_graph:\n{}", graph_dot(&nmod.structure_graph));
            debug!("network:\n{:?}", netw);

            let mut solver = NodalRectSolver::new(nmod);
            solver.init_vars();

            for (var, var_info) in solver.vars.iter_mut().zip(solver.var_infos.iter()) {
                *var = var_info.x0 + rng.random_range(-0.1..0.1);
            }

            solver.debug_vars();

            let var_names: Vec<String> = solver.var_infos.iter().map(|vi| vi.name()).collect();
            let eqn_names: Vec<String> = solver.eqn_kinds.iter().map(|ei| ei.name()).collect();

            #[allow(clippy::type_complexity)]
            let mut bad: Vec<((String, String), (f64, f64, f64))> = vec![];
            for (i, eqn_name) in eqn_names.iter().enumerate() {
                for (j, var_name) in var_names.iter().enumerate() {
                    debug!("{}", "=".repeat(80));
                    debug!("test_jac_against_rhs {}:{} {}:{}", i, eqn_name, j, var_name);
                    let (delta_jac, delta_rhs, ok, err) = solver.test_jac_against_rhs_ij(i, j);
                    if !ok {
                        bad.push(((eqn_names[i].clone(), var_names[j].clone()), (delta_jac, delta_rhs, err)));
                    }
                }
            }
            assert!(bad.is_empty(), "Test failed for elements {:?}", bad);
        }
    }

    #[test] fn test_jac_against_rhs_ejson_i1l1s1() {
        configure_logging();
        test_jac_against_rhs(test_netw_ejson("netw-i1l1s1.json"));
    }

    #[test] fn test_jac_against_rhs_ejson_i2l2s2() {
        configure_logging();
        test_jac_against_rhs(test_netw_ejson("netw-i2l2s2.json"));
    }

    #[test] fn test_jac_against_rhs_ejson_i3l3s3() {
        configure_logging();
        test_jac_against_rhs(test_netw_ejson("netw-i3l3s3.json"));
    }

    #[test] fn test_jac_against_rhs_y() {
        configure_logging();
        test_jac_against_rhs(test_netw_y(c!(0.658, 0.0)));
    }

    #[test] fn test_jac_against_rhs_y_cplx() {
        configure_logging();
        test_jac_against_rhs(test_netw_y(c!(0.658, 0.123)));
    }

    #[test] fn test_jac_against_rhs_s() {
        configure_logging();
        test_jac_against_rhs(test_netw_s(c!(0.5, 0.0)));
    }

    #[test] fn test_jac_against_rhs_s_cplx() {
        configure_logging();
        test_jac_against_rhs(test_netw_s(c!(0.5, 0.4)));
    }

    #[test] fn test_jac_against_rhs_yy() {
        configure_logging();
        test_jac_against_rhs(test_netw_yy(c!(0.658, 0.0)));
    }

    #[test] fn test_jac_against_rhs_yy_cplx() {
        configure_logging();
        test_jac_against_rhs(test_netw_yy(c!(0.658, 0.123)));
    }

    #[test] fn test_jac_against_rhs_ys() {
        configure_logging();
        test_jac_against_rhs(test_netw_ys(c!(0.658, 0.0), c!(0.23, 0.0)));
    }

    #[test] fn test_jac_against_rhs_ys_cplx() {
        configure_logging();
        test_jac_against_rhs(test_netw_ys(c!(0.658, 0.123), c!(0.23, 0.123)));
    }

    #[test] fn test_jac_against_rhs_tx() {
        configure_logging();
        test_jac_against_rhs(test_netw_tx());
    }

    #[test] fn test_jac_against_rhs_large_a() {
        configure_logging();
        test_jac_against_rhs(test_netw_large_a());
    }

    #[test] fn test_jac_against_rhs_large_b() {
        configure_logging();
        test_jac_against_rhs(test_netw_large_b());
    }
}

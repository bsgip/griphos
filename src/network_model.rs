//! NetworkModel: low level one node per bus node model of a network.
//!
//! [`NetworkModel`]s provide a lower level bridge to the [`Network`] that are useful for writing solvers.

use std::collections::{BTreeMap, BTreeSet, HashSet, HashMap};
use std::ops::{Add, MulAssign};
use std::vec::Vec;

use log::debug;
use petgraph::graph::UnGraph;
use petgraph::prelude::{NodeIndex};
use petgraph::algo::kosaraju_scc;
use petgraph::visit::EdgeRef;

use serde::Serialize;

use crate::foundation::*;
use crate::network::*;
use crate::graph::*;

/// A node is a single phase of a bus, to be used in a NetworkModel. It has a complex voltage.
#[derive(Clone, Debug, Serialize)]
pub struct NmNode {
    /// Nominal voltage
    pub v_nom: c64,

    /// Base voltage magnitude, from the (first) bus the node belongs to.
    pub v_base: f64,

    /// Is the node grounded?
    pub is_grounded: bool,

    /// There can be more than one NodeId due to the possibility of copperplating.
    pub node_ids: Vec<NodeId>,

    /// Voltage, in chosen units, if known.
    pub v: Option<c64>,
}

impl NmNode {
    /// Creates a new [`NmNode`].
    fn new(v_nom: c64, v_base: f64, is_grounded: bool) -> NmNode {
        NmNode {v_nom, v_base, is_grounded, node_ids: vec![], v: None}
    }

    /// Display name for the node.
    pub fn name(&self) -> String {
        self.node_ids.iter().map(|nd_id| nd_id.to_string()).collect::<Vec<_>>().join("|")
    }
}

impl_g_serialize!(NmNode);
impl_disp_from_fmt!(NmNode);

/// A branch is an ordered connection between two nodes. It has a current and a voltage.
#[derive(Clone, Debug, Serialize)]
pub struct NmBranch {
    /// NmNode 0 index
    pub nd_0_idx: usize,

    /// NmNode 1 index
    pub nd_1_idx: usize,

    /// Nominal voltage, based on the nodes.
    pub v_nom: c64,

    /// Voltage v_01 = v0 - v1
    pub v_01: Option<c64>,

    /// Current 0->1
    pub i_01: Option<c64>,
}

impl NmBranch {
    /// Creates a new [`NmBranch`].
    fn new(nd_0_idx: usize, nd_1_idx: usize, v_nom: c64) -> NmBranch {
        NmBranch { nd_0_idx, nd_1_idx, v_nom, v_01: None, i_01: None }
    }
}

impl_g_serialize!(NmBranch);
impl_disp_from_fmt!(NmBranch);

/// # [`NetworkModel`]s
///
/// A [`NetworkModel`] is a lower level representation of the network, which breaks apart the grouping into [`Bus`]es
/// with phases and [`Element`]s with branches, and instead works with [`NmNode`]s (each corresponding to a single phase
/// of a bus) and [`NmBranch`]es (each corresponding to a single connection between two nodes).
#[derive(Debug)]
pub struct NetworkModel {
    // Distinct nodes (wrt copperplating), keys are uid
    pub nm_nodes: Vec<NmNode>,

    // Branches, keys are uid
    pub nm_branches: Vec<NmBranch>,

    // NodeId to NmNode map
    pub nd_id_to_nd_idx: HashMap<NodeId, usize>,

    // ElemTerm to NmBranch map
    pub eb_to_br_idx: HashMap<BranchId, usize>,

    /// For each element with branches in this model: its uid, and for each of its branches, the corresponding branch
    /// index in this model, or `None` if the branch isn't in this model. Used by [`Self::update_values`].
    pub elem_br_idxs: Vec<(String, Vec<Option<usize>>)>,

    /// For each bus with nodes in this model: its uid, and for each such node, its phase and the corresponding node
    /// index in this model. Used by [`Self::propagate_to_network`].
    pub bus_nd_idxs: Vec<(String, Vec<(Phase, usize)>)>,

    // Structure graph: graph nodes are network nodes, graph edges are branches.
    // Labels are master node index, master branch index.
    pub structure_graph: UnGraph<(), ()>,

    pub y_const: CsMat<c64>, // Indices are branch indices (not UIDs) in this NetworkModel's branches
    pub i_const: CsVec<c64>, // Indices are branch indices (not UIDs) in this NetworkModel's branches
    pub s_const: CsVec<c64>, // Indices are branch indices (not UIDs) in this NetworkModel's branches
    pub vmag_const: CsVec<f64>, // Indices are branch indices (not UIDs) in this NetworkModel's branches
    pub vang_const: CsVec<f64>, // Indices are branch indices (not UIDs) in this NetworkModel's branches
}

impl Default for NetworkModel {
    fn default() -> Self {
        Self::new()
    }
}

impl NetworkModel {
    /// Creates an netw empty NetworkModel.
    pub fn new() -> NetworkModel {
        NetworkModel {
            nm_nodes: vec![],
            nm_branches: vec![],
            nd_id_to_nd_idx: HashMap::new(),
            eb_to_br_idx: HashMap::new(),
            elem_br_idxs: vec![],
            bus_nd_idxs: vec![],
            structure_graph: UnGraph::new_undirected(),
            y_const: CsMat::empty(sprs::CompressedStorage::CSC, 0),
            i_const: CsVec::empty(0),
            s_const: CsVec::empty(0),
            vmag_const: CsVec::empty(0),
            vang_const: CsVec::empty(0),
        }
    }

    /// Creates an netw master NetworkModel from a [`Network`].
    ///
    /// The master model contains all nodes and branches in the network, as distinct from island models, which split the
    /// network into electrically isolated islands.
    pub fn new_master(netw: &Network) -> Result<NetworkModel, String> {
        let mut nmod = NetworkModel::new();
        nmod.make_nodes(netw)?;
        nmod.make_branches(netw)?;
        nmod.elem_br_idxs = make_elem_br_idxs(&nmod.eb_to_br_idx);
        nmod.bus_nd_idxs = make_bus_nd_idxs(&nmod.nd_id_to_nd_idx);
        nmod.make_structure_graph()?;

        nmod.y_const = nmod.elem_sparse_mat(netw, |x| x.y_const())?;
        nmod.i_const = nmod.elem_sparse_vec(netw, |x| x.i_const())?;
        nmod.s_const = nmod.elem_sparse_vec(netw, |x| x.s_const())?;
        nmod.vmag_const = nmod.elem_sparse_vec(netw, |x| x.vmag_const())?;
        nmod.vang_const = nmod.elem_sparse_vec(netw, |x| x.vang_const())?;

        Ok(nmod)
    }

    /// Updates the values of `y_const`, `i_const`, `s_const`, `vmag_const` and `vang_const` in place from `netw`.
    ///
    /// `netw` must have the same structure (see [`Network::structure_hash`]) as the network this model was created
    /// from; only values may differ. Only this model's own elements are visited, so updating all the island models of
    /// a network costs about one pass over the network.
    ///
    /// # Panics
    ///
    /// Panics if the structure has changed, i.e. if an element of this model is missing from `netw`, or has a constant
    /// entry that isn't in this model.
    pub fn update_values(&mut self, netw: &Network) {
        fn structure_changed(uid: &str, what: &str) -> ! {
            panic!("network structure changed: element {uid}: {what}")
        }

        fn set_vec<T>(
            v: &mut CsVec<T>, entries: Vec<(usize, T)>, idx: impl Fn(usize) -> Option<usize>, uid: &str, name: &str
        ) {
            for (i, x) in entries {
                if let Some(m) = idx(i) {
                    *v.get_mut(m).unwrap_or_else(|| structure_changed(uid, &format!("new {name} entry"))) = x;
                }
            }
        }

        // y_const entries are summed when the model is built, so accumulate them here too.
        self.y_const.data_mut().fill(C_ZERO);

        for (uid, br_idxs) in self.elem_br_idxs.iter() {
            let elem = netw.element(uid).unwrap_or_else(|| structure_changed(uid, "missing from network"));
            let elem = elem.borrow();
            let idx = |i: usize| br_idxs.get(i).copied().flatten();

            for ((i, j), y) in elem.y_const() {
                if let (Some(m), Some(n)) = (idx(i), idx(j)) {
                    *self.y_const.get_mut(m, n).unwrap_or_else(|| structure_changed(uid, "new y_const entry")) += y;
                }
            }
            set_vec(&mut self.i_const, elem.i_const(), idx, uid, "i_const");
            set_vec(&mut self.s_const, elem.s_const(), idx, uid, "s_const");
            set_vec(&mut self.vmag_const, elem.vmag_const(), idx, uid, "vmag_const");
            set_vec(&mut self.vang_const, elem.vang_const(), idx, uid, "vang_const");
        }
    }

    /// Splits a master NetworkModel into islands.
    ///
    /// The islands are the connected components of the network, not counting connections through ground. Ground is a
    /// node with a fixed voltage, so if it's the only point at which two sub-networks touch, the currents in each are
    /// independent, and each can be solved separately. Each island therefore gets its own copy of the ground node, if
    /// any of its branches are connected to ground.
    ///
    /// Branches with both ends at ground aren't included in any island.
    pub fn islands(&self) -> Result<Vec<NetworkModel>, String> {
        // All grounded nodes have been merged into (at most) a single ground node.
        let ground = self.nm_nodes.iter().position(|nd| nd.is_grounded);
        let is_ground = |nd_idx: usize| Some(nd_idx) == ground;
        let non_ground_end = |br: &NmBranch| [br.nd_0_idx, br.nd_1_idx].into_iter().find(|&i| !is_ground(i));

        // The graph used to find the islands: all nodes, and all branches that aren't connected to ground.
        let mut island_graph: UnGraph<(), ()> = UnGraph::new_undirected();
        self.nm_nodes.iter().for_each(|_| {island_graph.add_node(());});
        for br in self.nm_branches.iter().filter(|br| !is_ground(br.nd_0_idx) && !is_ground(br.nd_1_idx)) {
            island_graph.add_edge(NodeIndex::new(br.nd_0_idx), NodeIndex::new(br.nd_1_idx), ());
        }

        // Ensure that magnetically coupled branches (e.g. transformer windings) are in the same island, by adding
        // phantom edges between them. These must join non-ground ends of the branches, since ground isn't in the
        // graph (e.g. all the secondary windings of a Dyn11 transformer end at the grounded neutral).
        for (_, (ibr, jbr)) in self.y_const.iter() {
            if ibr == jbr {
                continue;
            }
            if let (Some(nd_i), Some(nd_j)) =
                (non_ground_end(&self.nm_branches[ibr]), non_ground_end(&self.nm_branches[jbr]))
                && nd_i != nd_j
            {
                island_graph.add_edge(NodeIndex::new(nd_i), NodeIndex::new(nd_j), ());
            }
        }

        // The islands are the connected components, apart from ground on its own.
        let ccs: Vec<Vec<usize>> = kosaraju_scc(&island_graph).into_iter()
            .map(|cc| cc.into_iter().map(|nd| nd.index()).collect::<Vec<usize>>())
            .filter(|cc| !(cc.len() == 1 && is_ground(cc[0])))
            .collect();

        let mut nd_idx_to_island: HashMap<usize, usize> = HashMap::new();
        let mut nd_idxs_of_island: Vec<BTreeSet<usize>> = (0..ccs.len()).map(|_| BTreeSet::new()).collect();
        for (island_idx, cc) in ccs.iter().enumerate() {
            for &nd_idx in cc {
                nd_idx_to_island.insert(nd_idx, island_idx);
                nd_idxs_of_island[island_idx].insert(nd_idx);
            }
        }

        // Each branch belongs to the island of its non-ground end(s). If it's connected to ground, its island gets a
        // copy of the ground node.
        let mut nm_br_idxs_of_island: Vec<BTreeSet<usize>> = (0..ccs.len()).map(|_| BTreeSet::new()).collect();
        for (nm_br_idx, nm_br) in self.nm_branches.iter().enumerate() {
            let Some(nd_idx) = non_ground_end(nm_br) else {
                debug!("Branch {nm_br_idx} has both ends at ground, so isn't in any island.");
                continue;
            };
            let island_idx = nd_idx_to_island[&nd_idx];
            nm_br_idxs_of_island[island_idx].insert(nm_br_idx);
            if let Some(gnd) = ground && (is_ground(nm_br.nd_0_idx) || is_ground(nm_br.nd_1_idx)) {
                nd_idxs_of_island[island_idx].insert(gnd);
            }
        }

        let nd_idxs_of_island: Vec<Vec<usize>> = nd_idxs_of_island.into_iter()
            .map(|btreeset| btreeset.into_iter().collect()).collect();

        let nm_br_idxs_of_island: Vec<Vec<usize>> = nm_br_idxs_of_island.into_iter()
            .map(|btreeset| btreeset.into_iter().collect()).collect();

        let mut island_models: Vec<NetworkModel> = Vec::with_capacity(nd_idxs_of_island.len());

        for (island_nd_master_idxs, island_br_master_idxs) in nd_idxs_of_island.iter().zip(nm_br_idxs_of_island) {
            let n_branches = island_br_master_idxs.len();

            // Map master -> island indices for nodes and branches.
            let nm_nd_map: HashMap<usize, usize> = island_nd_master_idxs.iter().enumerate()
                .map(|(iisland, &imaster)| (imaster, iisland)).collect();
            let nm_br_map: HashMap<usize, usize> = island_br_master_idxs.iter().enumerate()
                .map(|(iisland, &imaster)| (imaster, iisland)).collect();

            let nd_id_to_nd_idx: HashMap<_, usize> = self.nd_id_to_nd_idx.iter()
                .filter_map(|(nd_id, nd_idx)| {
                    nm_nd_map.get(nd_idx).map(|&i| (nd_id.clone(), i))
                })
                .collect();

            let eb_to_br_idx: HashMap<_, usize> = self.eb_to_br_idx.iter()
                .filter_map(|(br_id, br_idx)| {
                    nm_br_map.get(br_idx).map(|&i| (br_id.clone(), i))
                })
                .collect();

            let island_nodes = island_nd_master_idxs.iter()
                .map(|&nd_idx_master| self.nm_nodes[nd_idx_master].clone())
                .collect::<Vec<NmNode>>();

            let island_branches = island_br_master_idxs.iter()
                .map(|&br_idx_master| {
                    let mut br = self.nm_branches[br_idx_master].clone();
                    br.nd_0_idx = nm_nd_map[&br.nd_0_idx];
                    br.nd_1_idx = nm_nd_map[&br.nd_1_idx];
                    br
                })
                .collect::<Vec<NmBranch>>();

            let mut island_structure_graph: UnGraph<(), ()> = UnGraph::new_undirected();

            island_nd_master_idxs.iter().for_each(|_| {island_structure_graph.add_node(());});

            for e in self.structure_graph.edge_references() {
                let nd_idx_master_src = e.source().index();
                let nd_idx_master_trg = e.target().index();
                if let Some(&nd_idx_island_src) = nm_nd_map.get(&nd_idx_master_src)
                && let Some(&nd_idx_island_trg) = nm_nd_map.get(&nd_idx_master_trg) {
                    island_structure_graph.add_edge(
                        NodeIndex::new(nd_idx_island_src), NodeIndex::new(nd_idx_island_trg), ()
                    );
                }
            }

            let y_const = map_spmat(&self.y_const, n_branches, &nm_br_map);
            let i_const = map_spvec(&self.i_const, n_branches, &nm_br_map);
            let s_const = map_spvec(&self.s_const, n_branches, &nm_br_map);
            let vmag_const = map_spvec(&self.vmag_const, n_branches, &nm_br_map);
            let vang_const = map_spvec(&self.vang_const, n_branches, &nm_br_map);
            let elem_br_idxs = make_elem_br_idxs(&eb_to_br_idx);
            let bus_nd_idxs = make_bus_nd_idxs(&nd_id_to_nd_idx);

            island_models.push(NetworkModel {
                nm_nodes: island_nodes,
                nm_branches: island_branches,
                nd_id_to_nd_idx,
                eb_to_br_idx,
                elem_br_idxs,
                bus_nd_idxs,
                y_const,
                i_const,
                s_const,
                vmag_const,
                vang_const,
                structure_graph: island_structure_graph,
            });
        }
        Ok(island_models)
    }

    #[allow(clippy::type_complexity)]
    fn make_nodes(&mut self, netw: &Network) -> Result<(), String> {
        // We want to coalesce any bus/phase pairs that are connected by copperplate connections
        // into a single node.

        // Create a graph of copper plate connected bus/phase pairs
        let mut copper = UnGraph::<NodeId, ()>::new_undirected();

        // Insert all bus/phase pairs as graph nodes while noting the mapping between bus/phase and
        // node index.
        let mut nd_id_to_gnode = HashMap::<NodeId, NodeIndex>::new();
        for bus in netw.buses() {
            let bus = bus.borrow();
            for nd in bus.nodes() {
                let nd_id = nd_id!(&bus.uid(), nd.phase());
                if !nd_id_to_gnode.contains_key(&nd_id) {
                    let idx = copper.add_node(nd_id.clone());
                    nd_id_to_gnode.insert(nd_id.clone(), idx);
                }
            }
        }

        // Insert copper plate connections as edges.
        for e in netw.elements() {
            let cps = e.borrow().copper_plate();
            for cp in cps {
                let gnodei = nd_id_to_gnode[&e.borrow().node_ids()[cp[0]]];
                for j in &cp[1..] {
                    let gnodej = nd_id_to_gnode[&e.borrow().node_ids()[*j]];
                    copper.update_edge(gnodei, gnodej, ());
                }
            }
        }

        // Copper plate connect all ground nodes to the first ground node. This will have the
        // effect that there is a single ground node.
        let mut first_ground: Option<NodeIndex> = None;
        for e in netw.elements() {
            let gnd = e.borrow().grounding();
            for i in gnd {
                let gnodei = nd_id_to_gnode[&e.borrow().node_ids()[i]];
                if let Some(g0) = first_ground {
                    copper.update_edge(gnodei, g0, ());
                } else {
                    first_ground = Some(gnodei);
                }
            }
        }

        // Find connected components.
        let ccs = kosaraju_scc(&copper);

        // For each connected component, make a single node and use it for all bus/phase pairs in
        // the component.
        let mut nm_nodes: Vec<(usize, NmNode)> = Vec::with_capacity(ccs.len());

        {
            let mut nd_id_to_nd_idx: HashMap<NodeId, usize> = HashMap::new();
            for cc in ccs.iter() {
                // Get v_base by looking at the first bus that has this node.
                let nd_id_0 = copper.node_weight(cc[0]).unwrap();
                let v_base = netw.bus(&nd_id_0.b).unwrap().borrow().v_base();
                let v_nom = v_base * nd_id_0.p.v_nom_pu();

                // Create a shared node for this set of copperplated nodes.
                nm_nodes.push((nm_nodes.len(), NmNode::new(v_nom, v_base, false)));
                let (nd_idx, nm_node) = &mut nm_nodes.last_mut().unwrap();

                for &cc_i in cc.iter() {
                    // TODO: Think about what happens if two nodes with different v_base are copperplated.
                    let nd_id = copper.node_weight(cc_i).unwrap();
                    assert!(
                        nd_id.p == nd_id_0.p,
                        "Can't copperplate two bus/phase pairs with different phases: {nd_id_0} {nd_id}"
                    );
                    nm_node.node_ids.push(nd_id.clone());
                    nd_id_to_nd_idx.insert(nd_id.clone(), *nd_idx);
                }
                nm_node.node_ids.sort();
            }

            // Set grounding flag
            for e in netw.elements() {
                for i in e.borrow().grounding() {
                    let nm_nd = &mut nm_nodes[nd_id_to_nd_idx[&e.borrow().node_ids()[i]]];
                    nm_nd.1.is_grounded = true;
                    nm_nd.1.v = Some(c!(0.0, 0.0));
                }
            }

            // Run through bus/phases in order and set node indices.
            let mut seen = HashSet::<usize>::new();
            let mut i = 0usize;
            for b in netw.buses() {
                for nd in b.borrow().nodes() {
                    let nd_id = nd_id!(b.borrow().uid(), nd.phase());
                    let (nd_idx, _) = &mut nm_nodes[nd_id_to_nd_idx[&nd_id]];
                    if seen.insert(*nd_idx) {
                        *nd_idx = i;
                        i += 1;
                    }
                }
            }

            nm_nodes.sort_by_key(|(i, _)| *i);
        }

        self.nm_nodes = nm_nodes.into_iter().map(|(_, nd)| nd).collect();

        for (nd_idx, nd) in self.nm_nodes.iter().enumerate() {
            for nd_id in nd.node_ids.iter() {
                self.nd_id_to_nd_idx.insert(nd_id.clone(), nd_idx);
            }
        }

        Ok(())
    }

    fn make_branches(
        &mut self,
        netw: &Network,
    ) -> Result<(), String> {
        for elem in netw.elements() {
            let elem = elem.borrow();
            for (ibr, (i, j)) in elem.branch_wiring().iter().enumerate() {
                let indi = self.nd_id_to_nd_idx[&elem.node_ids()[*i]];
                let indj = self.nd_id_to_nd_idx[&elem.node_ids()[*j]];
                let v_nom = self.nm_nodes[indi].v_nom - self.nm_nodes[indj].v_nom;
                self.eb_to_br_idx.insert(br_id!(elem.uid(), ibr), self.nm_branches.len());
                self.nm_branches.push(NmBranch::new(indi, indj, v_nom));
            }
        }
        Ok(())
    }

    fn make_structure_graph(&mut self) -> Result<(), String> {
        for _ in self.nm_nodes.iter() {
            self.structure_graph.add_node(());
        }

        for b in self.nm_branches.iter() {
            let idx_0 = NodeIndex::new(b.nd_0_idx);
            let idx_1 = NodeIndex::new(b.nd_1_idx);
            self.structure_graph.add_edge(idx_0, idx_1, ());
        }

        Ok(())
    }

    fn elem_sparse_vec<F, T>(&self, netw: &Network, f: F) -> Result<CsVec<T>, String>
    where
        F: Fn(&ElementBorrowed) -> Vec<(usize, T)>,
        T: Clone + Add<Output = T> + MulAssign<f64>
    {
        let n_branches = self.nm_branches.len();
        let mut entries: Vec<(usize, T)> = Vec::with_capacity(n_branches);
        for elem in netw.elements() {
            let elem = elem.borrow();
            for (i, x) in f(&elem) {
                let br_id = br_id!(&elem.uid(), i);
                let idx_br = self.eb_to_br_idx[&br_id];
                entries.push((idx_br, x));
            }
        };
        entries.sort_by_key(|(idx, _)| *idx);
        let (indices, data): (Vec<_>, Vec<_>) = entries.into_iter().unzip();
        let vec: CsVec<T> = CsVec::new(n_branches, indices, data);
        Ok(vec)
    }

    fn elem_sparse_mat<F, T>(&self, netw: &Network, f: F) -> Result<CsMat<T>, String>
    where
        F: Fn(&ElementBorrowed) -> CooMat<T>,
        T: Clone + Add<Output = T>
    {
        let n_branches = self.nm_branches.len();
        let mut tri = TriMat::<T>::new((n_branches, n_branches));
        for elem in netw.elements() {
            let elem = elem.borrow();
            for ((i, j), x) in f(&elem) {
                let eb_i = br_id!(&elem.uid(), i);
                let eb_j = br_id!(&elem.uid(), j);
                let idx_br_i = self.eb_to_br_idx[&eb_i];
                let idx_br_j = self.eb_to_br_idx[&eb_j];
                tri.add_triplet(idx_br_i, idx_br_j, x);
            }
        };
        Ok(tri.to_csc())
    }

    /// Sets the node voltages based on branch voltages.
    pub fn propagate_branch_voltages_to_nodes(&mut self) {
        // TODO: for now we're only using ground to propagate the voltages.
        let mut somes: Vec<usize> = self.nm_nodes.iter().enumerate()
            .filter(|(_, nd)| nd.v.is_some()).map(|(i, _)| i).collect();

        if somes.is_empty() {
            return;
        }

        somes.sort_by(
            |i, j| self.nm_nodes[*i].v.unwrap().norm_sqr().partial_cmp(&self.nm_nodes[*j].v.unwrap().norm_sqr())
                .unwrap_or(std::cmp::Ordering::Equal)
        );

        let mut n_none = self.nm_nodes.len() - somes.len();

        while n_none > 0 {
            let idx_start = &somes[0];
            let idx_start = NodeIndex::new(*idx_start);

            dfs(&self.structure_graph, idx_start, |cur_node_idx, maybe_incoming| -> bool {
                if let Some((prev_node_idx, edge_idx)) = maybe_incoming {
                    // Only update if we're coming from a previous node.
                    let cur_node_v = &self.nm_nodes[cur_node_idx.index()].v;
                    if cur_node_v.is_none() {
                        let prev_node = &self.nm_nodes[prev_node_idx.index()];
                        let branch = &self.nm_branches[edge_idx.index()];
                        let prev_node_v = prev_node.v.unwrap(); // Will never be None
                        if let Some(v_01) = branch.v_01 {
                            let v_cur_prev = {
                                if cur_node_idx.index() == branch.nd_1_idx {-v_01}
                                else {v_01}
                            };
                            self.nm_nodes[cur_node_idx.index()].v = Some(prev_node_v + v_cur_prev);
                            n_none -= 1;
                            true
                        } else {
                            false
                        }
                    } else {
                        true
                    }
                } else {
                    true
                }
            });
        }
    }

    /// Sets the bus voltages based on nodes, and the element voltages and currents based on branches.
    pub fn propagate_to_network(&self, netw: &mut Network) {
        // Each bus and element is looked up and borrowed once.
        for (uid, nd_idxs) in self.bus_nd_idxs.iter() {
            let bus = netw.bus(uid).unwrap();
            let mut bus = bus.borrow_mut();
            for &(p, nd_idx) in nd_idxs {
                if let Some(nd_v) = self.nm_nodes[nd_idx].v {
                    bus.node_mut(p).unwrap().set_v(nd_v);
                }
            }
        }

        for (uid, br_idxs) in self.elem_br_idxs.iter() {
            let elem = netw.element(uid).unwrap();
            let mut elem = elem.borrow_mut();
            for (mut elem_br, br_idx) in elem.branches_mut().zip(br_idxs) {
                let Some(br_idx) = br_idx else { continue };
                let br = &self.nm_branches[*br_idx];
                if let Some(v) = br.v_01 {
                    elem_br.set_v(v);
                }
                if let Some(i) = br.i_01 {
                    elem_br.set_i(i);
                }
            }
        }
    }
}

/// Groups a node id to model node map by bus, giving the [`NetworkModel::bus_nd_idxs`] form.
fn make_bus_nd_idxs(nd_id_to_nd_idx: &HashMap<NodeId, usize>) -> Vec<(String, Vec<(Phase, usize)>)> {
    let mut by_bus: BTreeMap<&str, Vec<(Phase, usize)>> = BTreeMap::new();
    for (NodeId {b, p}, &nd_idx) in nd_id_to_nd_idx {
        by_bus.entry(b).or_default().push((*p, nd_idx));
    }
    by_bus.into_iter().map(|(b, nd_idxs)| (b.to_string(), nd_idxs)).collect()
}

/// Groups an element branch to model branch map by element, giving the [`NetworkModel::elem_br_idxs`] form.
fn make_elem_br_idxs(eb_to_br_idx: &HashMap<BranchId, usize>) -> Vec<(String, Vec<Option<usize>>)> {
    let mut by_elem: BTreeMap<&str, Vec<Option<usize>>> = BTreeMap::new();
    for (BranchId {e, b}, &br_idx) in eb_to_br_idx {
        let br_idxs = by_elem.entry(e).or_default();
        if br_idxs.len() <= *b {
            br_idxs.resize(b + 1, None);
        }
        br_idxs[*b] = Some(br_idx);
    }
    by_elem.into_iter().map(|(e, br_idxs)| (e.to_string(), br_idxs)).collect()
}

/// Convenience struct to store master and island [`NetworkModel`]s.
#[derive(Debug)]
pub struct NetworkModels {
    pub master: NetworkModel,
    pub islands: Vec<NetworkModel>,
}

impl NetworkModels {
    /// Creates a new [`NetworkModels`].
    pub fn new(netw: &Network) -> NetworkModels {
        let master = NetworkModel::new_master(netw).unwrap();
        let islands = master.islands().unwrap();
        NetworkModels {master, islands}
    }
}

#[cfg(test)]
mod tests {
    use crate::e_json::*;
    use crate::generic_element::GenericElement;
    use super::*;

    /// Make a network with optional ground for the first bus and specified phases for the rest.
    fn make_network(add_ground: bool, bus_n_phases: &[usize]) -> Network {
        let mut netw = Network::new();
        if add_ground {
            netw.add_bus(Bus::new("bus_g", vec![Phase::A], 1.0)).unwrap();
        }
        for (i, n_phs) in bus_n_phases.iter().enumerate() {
            let uid = format!("bus_{i}");
            let phs = match n_phs {
                0 => todo!(),
                1 => vec![Phase::A],
                2 => vec![Phase::A, Phase::B],
                3 => vec![Phase::A, Phase::B, Phase::C],
                4.. => todo!(),
            };
            netw.add_bus(Bus::new(&uid, phs, 1.0)).unwrap();
        }

        netw
    }

    #[test]
    fn test_coalesce_nodes() {
        let mut netw = make_network(false, &[1, 1, 1]); // 3 single phase buses.

        let y_const = vec![((0, 0), c!(1.0, 0.0))]; // A single branch constant Y
        let copper_plate = vec![vec![0, 1]]; // Copper plate two nodes together

        netw.add_element(
            GenericElement::new(2, vec![(0, 1)]).with_live_y_const(y_const)
                .into_element("y01", vec![nd_id!("bus_0", Phase::A), nd_id!("bus_1", Phase::A)])).unwrap();

        netw.add_element(
            GenericElement::new(2, vec![]).with_live_copper_plate(copper_plate)
                .into_element("cp12", vec![nd_id!("bus_1", Phase::A), nd_id!("bus_2", Phase::A)])).unwrap();

        let mods = NetworkModels::new(&netw);
        assert!(mods.master.nm_nodes.len() == 2);
        assert!(netw.bus("bus_0").unwrap().borrow().nodes().count() == 1);
        assert!(netw.bus("bus_1").unwrap().borrow().nodes().count() == 1);
        assert!(netw.bus("bus_2").unwrap().borrow().nodes().count() == 1);
    }

    // TODO: May have taken the teeth out of some of these tests, review.
    #[test]
    fn test_coalesce_ground() {
        // Four single phase buses, no ground.
        let mut netw = make_network(false, &[1, 1, 1, 1]);

        // Function to connect two buses with a constant y connection
        let y_const = vec![((0, 0), c!(1.0, 0.0))];

        fn nd_ids(i: usize, j: usize) -> Vec<NodeId> {
            vec![
                nd_id!(&format!("bus_{i}"), Phase::A),
                nd_id!(&format!("bus_{j}"), Phase::A),
            ]
        }

        // b0-b1g-b2g-b3
        // We expect buses 2 and 3 to get aggregated into a single ground node, thus the indexing
        // should be 0, 1, 1, 2
        netw.add_element(
            GenericElement::new(2, vec![(0, 1)]).with_live_y_const(y_const.clone())
                .into_element("y01", nd_ids(0, 1))).unwrap();
        netw.add_element(
            GenericElement::new(2, vec![(0, 1)]).with_live_y_const(y_const.clone())
                .into_element("y12", nd_ids(1, 2))).unwrap();
        netw.add_element(
            GenericElement::new(2, vec![]).with_live_grounding(vec![0, 1])
            .into_element("g12", nd_ids(1, 2))).unwrap();
        netw.add_element(
            GenericElement::new(2, vec![(0, 1)]).with_live_y_const(y_const)
            .into_element("y23", nd_ids(2, 3))).unwrap();
        let mods = NetworkModels::new(&netw);
        assert!(mods.master.nm_nodes.len() == 3);
    }

    #[test]
    fn test_cycles_and_islands_a() {
        let netw = parse_ejson_file("test_data/netw-i1l1s1.json").expect("Failed to parse e-JSON");
        let mods = NetworkModels::new(&netw);

        println!("Network:\n{}", netw);

        println!("{:?}", mods.master.y_const.to_dense());
        println!("{}", graph_dot(&mods.master.structure_graph));
        assert!(mods.islands.len() == 1);
    }

    #[test]
    fn test_cycles_and_islands_b() {
        let netw = parse_ejson_file("test_data/netw-i2l2s2.json")
            .expect("Failed to parse e-JSON");

        println!("Network:\n{}", Wrap(&netw));

        let mods = NetworkModels::new(&netw);
        println!("{:?}", mods.master.y_const.to_dense());
        println!("{}", graph_dot(&mods.master.structure_graph));
        assert!(mods.islands.len() == 1);
    }

    #[test]
    fn test_cycles_and_islands_c() {
        let netw = parse_ejson_file("test_data/netw-dup-i1l1s1.json").expect("Failed to parse e-JSON");
        println!("Network:\n{}", Wrap(&netw));

        let mods = NetworkModels::new(&netw);
        println!("{:?}", mods.master.y_const.to_dense());
        println!("{}", graph_dot(&mods.master.structure_graph));
        // Two copies of the same network, which only touch at ground, so they're separate islands.
        assert!(mods.islands.len() == 2);
    }
}

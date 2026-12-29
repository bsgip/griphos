//! Connector elements.

use indexmap::IndexSet;
use serde::Serialize;

use crate::network::*;

/// A simple connector element joining multiple bus nodes.
///
/// Acts as a single node (copper plate) across all of its terminals when
/// its switch is closed, and splits them apart when open.
#[derive(Debug, Serialize)]
pub struct Connector {
    n_terms: usize,
    copper_plate: Vec<Vec<usize>>,
    switch_state: SwitchState,
    /// Updated (see [`new_structure_version`]) when the structure changes.
    #[serde(skip)]
    structure_version: u64,
}

crate::impl_type_str_of!(Connector);

impl Connector {
    /// Creates a `Connector` with the given terminal count and switch state.
    pub fn new(n_terms: usize, switch_state: SwitchState) -> Connector {
        Connector {n_terms, copper_plate: vec![], switch_state, structure_version: 0}
    }

    /// Wraps this connector as an [`Element`], bound to the given bus node IDs.
    ///
    /// `node_ids` must have length [`ElementSpec::n_terms`].
    ///
    /// # Examples
    ///
    /// ```
    /// # use griphos::{nd_id, NodeId, Connector, Phase, SwitchState};
    /// let connector = Connector::new(2, SwitchState::Closed);
    /// let element = connector.into_element("c1", vec![nd_id!("bus_1", Phase::A), nd_id!("bus_2", Phase::A)]);
    /// ```
    pub fn into_element(mut self, uid: &str, node_ids: Vec<NodeId>) -> Element<Self> {
        assert!(
            node_ids.len() == self.n_terms,
            "connector {} expects {} bus nodes, input is {:?}", uid, self.n_terms, node_ids
        );
        let phs = node_ids.iter().map(|nd_id| nd_id.p).collect::<IndexSet<_>>();
        self.copper_plate = phs
            .into_iter()
            .map(
                |p|
                node_ids.iter().enumerate().filter(move |(_, nd_id)| nd_id.p == p).map(|(i, _)| i).collect::<Vec<_>>()
            )
            .collect::<Vec<_>>();
        Element::<Self>::new(uid.to_string(), node_ids, self)
    }

    /// Returns the switch state.
    pub fn switch_state(&self) -> SwitchState {
        self.switch_state
    }

    /// Sets the switch state.
    pub fn set_switch_state(&mut self, switch_state: SwitchState) {
        if (switch_state == SwitchState::Open) != (self.switch_state == SwitchState::Open) {
            self.structure_version = new_structure_version();
        }
        self.switch_state = switch_state;
    }
}

impl ElementSpec for Connector {
    fn structure_version(&self) -> u64 {
        self.structure_version
    }

    fn n_terms(&self) -> usize {
        self.n_terms
    }

    fn live_n_branches(&self) -> usize {
        0
    }

    fn live_branch_wiring(&self) -> Vec<(usize, usize)> {
        vec![]
    }

    /// Returns `true` unless the switch is open.
    fn is_live(&self) -> bool {
        self.switch_state != SwitchState::Open
    }

    /// All terminals are shorted together when the switch is closed.
    fn live_copper_plate(&self) -> Vec<Vec<usize>> {
        self.copper_plate.clone()
    }
}

impl_g_serialize!(Connector);

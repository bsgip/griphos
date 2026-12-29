//! Load elements.

use crate::foundation::{CooMat, CooVec, dense_to_coo_vec, dense_diag_to_coo_mat, c64};
use crate::network::{NodeId, Element, ElementSpec, new_structure_version};

/// A load element, using a ZIP load model.
#[derive(Debug)]
pub struct Load {
    /// The number of terminals.
    n_terms: usize,
    /// The branch wiring entries, each item in the form (term_0_idx, term_1_idx)
    branch_wiring: Vec<(usize, usize)>,
    /// constant Y component of ZIP model, equivalent to Z in ZIP.
    ld_y_const: Option<Vec<c64>>,
    /// constant I component of ZIP model, equivalent to I in ZIP.
    ld_i_const: Option<Vec<c64>>,
    /// constant S component of ZIP model, equivalent to P in ZIP.
    ld_s_const: Option<Vec<c64>>,
    /// Index of any grounded terminal(s), normally the neutral terminal of the load if there is one.
    ld_grounding: Vec<usize>,
    /// Updated (see [`new_structure_version`]) when the structure changes.
    structure_version: u64,
}

crate::impl_type_str_of!(Load);

impl Load {
    /// Creates a new load.
    pub fn new(
        n_terms: usize,
        branch_wiring: Vec<(usize, usize)>,
        ld_y_const: Option<Vec<c64>>,
        ld_i_const: Option<Vec<c64>>,
        ld_s_const: Option<Vec<c64>>,
        ld_grounding: Option<Vec<usize>>,
    ) -> Load {
        let ld_grounding = ld_grounding.unwrap_or_default();
        Load {n_terms, branch_wiring, ld_y_const, ld_i_const, ld_s_const, ld_grounding, structure_version: 0 }
    }

    /// Creates a new wye connected load.
    pub fn new_wye(
        n_phases: usize, ld_y_const: Option<Vec<c64>>, ld_i_const: Option<Vec<c64>>, ld_s_const: Option<Vec<c64>>,
        is_grounded: bool
    ) -> Load {
        let n_terms = n_phases + 1;
        let branch_wiring = (0..n_phases).map(|i| (i, n_phases)).collect();
        let ld_grounding = if is_grounded {vec![n_phases]} else {vec![]};
        Load { n_terms, branch_wiring, ld_y_const, ld_i_const, ld_s_const, ld_grounding, structure_version: 0 }
    }

    /// Creates a new delta connected load.
    pub fn new_delta(
        n_phases: usize, ld_y_const: Option<Vec<c64>>, ld_i_const: Option<Vec<c64>>, ld_s_const: Option<Vec<c64>>
    ) -> Load {
        let branch_wiring: Vec<(usize, usize)> = (0..n_phases).map(|i| (i, (i+1) % n_phases)).collect();
        let (n_terms, ld_grounding) = (n_phases, vec![]);
        Load { n_terms, branch_wiring, ld_y_const, ld_i_const, ld_s_const, ld_grounding, structure_version: 0 }
    }

    /// Wraps a [`Load`] in a new [`Element`], with the given terminal mapping.
    pub fn into_element(self, uid: &str, node_ids: Vec<NodeId>) -> Element<Self> {
        Element::<Self>::new(uid.to_string(), node_ids, self)
    }
}

impl Load {
    pub fn ld_y_const(&self) -> Option<&[c64]> {
        self.ld_y_const.as_deref()
    }

    pub fn ld_y_const_mut(&mut self) -> Option<&mut [c64]> {
        self.ld_y_const.as_deref_mut()
    }

    pub fn ld_i_const(&self) -> Option<&[c64]> {
        self.ld_i_const.as_deref()
    }

    pub fn ld_i_const_mut(&mut self) -> Option<&mut [c64]> {
        self.ld_i_const.as_deref_mut()
    }

    pub fn ld_s_const(&self) -> Option<&[c64]> {
        self.ld_s_const.as_deref()
    }

    pub fn ld_s_const_mut(&mut self) -> Option<&mut [c64]> {
        self.ld_s_const.as_deref_mut()
    }

    pub fn ld_grounding(&self) -> &[usize] {
        &self.ld_grounding
    }

    /// Sets whether a terminal is grounded, when the load is live.
    ///
    /// Returns an error, leaving the grounding unchanged, if the terminal doesn't exist.
    pub fn set_terminal_grounded(&mut self, terminal: usize, grounded: bool) -> Result<(), String> {
        if terminal >= self.n_terms {
            return Err(format!("terminal {terminal} is out of range: the load has {} terminals", self.n_terms));
        }
        if self.ld_grounding.contains(&terminal) != grounded {
            if grounded {
                self.ld_grounding.push(terminal);
                self.ld_grounding.sort();
            } else {
                self.ld_grounding.retain(|&t| t != terminal);
            }
            self.structure_version = new_structure_version();
        }
        Ok(())
    }
}

impl ElementSpec for Load {
    fn structure_version(&self) -> u64 {
        self.structure_version
    }

    fn n_terms(&self) -> usize {
        self.n_terms
    }

    fn live_n_branches(&self) -> usize {
        self.branch_wiring.len()
    }

    fn live_branch_wiring(&self) -> Vec<(usize, usize)> {
        self.branch_wiring.clone()
    }

    fn live_y_const(&self) -> CooMat<c64> {
        self.ld_y_const.as_deref().map_or_else(CooMat::default, dense_diag_to_coo_mat)
    }

    fn live_i_const(&self) -> CooVec<c64> {
        self.ld_i_const.as_deref().map_or_else(CooVec::default, dense_to_coo_vec)
    }

    fn live_s_const(&self) -> CooVec<c64> {
        self.ld_s_const.as_deref().map_or_else(CooVec::default, dense_to_coo_vec)
    }

    fn live_grounding(&self) -> Vec<usize> {
        self.ld_grounding.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_terminal_grounded() {
        let mut ld = Load::new_wye(3, None, None, Some(vec![c64::new(1.0, 0.0); 3]), true);
        assert_eq!(ld.ld_grounding(), [3]);
        ld.set_terminal_grounded(3, false).unwrap();
        assert!(ld.ld_grounding().is_empty());
        ld.set_terminal_grounded(3, true).unwrap();
        ld.set_terminal_grounded(3, true).unwrap();
        assert_eq!(ld.ld_grounding(), [3]);
        // A terminal that doesn't exist is rejected, leaving the grounding unchanged.
        assert!(ld.set_terminal_grounded(4, true).is_err());
        assert_eq!(ld.ld_grounding(), [3]);
    }
}

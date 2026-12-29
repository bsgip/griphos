//! A generic element that can have various functions.

use crate::foundation::{CooMat, c64};
use crate::network::{NodeId, Element, ElementSpec, new_structure_version};

/// A generic, non-specialized element.
///
/// Can be used to directly specify any combination of `y_const`, `i_const`, `s_const`, ...
#[derive(Debug, Default)]
pub struct GenericElement {
    /// Number of terminals.
    n_terms: usize,
    /// Branch wiring, as a vector of `(term_0, term_1)` tuples.
    branch_wiring: Vec<(usize, usize)>,
    /// Constant admittance component, as branch admittance matrix elements.
    ///
    /// Mostly, the admittance matrix will be diagonal, with indices indicating which branch has the given admittance.
    /// However, we can also have off-diagonal terms `(i, j)` (e.g. for transformers), where the current in branch `i`
    /// depends on the voltage across branch `j`.
    y_const: CooMat<c64>,
    /// Constant current component per branch.
    i_const: Vec<(usize, c64)>,
    /// Constant complex power component per branch.
    s_const: Vec<(usize, c64)>,
    /// Constant voltage magnitude per branch.
    vmag_const: Vec<(usize, f64)>,
    /// Constant voltage angle per branch.
    vang_const: Vec<(usize, f64)>,
    /// Copper-plated (shorted) branches
    copper_plate: Vec<Vec<usize>>,
    /// Grounded bus nodes.
    grounding: Vec<usize>,
    /// Updated (see [`new_structure_version`]) when the structure changes.
    structure_version: u64,
}

crate::impl_type_str_of!(GenericElement);

impl GenericElement {
    /// Creates a new GenericElement with the given number of terminals and branch wiring, and no other components.
    ///
    /// Add components with the `with_live_*` methods, e.g.:
    /// ```
    /// # use griphos::{c64, ElementSpec, GenericElement};
    /// let ge = GenericElement::new(2, vec![(0, 1)])
    ///     .with_live_y_const(vec![((0, 0), c64::new(1.0, 0.0))])
    ///     .with_live_grounding(vec![1]);
    /// assert!(ge.validate().is_ok());
    /// ```
    ///
    /// The `with_live_*` methods don't check their values; [`validate`](ElementSpec::validate) does. To change values
    /// later, use the `set_live_*` methods, which do check them.
    pub fn new(n_terms: usize, branch_wiring: Vec<(usize, usize)>) -> GenericElement {
        GenericElement { n_terms, branch_wiring, ..Default::default() }
    }

    /// Returns the element with its constant admittance component (branch admittance matrix elements) set to the given
    /// values, which apply when it is live.
    pub fn with_live_y_const(mut self, y_const: CooMat<c64>) -> Self {
        self.y_const = y_const;
        self
    }

    /// Returns the element with its constant current component (`(branch, value)` pairs) set to the given values, which
    /// apply when it is live.
    pub fn with_live_i_const(mut self, i_const: Vec<(usize, c64)>) -> Self {
        self.i_const = i_const;
        self
    }

    /// Returns the element with its constant complex power component (`(branch, value)` pairs) set to the given values,
    /// which apply when it is live.
    pub fn with_live_s_const(mut self, s_const: Vec<(usize, c64)>) -> Self {
        self.s_const = s_const;
        self
    }

    /// Returns the element with its controlled voltage magnitudes (`(branch, value)` pairs) set to the given values,
    /// which apply when it is live.
    pub fn with_live_vmag_const(mut self, vmag_const: Vec<(usize, f64)>) -> Self {
        self.vmag_const = vmag_const;
        self
    }

    /// Returns the element with its controlled voltage angles (`(branch, value)` pairs) set to the given values, which
    /// apply when it is live.
    pub fn with_live_vang_const(mut self, vang_const: Vec<(usize, f64)>) -> Self {
        self.vang_const = vang_const;
        self
    }

    /// Returns the element with its copper-plated (shorted) terminal groups set to the given values, which apply when
    /// it is live.
    pub fn with_live_copper_plate(mut self, copper_plate: Vec<Vec<usize>>) -> Self {
        self.copper_plate = copper_plate;
        self
    }

    /// Returns the element with its grounded terminals set to the given values, which apply when it is live.
    pub fn with_live_grounding(mut self, grounding: Vec<usize>) -> Self {
        self.grounding = grounding;
        self
    }

    /// Wraps a GenericElement in an Element, with given bus nodes connections.
    pub fn into_element(self, uid: &str, node_ids: Vec<NodeId>) -> Element<Self> {
        Element::<GenericElement>::new(uid.to_string(), node_ids, self)
    }
}

impl GenericElement {
    // Sets a field, restoring its old value and returning an error if the element is then invalid (e.g. a branch index
    // is out of range).
    fn set_checked<K: PartialEq, V>(
        &mut self, field: fn(&mut Self) -> &mut Vec<(K, V)>, value: Vec<(K, V)>
    ) -> Result<(), String> {
        let old = std::mem::replace(field(self), value);
        if let Err(msg) = self.validate() {
            *field(self) = old;
            return Err(msg);
        }
        if !old.iter().map(|x| &x.0).eq(field(self).iter().map(|x| &x.0)) {
            self.structure_version = new_structure_version();
        }
        Ok(())
    }

    /// Sets the constant admittance component, as branch admittance matrix elements, that applies when the element is
    /// live.
    ///
    /// Returns an error, leaving the value unchanged, if it refers to a branch that doesn't exist.
    pub fn set_live_y_const(&mut self, y_const: CooMat<c64>) -> Result<(), String> {
        self.set_checked(|ge| &mut ge.y_const, y_const)
    }

    /// Sets the constant current component, as `(branch, value)` pairs, that applies when the element is live.
    ///
    /// Returns an error, leaving the value unchanged, if it refers to a branch that doesn't exist.
    pub fn set_live_i_const(&mut self, i_const: Vec<(usize, c64)>) -> Result<(), String> {
        self.set_checked(|ge| &mut ge.i_const, i_const)
    }

    /// Sets the constant complex power component, as `(branch, value)` pairs, that applies when the element is live.
    ///
    /// Returns an error, leaving the value unchanged, if it refers to a branch that doesn't exist.
    pub fn set_live_s_const(&mut self, s_const: Vec<(usize, c64)>) -> Result<(), String> {
        self.set_checked(|ge| &mut ge.s_const, s_const)
    }

    /// Sets the controlled voltage magnitudes, as `(branch, value)` pairs, that applies when the element is live.
    ///
    /// Returns an error, leaving the value unchanged, if it refers to a branch that doesn't exist.
    pub fn set_live_vmag_const(&mut self, vmag_const: Vec<(usize, f64)>) -> Result<(), String> {
        self.set_checked(|ge| &mut ge.vmag_const, vmag_const)
    }

    /// Sets the controlled voltage angles, as `(branch, value)` pairs, that applies when the element is live.
    ///
    /// Returns an error, leaving the value unchanged, if it refers to a branch that doesn't exist.
    pub fn set_live_vang_const(&mut self, vang_const: Vec<(usize, f64)>) -> Result<(), String> {
        self.set_checked(|ge| &mut ge.vang_const, vang_const)
    }
}

impl ElementSpec for GenericElement {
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
        self.y_const.clone()
    }

    fn live_i_const(&self) -> Vec<(usize, c64)> {
        self.i_const.clone()
    }

    fn live_s_const(&self) -> Vec<(usize, c64)> {
        self.s_const.clone()
    }

    fn live_vmag_const(&self) -> Vec<(usize, f64)> {
        self.vmag_const.clone()
    }

    fn live_vang_const(&self) -> Vec<(usize, f64)> {
        self.vang_const.clone()
    }

    fn live_copper_plate(&self) -> Vec<Vec<usize>> {
        self.copper_plate.clone()
    }

    fn live_grounding(&self) -> Vec<usize> {
        self.grounding.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_live_values() {
        let mut ge = GenericElement::new(2, vec![(0, 1)]).with_live_s_const(vec![(0, c64::new(1.0, 0.0))]);
        ge.set_live_s_const(vec![(0, c64::new(2.0, 0.0))]).unwrap();
        assert_eq!(ge.live_s_const(), vec![(0, c64::new(2.0, 0.0))]);

        // Out of range branch indices are rejected, leaving the old value.
        assert!(ge.set_live_s_const(vec![(1, c64::new(3.0, 0.0))]).is_err());
        assert!(ge.set_live_y_const(vec![((0, 1), c64::new(1.0, 0.0))]).is_err());
        assert_eq!(ge.live_s_const(), vec![(0, c64::new(2.0, 0.0))]);
        assert!(ge.live_y_const().is_empty());

        // With no branches, any entries are rejected, rather than panicking when making the error message.
        let mut ge = GenericElement::new(1, vec![]);
        assert!(ge.set_live_y_const(vec![((0, 0), c64::new(1.0, 0.0))]).is_err());
    }
}

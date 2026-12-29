//! Line elements.

use serde::Serialize;

use crate::foundation::*;
use crate::network::*;

/// A line element, with given branch admittance matrix, optionally including shunt branches (pi model).
///
/// A line with a shunt has an extra ground terminal, shared by both ends.
#[derive(Debug, Serialize)]
pub struct Line {
    /// The number of phases (wires).
    n_phases: usize,
    /// Whether the line has shunt branches, and hence a ground terminal.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    has_shunt: bool,
    /// The branch admittance matrix, specified as ((branch_0, branch_1), y) triples.
    y_const: CooMat<c64>,
    /// Updated (see [`new_structure_version`]) when the structure changes.
    #[serde(skip)]
    structure_version: u64,
}

crate::impl_type_str_of!(Line);

impl Line {
    /// Creates a new line, with the given number of phases, whether it has shunt branches, and branch admittance
    /// matrix (see [`live_branch_wiring`](ElementSpec::live_branch_wiring) for the branches).
    ///
    /// A line with a shunt has an extra ground terminal, so must be wrapped using
    /// [`into_element_with_ground`](Line::into_element_with_ground). [`y_branch_with_shunt`] gives the branch
    /// admittance matrix for series and shunt phase admittance matrices.
    ///
    /// # Examples
    ///
    /// ```
    /// # use griphos::{c, c64, Line, y_branch_from_sym_seq};
    /// let line = Line::new(3, false, y_branch_from_sym_seq(c!(1.0, 1.0), c!(1.0, 1.0), 3).unwrap());
    /// ```
    pub fn new(n_phases: usize, has_shunt: bool, live_y_const: CooMat<c64>) -> Line {
        Line {n_phases, has_shunt, y_const: live_y_const, structure_version: 0}
    }

    /// Creates a new line, with the given z and z0.
    ///
    /// # Examples
    ///
    /// ```
    /// # use griphos::{c, c64, Line};
    /// let line = Line::new_from_sym_seq(c!(1.0, 1.0), c!(1.0, 1.0), 3);
    /// ```
    pub fn new_from_sym_seq(z_plus: c64, z_0: c64, n_phases: usize) -> Result<Line, String> {
        match y_branch_from_sym_seq(z_plus, z_0, n_phases) {
            Ok(y_const) => {
                Ok(Line {n_phases, has_shunt: false, y_const, structure_version: 0})
            },
            Err(s) => Err(s)
        }
    }

    /// Creates a new line, with the given z and z0, and total charging susceptances b_chg (positive sequence) and
    /// b0_chg (zero sequence), half of which is at each end.
    ///
    /// The line has a ground terminal, so must be wrapped using
    /// [`into_element_with_ground`](Line::into_element_with_ground).
    ///
    /// # Examples
    ///
    /// ```
    /// # use griphos::{c, c64, Line};
    /// let line = Line::new_from_sym_seq_with_charging(c!(1.0, 1.0), c!(1.0, 1.0), 1e-4, 5e-5, 3);
    /// ```
    pub fn new_from_sym_seq_with_charging(
        z_plus: c64, z_0: c64, b_chg: f64, b0_chg: f64, n_phases: usize
    ) -> Result<Line, String> {
        let y_series = y_branch_from_sym_seq(z_plus, z_0, n_phases)?;
        let y_shunt = y_shunt_from_sym_seq(c64::new(0.0, b_chg), c64::new(0.0, b0_chg), n_phases)?;
        let y_const = y_branch_with_shunt(&y_series, &y_shunt, n_phases);
        Ok(Line {n_phases, has_shunt: true, y_const, structure_version: 0})
    }

    /// Wraps an existing [`Line`] in an [`Element`].
    ///
    /// Panics if the line has a shunt: use [`into_element_with_ground`](Line::into_element_with_ground) instead.
    pub fn into_element(self, uid: &str, node_ids_0: Vec<NodeId>, node_ids_1: Vec<NodeId>) -> Element<Self> {
        assert!(!self.has_shunt, "A line with a shunt needs a ground node: use into_element_with_ground");
        self.into_element_impl(uid, node_ids_0, node_ids_1, None)
    }

    /// Wraps an existing [`Line`] that has a shunt in an [`Element`], with the shunt connected to node_id_ground.
    ///
    /// Panics if the line has no shunt.
    pub fn into_element_with_ground(
        self, uid: &str, node_ids_0: Vec<NodeId>, node_ids_1: Vec<NodeId>, node_id_ground: NodeId
    ) -> Element<Self> {
        assert!(self.has_shunt, "A line without a shunt has no ground node: use into_element");
        self.into_element_impl(uid, node_ids_0, node_ids_1, Some(node_id_ground))
    }

    fn into_element_impl(
        self, uid: &str, node_ids_0: Vec<NodeId>, node_ids_1: Vec<NodeId>, node_id_ground: Option<NodeId>
    ) -> Element<Self> {
        assert!(node_ids_0.len() == node_ids_1.len(), "Lines must have the same number of phases at each end");
        let node_ids = node_ids_0.into_iter().chain(node_ids_1).chain(node_id_ground).collect();
        Element::<Self>::new(uid.to_string(), node_ids, self)
    }
}

impl Line {
    /// Returns the number of phases (wires).
    pub fn n_phases(&self) -> usize {
        self.n_phases
    }

    /// Sets the branch admittance matrix that applies when the line is live, as ((branch_0, branch_1), y) triples.
    ///
    /// Returns an error, leaving the matrix unchanged, if it refers to a branch that doesn't exist.
    pub fn set_live_y_const(&mut self, y_const: CooMat<c64>) -> Result<(), String> {
        let old = std::mem::replace(&mut self.y_const, y_const);
        if let Err(msg) = self.validate() {
            self.y_const = old;
            return Err(msg);
        }
        if !old.iter().map(|x| x.0).eq(self.y_const.iter().map(|x| x.0)) {
            self.structure_version = new_structure_version();
        }
        Ok(())
    }
}

impl ElementSpec for Line {
    fn structure_version(&self) -> u64 {
        self.structure_version
    }

    /// n_phases terminals at the start and n_phases at the end, then a ground terminal if the line has a shunt.
    fn n_terms(&self) -> usize {
        2 * self.n_phases + usize::from(self.has_shunt)
    }

    /// Each wire is a branch, plus a shunt branch from each phase at each end to ground if the line has a shunt.
    fn live_n_branches(&self) -> usize {
        if self.has_shunt {3 * self.n_phases} else {self.n_phases}
    }

    /// The first n_phases branches run from the terminal at one end to the corresponding terminal at the other end.
    /// If the line has a shunt, the next n_phases run from each terminal at end 0 to ground, then the next n_phases
    /// from each terminal at end 1 to ground.
    ///
    /// Terminals are ordered as, e.g., (a0, b0, c0, a1, b1, c1) where the ends are 0, 1 and phases a, b, c, followed
    /// by g if the line has a shunt.
    fn live_branch_wiring(&self) -> Vec<(usize, usize)> {
        let n = self.n_phases;
        let series = (0..n).map(|i| (i, i + n));
        if self.has_shunt {
            series.chain((0..2 * n).map(|i| (i, 2 * n))).collect()
        } else {
            series.collect()
        }
    }

    fn live_y_const(&self) -> CooMat<c64> {
        self.y_const.clone()
    }
}

impl_g_serialize!(Line);

/// Calculates the branch admittance matrix from symmetric sequence components.
///
/// An implicit assumption is that z_plus == z_minus, which assumes certain
/// symmnetry in the line geometry. This is why "sym" is used in the name. It
/// is common to make this assumption as an approximation to the real world
/// case.
pub fn y_branch_from_sym_seq(z_plus: c64, mut z_0: c64, n_phases: usize) -> Result<CooMat<c64>, String> {
    if n_phases == 1 {
        // NOTE: How do we treat sequence components with single (and for that matter, two) wire lines?
        // We could effectively use the same matrix elements no matter the number of phases, i.e. picking submatrices
        // of the 3x3 3-wire phase impedance matrix. Comparing to opendss, we can confirm that this all matches for 3
        // or 2 phases, but not for single phase. In OpenDSS, single phase lines are treated as a special case by
        // setting z_0 => Z+ and then doing the regular calculation. This has the effect of giving a 1x1 impedance
        // matrix whose single element is Z+.
        //
        // All of this is open to interpretation (what does it mean to have sequence components for a single wire).
        // Below, we change the code to match OpenDSS's way of doing things, but is this really right?
        //
        // TODO: It would be nice to see how e.g. SINCAL does things too. It's not certain this is the best way.

        z_0 = z_plus;
    }

    if n_phases == 3 {
        let a: c64 = (2.0 * z_0 + z_plus) / (3.0 * z_0 * z_plus);
        let b: c64 = (-z_0 + z_plus) / (3.0 * z_0 * z_plus);
        Ok(vec![
            ((0, 0), a), ((0, 1), b), ((0, 2), b),
            ((1, 0), b), ((1, 1), a), ((1, 2), b),
            ((2, 0), b), ((2, 1), b), ((2, 2), a),
        ])
    } else if n_phases == 2 {
        let a = (z_0 + 2.0 * z_plus) / (2.0 * z_0 * z_plus + z_plus * z_plus);
        let b = (-z_0 + z_plus) / (2.0 * z_0 * z_plus + z_plus * z_plus);
        Ok(vec![
            ((0, 0), a), ((0, 1), b),
            ((1, 0), b), ((1, 1), a),
        ])
    } else if n_phases == 1 {
        let a = 3.0 / (z_0 + 2.0 * z_plus);
        Ok(vec![
            ((0, 0), a)
        ])
    }
    else {Err("n_phases must be 1, 2 or 3".to_string())}
}

/// Calculates the shunt phase admittance matrix from symmetric sequence components.
///
/// As for [`y_branch_from_sym_seq`], a single phase line uses y_plus only, matching OpenDSS.
pub fn y_shunt_from_sym_seq(y_plus: c64, y_0: c64, n_phases: usize) -> Result<CooMat<c64>, String> {
    if !(1..=3).contains(&n_phases) {
        return Err("n_phases must be 1, 2 or 3".to_string());
    }
    let y_0 = if n_phases == 1 {y_plus} else {y_0};
    let (y_self, y_mutual) = ((2.0 * y_plus + y_0) / 3.0, (y_0 - y_plus) / 3.0);
    Ok((0..n_phases).flat_map(|i| (0..n_phases).map(move |j| ((i, j), if i == j {y_self} else {y_mutual}))).collect())
}

/// Calculates the branch admittance matrix of a line with a shunt (see [`Line::new`]), from its series phase
/// admittance matrix and its total shunt phase admittance matrix, half of which is at each end.
pub fn y_branch_with_shunt(y_series: &CooMat<c64>, y_shunt: &CooMat<c64>, n_phases: usize) -> CooMat<c64> {
    let shunt_at = |offset: usize| y_shunt.iter().map(move |((i, j), y)| ((i + offset, j + offset), 0.5 * y));
    y_series.iter().cloned().chain(shunt_at(n_phases)).chain(shunt_at(2 * n_phases)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_line() {
        let ge = Line::new_from_sym_seq(c!(1.3, 0.1), c!(0.7,0.4), 3);
        println!("{}", &Wrap(ge.as_ref().unwrap()));
    }

    #[test]
    fn test_y_shunt_from_sym_seq() {
        let (y_plus, y_0) = (c!(0.0, 2.0), c!(0.0, 1.0));
        let y = coo_mat_to_dense(&y_shunt_from_sym_seq(y_plus, y_0, 3).unwrap(), 3, 3);
        let a = c64::from_polar(1.0, 2.0 * std::f64::consts::PI / 3.0);
        let v_plus = Mat::from_column_slice(3, 1, &[C_ONE, a * a, a]);
        let v_0 = Mat::from_column_slice(3, 1, &[C_ONE, C_ONE, C_ONE]);
        assert!((&y * &v_plus - &v_plus * y_plus).norm() < 1e-12);
        assert!((&y * &v_0 - &v_0 * y_0).norm() < 1e-12);
    }

    // A line with charging should be equivalent to the same line without, plus half the shunt admittance from each
    // phase at each end to ground.
    #[test]
    fn test_line_with_charging() {
        use crate::{GenericElement, Grounding, Load, Source, solve_network};

        let (z, z0, b, b0) = (c!(0.1, 0.3), c!(0.3, 0.9), 0.5, 0.2);
        // mode: "charging", "explicit" (equivalent explicit shunts) or "none".
        let solve = |mode: &str| -> Vec<c64> {
            let mut netw = Network::new();
            let abcn = vec![Phase::A, Phase::B, Phase::C, Phase::N];
            netw.add_bus(Bus::new("bus_0", abcn.clone(), 1.0)).unwrap();
            netw.add_bus(Bus::new("bus_1", abcn.clone(), 1.0)).unwrap();
            netw.add_bus(Bus::new("G", vec![Phase::N], 1.0)).unwrap();
            let nds = |b: &str| -> Vec<NodeId> {abcn.iter().map(|p| nd_id!(b, *p)).collect()};
            let gnd = nd_id!("G", Phase::N);
            netw.add_element(Grounding::new(1).into_element("gnd", vec![gnd.clone()])).unwrap();
            netw.add_element(Source::new_wye_slack(1.0, 3, true).into_element("src", nds("bus_0"), true)).unwrap();
            let s = vec![c!(0.1, 0.05), c!(0.2, 0.0), c!(0.15, 0.02)];
            netw.add_element(Load::new_wye(3, None, None, Some(s), true).into_element("ld", nds("bus_1"))).unwrap();
            let (nds_0, nds_1) = (nds("bus_0")[..3].to_vec(), nds("bus_1")[..3].to_vec());
            if mode == "charging" {
                let line = Line::new_from_sym_seq_with_charging(z, z0, b, b0, 3).unwrap();
                let elem = line.into_element_with_ground("line", nds_0.clone(), nds_1.clone(), gnd.clone());
                netw.add_element(elem).unwrap();
            } else {
                let line = Line::new_from_sym_seq(z, z0, 3).unwrap();
                netw.add_element(line.into_element("line", nds_0.clone(), nds_1.clone())).unwrap();
            }
            if mode == "explicit" {
                let y_half: CooMat<c64> = y_shunt_from_sym_seq(c!(0.0, b), c!(0.0, b0), 3).unwrap()
                    .into_iter().map(|(ij, y)| (ij, 0.5 * y)).collect();
                for (uid, nds) in [("sh_0", nds_0), ("sh_1", nds_1)] {
                    let shunt = GenericElement::new(4, vec![(0, 3), (1, 3), (2, 3)]).with_live_y_const(y_half.clone());
                    let nds = nds.into_iter().chain([gnd.clone()]).collect();
                    netw.add_element(shunt.into_element(uid, nds)).unwrap();
                }
            }
            let result = solve_network(&mut netw, "nodal_rect", None).unwrap();
            assert!(result.statuses.iter().all(|s| s.status.flags.contains(crate::SolverStatusFlags::SUCCESS)));
            netw.bus("bus_1").unwrap().borrow().vs().collect()
        };
        let (vs, vs_expected, vs_none) = (solve("charging"), solve("explicit"), solve("none"));
        assert!(vs.iter().zip(&vs_expected).all(|(v, v_exp)| (v - v_exp).norm() < 1e-9), "{vs:?} vs {vs_expected:?}");
        assert!(vs[..3].iter().zip(&vs_none).all(|(v, v_none)| (v - v_none).norm() > 1e-3), "charging has no effect");
    }
}

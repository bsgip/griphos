//! Source elements.

use std::fmt::Debug;

use serde::Serialize;

use crate::foundation::*;
use crate::network::*;

/// Tagged enum for power/voltage control in sources.
#[derive(Debug, serde::Serialize)]
pub enum SourceControl {
    SL {vmag: Vec<f64>, vang: Vec<f64>},
    PV {p: Vec<f64>, vmag: Vec<f64>},
    PQ {s: Vec<c64>},
}

/// A generation source or infeeder that may be voltage controlled.
#[derive(Debug, serde::Serialize)]
pub struct Source {
    /// Number of terminals on the source.
    n_terms: usize,
    /// Branch wiring specified as (term_0, term_1) tuples.
    branch_wiring: Vec<(usize, usize)>,
    /// Source control, slack, PV or PQ.
    control: SourceControl,
    /// Index of any grounded terminal(s), normally the neutral terminal of the load if there is one.
    grounding: Vec<usize>,
    /// Updated (see [`new_structure_version`]) when the structure changes.
    #[serde(skip)]
    structure_version: u64,
}

crate::impl_type_str_of!(Source);

impl Source {
    /// Creates a new [`Source`].
    pub fn new(
        n_terms: usize, branch_wiring: Vec<(usize, usize)>, control: SourceControl, live_grounding: Option<Vec<usize>>
    ) -> Source {
        Source { n_terms, branch_wiring, control, grounding: live_grounding.unwrap_or_default(), structure_version: 0 }
    }

    /// Creates a new wye-connected slack source with default positive sequence reference angles.
    pub fn new_wye_slack(vmag: f64, n_phases: usize, is_grounded: bool) -> Self {
        let vang: Vec<f64> = (0..n_phases).map(|i| (-(i as f64) * TAU / 3.0).rem_euclid(TAU)).collect();
        let grounding = if is_grounded {vec![n_phases]} else {vec![]};
        Self {
            n_terms: n_phases + 1, // Add 1 for neutral.
            branch_wiring: wye_connection(n_phases).unwrap(),
            control: SourceControl::SL {vmag: vec![vmag; n_phases], vang },
            grounding,
            structure_version: 0,
        }
    }

    /// Creates a new delta-connected slack source with default positive sequence reference angles.
    pub fn new_delta_slack(vmag: f64, n_phases: usize) -> Self {
        let vang: Vec<f64> = (0..n_phases).map(|i| (((1 - i) as f64) * TAU / 3.0).rem_euclid(TAU)).collect();
        Self {
            n_terms: n_phases,
            branch_wiring: delta_connection(n_phases).unwrap(),
            control: SourceControl::SL {vmag: vec![vmag; n_phases], vang },
            grounding: vec![],
            structure_version: 0,
        }
    }

    /// Creates a new wye-connected PV source. n_phases is the number of live terminals.
    pub fn new_wye_pv(p_tot: f64, vmag: f64, n_phases: usize, is_grounded: bool) -> Self {
        let grounding = if is_grounded {vec![n_phases]} else {vec![]};
        Self {
            n_terms: n_phases + 1,
            branch_wiring: wye_connection(n_phases).unwrap(),
            control: SourceControl::PV { p: vec![p_tot / n_phases as f64; n_phases], vmag: vec![vmag; n_phases] },
            grounding,
            structure_version: 0,
        }
    }

    /// Creates a new delta-connected PV source.
    pub fn new_delta_pv(p_tot: f64, vmag: f64, n_phases: usize) -> Self {
        Self {
            n_terms: n_phases,
            branch_wiring: delta_connection(n_phases).unwrap(),
            control: SourceControl::PV { p: vec![p_tot / n_phases as f64; n_phases], vmag: vec![vmag; n_phases] },
            grounding: vec![],
            structure_version: 0,
        }
    }

    /// Creates a new wye-connected PQ (uncontrolled) source. n_phases is the number of live terminals.
    pub fn new_wye_pq(s_tot: c64, n_phases: usize, is_grounded: bool) -> Self {
        let grounding = if is_grounded {vec![n_phases]} else {vec![]};
        Self {
            n_terms: n_phases + 1,
            branch_wiring: wye_connection(n_phases).unwrap(),
            control: SourceControl::PQ { s: vec![s_tot / n_phases as f64; n_phases] },
            grounding,
            structure_version: 0,
        }
    }

    /// Creates a new delta-connected PQ (uncontrolled) source.
    pub fn new_delta_pq(s_tot: c64, n_phases: usize) -> Self {
        Self {
            n_terms: n_phases + 1,
            branch_wiring: delta_connection(n_phases).unwrap(),
            control: SourceControl::PQ { s: vec![s_tot / n_phases as f64; n_phases] },
            grounding: vec![],
            structure_version: 0,
        }
    }

    /// Wraps a [`Source`] in a new [`Element`], with the given [`NodeId`]s.
    ///
    /// If set_angle_refs_from_phases is true and control is slack, set the phase reference angles using the standard
    /// positive sequence angles for phases A, B, C.
    pub fn into_element(mut self, uid: &str, node_ids: Vec<NodeId>, set_angle_refs_from_phases: bool)
    -> Element<Self> {
        if set_angle_refs_from_phases && let SourceControl::SL {vmag: _, vang } = &mut self.control {
            *vang = self.branch_wiring.iter().map(
                |(i0, i1)| (node_ids[*i0].p.v_nom_pu() - node_ids[*i1].p.v_nom_pu()).arg()
            ).collect();
        }
        Element::<Self>::new(uid.to_string(), node_ids, self)
    }
}

/// Access to the source's control, i.e. its setpoints. Each of the control's lists has one value per branch.
impl Source {
    /// The source's control: slack, PV or PQ, with its setpoints.
    pub fn control(&self) -> &SourceControl {
        &self.control
    }

    /// Sets the source's control, e.g. to change its type or setpoints.
    ///
    /// Returns an error, leaving the control unchanged, unless each of its lists has one value per branch.
    pub fn set_control(&mut self, control: SourceControl) -> Result<(), String> {
        let lens = match &control {
            SourceControl::SL {vmag, vang} => vec![vmag.len(), vang.len()],
            SourceControl::PV {p, vmag} => vec![p.len(), vmag.len()],
            SourceControl::PQ {s} => vec![s.len()],
        };
        for n in lens {
            self.check_len(n)?;
        }
        if std::mem::discriminant(&control) != std::mem::discriminant(&self.control) {
            self.structure_version = new_structure_version();
        }
        self.control = control;
        Ok(())
    }

    /// Sets the voltage magnitude setpoints of a slack or PV source, one per branch, keeping its other setpoints.
    ///
    /// Returns an error, leaving the control unchanged, if the source is PQ or the number of values is wrong.
    pub fn set_vmag(&mut self, vmag: Vec<f64>) -> Result<(), String> {
        self.check_len(vmag.len())?;
        match &mut self.control {
            SourceControl::SL {vmag: v, vang: _} | SourceControl::PV {p: _, vmag: v} => *v = vmag,
            SourceControl::PQ {..} => return Err("a PQ source has no voltage magnitude setpoint".to_string()),
        }
        Ok(())
    }

    /// Sets the voltage angle setpoints of a slack source, one per branch, keeping its magnitudes.
    ///
    /// Returns an error, leaving the control unchanged, if the source isn't slack or the number of values is wrong.
    pub fn set_vang(&mut self, vang: Vec<f64>) -> Result<(), String> {
        self.check_len(vang.len())?;
        match &mut self.control {
            SourceControl::SL {vmag: _, vang: v} => *v = vang,
            _ => return Err("only a slack source has voltage angle setpoints".to_string()),
        }
        Ok(())
    }

    /// Sets the real power setpoints of a PV source, one per branch, keeping its voltage magnitudes.
    ///
    /// Returns an error, leaving the control unchanged, if the source isn't PV or the number of values is wrong.
    pub fn set_p(&mut self, p: Vec<f64>) -> Result<(), String> {
        self.check_len(p.len())?;
        match &mut self.control {
            SourceControl::PV {p: v, vmag: _} => *v = p,
            _ => return Err("only a PV source has real power setpoints".to_string()),
        }
        Ok(())
    }

    /// Sets the complex power setpoints of a PQ source, one per branch.
    ///
    /// Returns an error, leaving the control unchanged, if the source isn't PQ or the number of values is wrong.
    pub fn set_s(&mut self, s: Vec<c64>) -> Result<(), String> {
        self.check_len(s.len())?;
        match &mut self.control {
            SourceControl::PQ {s: v} => *v = s,
            _ => return Err("only a PQ source has complex power setpoints".to_string()),
        }
        Ok(())
    }

    // Checks that a list of setpoints has one value per branch.
    fn check_len(&self, n: usize) -> Result<(), String> {
        let n_branches = self.branch_wiring.len();
        if n != n_branches {
            return Err(format!("expected {n_branches} setpoints, one per branch of the source, got {n}"));
        }
        Ok(())
    }
}

impl ElementSpec for Source {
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

    /// The constant power component of a [`Source`] depends on its [`SourceControl`] type.
    fn live_s_const(&self) -> Vec<(usize, c64)> {
        match &self.control {
            SourceControl::PV {p, vmag: _} => {
                (0..self.live_n_branches()).zip(p).map(|(i, pi)| (i, c!(*pi, 0.0))).collect()
            },
            SourceControl::PQ {s} => {
                (0..self.live_n_branches()).zip(s).map(|(i, si)| (i, *si)).collect()
            }
            _ => vec![]
        }
    }

    /// The constant voltage magnitude component of a [`Source`] is present for slack or PV.
    fn live_vmag_const(&self) -> Vec<(usize, f64)> {
        match &self.control {
            SourceControl::SL {vmag, vang: _} => {
                (0..self.live_n_branches()).zip(vmag).map(|(i, vmagi)| (i, *vmagi)).collect()
            }
            SourceControl::PV {p: _, vmag} => {
                (0..self.live_n_branches()).zip(vmag).map(|(i, vmagi)| (i, *vmagi)).collect()
            },
            _ => vec![]
        }
    }

    /// The constant voltage angle component of a [`Source`] is present for slack.
    fn live_vang_const(&self) -> Vec<(usize, f64)> {
        match &self.control {
            SourceControl::SL {vmag: _, vang} => {
                (0..self.live_n_branches()).zip(vang).map(|(i, vangi)| (i, *vangi)).collect()
            },
            _ => vec![]
        }
    }

    fn live_grounding(&self) -> Vec<usize> {
        self.grounding.clone()
    }
}

impl_g_serialize!(Source);

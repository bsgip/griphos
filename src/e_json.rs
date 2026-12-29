//! Parsing the e-JSON data network format.

use log::warn;
use sprs::vec;
use std::fs::File;
use std::io::{BufReader, Read};
use serde::Deserialize;
use std::collections::HashMap;
use std::str::FromStr;

use crate::connector::*;
use crate::e_json_generated_types::{self as ejt, TwoNumberArray, TwoPositiveNumberArray, TapSide};
use crate::foundation::*;
use crate::grounding::*;
use crate::line::*;
use crate::load::*;
use crate::network::*;
use crate::source::*;
use crate::transformer::*;

// TODO: much cleaning up is needed!

const V_FACTOR: f64 = 1e-3; // Convert e-JSON V to internal kV
const I_FACTOR: f64 = 1e-3; // Convert e-JSON A to internal kA
const S_FACTOR: f64 = 1e-6; // Convert e-JSON W to internal MW
const Z_FACTOR: f64 = 1.0; // Convert e-JSON Ohm to internal Ohm
const Y_FACTOR: f64 = 1.0; // Convert e-JSON S to internal S

// The bus representing e-JSON's common ground, G.
const GROUND_BUS: &str = "G";

#[derive(Deserialize)]
#[serde(untagged)]
#[allow(clippy::large_enum_variant)]
enum Component {
    Connector(ejt::Connector),
    Generator(ejt::Generator),
    Infeeder(ejt::Infeeder),
    Line(ejt::Line),
    Load(ejt::Load),
    Node(ejt::Node),
    Transformer(ejt::Transformer),
}

#[derive(Deserialize)]
struct Root {
    ejson_version: Option<String>,
    id: Option<String>,
    voltage_type: String,
    user_data: Option<Box<serde_json::value::RawValue>>,
    components: Vec<Component>,
}

/// Parses the e-JSON file at path.
///
/// # Examples
///
/// ```
/// # use griphos::parse_ejson_file;
/// let netw = parse_ejson_file("test_data/netw-i1l1s1.json");
/// ```
pub fn parse_ejson_file(path: &str) -> serde_json::Result<Network> {
    let file = File::open(path).expect("Failed to open test file");
    let reader = BufReader::new(file);
    parse_ejson(reader)
}

/// Parses the e-JSON file like object.
///
/// # Examples
///
/// ```
/// # use griphos::parse_ejson;
/// # use std::io::BufReader;
/// # use std::fs::File;
/// let file = File::open("test_data/netw-i1l1s1.json").expect("Failed to open test file");
/// let reader = BufReader::new(file);
/// let netw = parse_ejson(reader);
/// ```
pub fn parse_ejson<R: Read>(reader: R) -> serde_json::Result<Network> {
    let mut json_value: serde_json::Value = serde_json::from_reader(reader)?;
    fix_transformers_kludge(&mut json_value);
    let root = Root::deserialize(json_value)?;
    convert_to_network(root).map_err(serde::de::Error::custom)
}

fn fix_transformers_kludge(json_value: &mut serde_json::Value) {
    if let Some(obj) = json_value.as_object_mut()
        && let Some(serde_json::Value::Array(components)) = obj.get_mut("components")
    {
        for component in components {
            if let Some(comp_obj) = component.as_object_mut() &&
                matches!(comp_obj.get("type"), Some(serde_json::Value::String(s)) if s == "Transformer")
            {
                let z_p = comp_obj.get("z_p").cloned();
                let z_s = comp_obj.get("z_s").cloned();
                let user_data = comp_obj.entry("user_data")
                    .or_insert_with(|| serde_json::Value::Object(Default::default()));
                if let Some(user_data_obj) = user_data.as_object_mut() {
                    user_data_obj.entry("z_p".to_string()).or_insert(z_p.unwrap_or(serde_json::Value::Null));
                    user_data_obj.entry("z_s".to_string()).or_insert(z_s.unwrap_or(serde_json::Value::Null));
                }
            }
        }
    }
}

fn convert_to_network(schema: Root) -> Result<Network, String> {
    if let Some(version) = &schema.ejson_version
        && version.split('.').next() != Some("2")
    {
        return Err(format!("e-JSON version {version} isn't supported: only version 2 is"));
    }

    let mut netw = Network::new();

    // Add an explicit ground node.
    let _ = netw.add_bus(Bus::new(GROUND_BUS, vec![Phase::N], 1.0));

    // Make sure it's explicitly grounded.
    let _ = netw.add_element(Grounding::new(1).into_element(GROUND_BUS, vec![ground_nd_id()])).unwrap();

    let vt = schema.voltage_type;
    let vt_factor = if vt == "ll" {SQRT_3_INV} else {1.0};
    let comps = &schema.components;
    for comp in comps {
        match comp {
            Component::Node(ejt::Node{
                id, lat_long: _, phs, type_: _, user_data: _, v, v_base, xy: _
            }) => {
                handle_node(&mut netw, vt_factor, id, phs, v_base.0, v)?
            },
            Component::Infeeder(ejt::Infeeder{
                cons, i_max, id, in_service, type_, user_data, v_setpoint
            }) => {
                handle_infeeder(&mut netw, vt_factor, id, cons, in_service, v_setpoint)?
            },
            Component::Generator(ejt::Generator{
                cons, cost, fixed_voltage, id, in_service, is_reference, p_max, p_min, q_max, q_min, type_, user_data,
                v_setpoint, wiring
            }) => {
                warn!("Unimplemented ejson {type_}. Ignoring.");
            },
            Component::Line(ejt::Line::Variant0{
                b0_chg, b_chg, cons, i_max, id, in_service, length, type_: _, user_data: _, z, z0
            }) => {
                handle_line_seq(&mut netw, id, cons, in_service, i_max, z, z0, b_chg, b0_chg, *length)?;
            },
            Component::Line(ejt::Line::Variant1{
                cons, i_max: _, id, in_service, length, type_: _, user_data: _, y_shunt_matrix, z_matrix
            }) => {
                handle_line_matrix(&mut netw, id, cons, in_service, z_matrix, y_shunt_matrix, *length)?;
            },
            Component::Transformer(transformer @ ejt::Transformer::Variant0 {..}) => {
                handle_transformer(&mut netw, transformer)?;
            },
            Component::Transformer(transformer @ ejt::Transformer::Variant1 {..}) => {
                handle_transformer(&mut netw, transformer)?;
            },
            Component::Connector(ejt::Connector{
                cons, i_max, id, in_service, switch_state,
                type_,
                user_data,
            }) => {
                handle_connector(&mut netw, id, cons, in_service, i_max, switch_state)?;
            },
            Component::Load(ejt::Load{
                cons, i, id, s, type_: _, user_data: _, wiring, in_service, y,
            }) => {
                handle_load(&mut netw, id, cons, wiring, in_service, y, i, s)?;
            },
        };
    }
    Ok(netw)
}

fn convert_complex(c: &ejt::ComplexNumber, factor: f64) -> c64 {
    c64 {re: c[0] * factor, im: c[1] * factor}
}

fn convert_complexes<'a>(cs: impl Iterator<Item = &'a ejt::ComplexNumber>, factor: f64) -> Vec<c64> {
    cs.map(|c| convert_complex(c, factor)).collect()
}

fn ground_nd_id() -> NodeId {
    nd_id!(GROUND_BUS, Phase::N)
}

// Numbers after G are informational, since there's a single common ground.
fn is_ground(ph: &str) -> bool {
    ph.starts_with('G')
}

// Converts an e-JSON phase that isn't ground.
fn convert_phase(ph: &str) -> Result<Phase, String> {
    use Phase::*;
    match ph {
        "A" => Ok(A), "B" => Ok(B), "C" => Ok(C), "N" => Ok(N),
        "A1" => Ok(A1), "B1" => Ok(B1), "C1" => Ok(C1), "N1" => Ok(N1),
        "A2" => Ok(A2), "B2" => Ok(B2), "C2" => Ok(C2), "N2" => Ok(N2),
        "A3" => Ok(A3), "B3" => Ok(B3), "C3" => Ok(C3), "N3" => Ok(N3),
        _ => Err(format!("e-JSON phase {ph} isn't supported")),
    }
}

// The bus node for phase ph of an e-JSON node: G is the common ground.
fn convert_nd_id(node: &str, ph: &str) -> Result<NodeId, String> {
    if is_ground(ph) {Ok(ground_nd_id())} else {Ok(nd_id!(node, convert_phase(ph)?))}
}

fn convert_in_service(in_service: &Option<ejt::InService>) -> bool {
    match in_service {
        Some(x) => x.0,
        None => true,
    }
}

fn get_nd_ids(id: &str, cons: &[ejt::Connection]) -> Result<Vec<Vec<NodeId>>, String> {
    cons.iter()
        .map(|con| con.phs.iter().map(|ph| convert_nd_id(&con.node, ph)).collect::<Result<Vec<_>, _>>())
        .collect::<Result<_, _>>()
        .map_err(|e| format!("{id}: {e}"))
}

// Checks a wye connection: 2 to 4 phases, the last being its star point, a neutral or ground.
fn check_wye(id: &str, con: &ejt::Connection) -> Result<(), String> {
    let n = con.phs.len();
    if !(2..=4).contains(&n) || !con.phs[n - 1].starts_with(['N', 'G']) {
        return Err(format!("{id}: a wye connection has 2 to 4 phases, the last being a neutral (N) or ground (G)"));
    }
    Ok(())
}

fn handle_node(
    netw: &mut Network, vt_factor: f64,
    id: &str, phs: &[ejt::NodePhsItem], v_base: f64, maybe_v: &Option<ejt::ComplexArray>,
) -> Result<(), String> {
    // G is the common ground, rather than a node of this bus.
    let keep: Vec<usize> = (0..phs.len()).filter(|&i| !is_ground(&phs[i])).collect();
    let bus_phs = keep.iter().map(|&i| convert_phase(&phs[i])).collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("Node {id}: {e}"))?;
    let bus = netw.add_bus(Bus::new(id, bus_phs, v_base * vt_factor * V_FACTOR))?;
    if let Some(v) = maybe_v {
        if v.len() != phs.len() {
            return Err(format!("Node {id}: v must have a value for each phase"));
        }
        bus.borrow_mut().set_vs(keep.iter().map(|&i| convert_complex(&v[i], V_FACTOR)));
    }
    Ok(())
}

fn handle_infeeder(
    netw: &mut Network, vt_factor: f64,
    id: &str, cons: &ejt::OneConnection, in_service: &Option<ejt::InService>,
    v_setpoint: &ejt::PositiveNumber,
) -> Result<(), String> {
    check_wye(id, &cons[0])?;
    let nd_ids = get_nd_ids(id, &cons.0)?.remove(0);
    let vmag = v_setpoint.0 * vt_factor * V_FACTOR;
    let elem = netw.add_element(Source::new_wye_slack(vmag, nd_ids.len() - 1, false).into_element(id, nd_ids, true))?;
    elem.borrow_mut().set_is_in_service(convert_in_service(in_service));
    Ok(())
}

// Returns a line's bus nodes at each end, which must have the same number of conductors.
fn get_line_nd_ids(id: &str, cons: &ejt::TwoConnections) -> Result<(Vec<NodeId>, Vec<NodeId>), String> {
    let mut nd_ids = get_nd_ids(id, &cons.0)?;
    let nd_ids_1 = nd_ids.pop().unwrap();
    let nd_ids_0 = nd_ids.pop().unwrap();
    if nd_ids_0.len() != nd_ids_1.len() {
        return Err(format!("Line {id}: connections must have the same number of phases"));
    }
    Ok((nd_ids_0, nd_ids_1))
}

#[allow(clippy::too_many_arguments)]
fn handle_line_seq(
    netw: &mut Network,
    id: &str, cons: &ejt::TwoConnections, in_service: &Option<ejt::InService>, i_max: &Option<ejt::IMax>,
    z: &ejt::ComplexNumber, z0: &ejt::ComplexNumber, b_chg: &Option<f64>, b0_chg: &Option<f64>, length: f64
) -> Result<(), String> {
    let (nd_ids_0, nd_ids_1) = get_line_nd_ids(id, cons)?;
    let n_phases = nd_ids_0.len();
    let z = length * convert_complex(z, Z_FACTOR);
    let z0= length * convert_complex(z0, Z_FACTOR);
    // b0_chg defaults to b_chg.
    let b = length * Y_FACTOR * b_chg.unwrap_or(0.0);
    let b0 = length * Y_FACTOR * b0_chg.or(*b_chg).unwrap_or(0.0);
    let elem = if b == 0.0 && b0 == 0.0 {
        let line = Line::new_from_sym_seq(z, z0, n_phases).map_err(|e| format!("Line {id}: {e}"))?;
        netw.add_element(line.into_element(id, nd_ids_0, nd_ids_1))
    } else {
        let line = Line::new_from_sym_seq_with_charging(z, z0, b, b0, n_phases)
            .map_err(|e| format!("Line {id}: {e}"))?;
        netw.add_element(line.into_element_with_ground(id, nd_ids_0, nd_ids_1, ground_nd_id()))
    }?;
    elem.borrow_mut().set_is_in_service(convert_in_service(in_service));
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn handle_line_matrix(
    netw: &mut Network,
    id: &str, cons: &ejt::TwoConnections, in_service: &Option<ejt::InService>,
    z_matrix: &ejt::ComplexMatrix, y_shunt_matrix: &Option<ejt::ComplexMatrix>, length: f64
) -> Result<(), String> {
    let (nd_ids_0, nd_ids_1) = get_line_nd_ids(id, cons)?;
    let n = nd_ids_0.len();
    let is_n_by_n = |m: &ejt::ComplexMatrix| m.len() == n && m.iter().all(|row| row.len() == n);
    if !is_n_by_n(z_matrix) {
        return Err(format!("Line {id}: z_matrix must be {n} x {n}"));
    }
    if y_shunt_matrix.as_ref().is_some_and(|m| !is_n_by_n(m)) {
        return Err(format!("Line {id}: y_shunt_matrix must be {n} x {n}"));
    }
    let z = Mat::<c64>::from_fn(n, n, |r, c| length * convert_complex(&z_matrix[r][c], Z_FACTOR));
    let y = z.try_inverse().ok_or_else(|| format!("Line {id}: z_matrix is singular"))?;
    let entries = |f: &dyn Fn(usize, usize) -> c64| -> CooMat<c64> {
        (0..n).flat_map(|r| (0..n).map(move |c| (r, c))).map(|(r, c)| ((r, c), f(r, c))).collect()
    };
    let y_const = entries(&|r, c| y[(r, c)]);
    let y_shunt = y_shunt_matrix.as_ref().map(|m| entries(&|r, c| length * convert_complex(&m[r][c], Y_FACTOR)));

    let elem = if let Some(y_shunt) = y_shunt {
        let line = Line::new(n, true, y_branch_with_shunt(&y_const, &y_shunt, n));
        netw.add_element(line.into_element_with_ground(id, nd_ids_0, nd_ids_1, ground_nd_id()))?
    } else {
        netw.add_element(Line::new(n, false, y_const).into_element(id, nd_ids_0, nd_ids_1))?
    };
    elem.borrow_mut().set_is_in_service(convert_in_service(in_service));
    Ok(())
}

fn ejson_complex(value: &serde_json::Value) -> Option<c64> {
    if value.is_null() {
        None
    } else {
        value.as_array().map(|arr| c!(arr[0].as_f64().unwrap(), arr[1].as_f64().unwrap()))
    }
}

fn handle_transformer(netw: &mut Network, transformer: &ejt::Transformer) -> Result<(), String> {
    let (id, cons, vector_group, n_winding_pairs, nom_turns_ratio, tap_side, tap_factor, tap_range, taps, user_data) =
        match transformer {
            ejt::Transformer::Variant0 {
                id, cons, vector_group, n_winding_pairs, nom_turns_ratio, user_data, tap_side, tap_factor, tap_range,
                taps, ..
            } => {
                (
                    id, cons, vector_group, n_winding_pairs, nom_turns_ratio, tap_side, tap_factor, tap_range, taps,
                    user_data.as_ref().unwrap(),
                )
            },
            ejt::Transformer::Variant1 {
                id, cons, vector_group, n_winding_pairs, nom_turns_ratio, user_data, tap_side, tap_factor, tap_range,
                taps, ..
            } => {
                (
                    id, cons, vector_group, n_winding_pairs, nom_turns_ratio, tap_side, tap_factor, tap_range, taps,
                    user_data.as_ref().unwrap(),
                )
            },
        };

    let n_winding_pairs = n_winding_pairs.as_ref().expect("Currenly n_winding_pairs is required").0 as usize;

    // typify messes up z_p and z_s, so we're using a KLUDGE involving user_data.
    // At least one of z_p and z_s is required; a missing one is zero.
    let [z_p, z_s] = ["z_p", "z_s"].map(|k| ejson_complex(user_data.get(k).unwrap()).map(|z| Z_FACTOR * z));
    if z_p.is_none() && z_s.is_none() {
        return Err(format!("Transformer {id}: at least one of z_p and z_s is required"));
    }
    let (z_p, z_s) = (z_p.unwrap_or(C_ZERO), z_s.unwrap_or(C_ZERO));
    if z_p == C_ZERO && z_s == C_ZERO {
        return Err(format!("Transformer {id}: z_p and z_s can't both be zero"));
    }

    let turns_ratio: c64 = convert_complex(nom_turns_ratio, 1.0);
    let turns: Vec<c64> = vec![C_ONE, 1.0 / turns_ratio];

    let tx_taps = if let Some(tap_side) = tap_side && let Some(factor) = tap_factor && let Some(tap_range) = tap_range {
        let side = match tap_side {TapSide::Primary => 0, TapSide::Secondary => 1};
        let min_tap = tap_range[0];
        let max_tap = tap_range[1];
        Some(TransformerTaps::new(side, *factor, min_tap as i32, max_tap as i32, taps.len()))
    } else {
        None
    };

    // Single phase windings have two terminals; otherwise, wye windings list their star point after their phases.
    let vg_parsed = VectorGroup::from_str(vector_group)?;
    for (con, wt) in cons.0.iter().zip(&vg_parsed.winding_types) {
        let n_expected = match (wt, n_winding_pairs) {
            (_, 1) => 2,
            (WindingType::Y, n) => n + 1,
            (_, n) => n,
        };
        if con.phs.len() != n_expected {
            return Err(format!("Transformer {id}: expected {n_expected} phases for a {wt:?} winding"));
        }
        if *wt == WindingType::Y {
            check_wye(id, con)?;
        }
    }
    let nd_ids: Vec<NodeId> = get_nd_ids(id, &cons.0)?.into_iter().flatten().collect();

    netw.add_element(
        Transformer::new_with_vector_group(
            n_winding_pairs,
            turns,
            tx_taps,
            vec![z_p, z_s],
            vector_group
        )?.into_element(id, nd_ids)
    )?;

    Ok(())
}

fn handle_connector(
    netw: &mut Network,
    id: &str, cons: &ejt::TwoOrMoreConnections, in_service: &Option<ejt::InService>, i_max: &Option<ejt::IMax>,
    switch_state: &Option<ejt::ConnectorSwitchState>
) -> Result<(), String> {
    let nd_ids = get_nd_ids(id, &cons.0)?;
    if nd_ids.iter().any(|x| x.len() != nd_ids[0].len()) {
        return Err(format!("Connector {id}: connections must have the same number of phases"));
    }
    // e-JSON joins connections by position, whereas Connector joins nodes with the same phase (G being the ground
    // bus's N), so they must agree.
    if nd_ids.iter().any(|x| x.iter().zip(&nd_ids[0]).any(|(a, b)| a.p != b.p)) {
        return Err(format!("Connector {id}: joining different phases (other than N and G) isn't supported"));
    }
    let nd_ids_flat: Vec<NodeId> = nd_ids.into_iter().flatten().collect();
    let switch_state = if let Some(x) = switch_state {
        match x {
            ejt::ConnectorSwitchState::NoSwitch => SwitchState::NoSwitch,
            ejt::ConnectorSwitchState::Closed => SwitchState::Closed,
            ejt::ConnectorSwitchState::Open => SwitchState::Open,
        }
    } else {SwitchState::NoSwitch};
    let elem = netw.add_element(Connector::new(nd_ids_flat.len(), switch_state).into_element(id, nd_ids_flat))?;
    elem.borrow_mut().set_is_in_service(convert_in_service(in_service));
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn handle_load(
    netw: &mut Network,
    id: &str, cons: &ejt::OneConnection,
    wiring: &ejt::Wiring, in_service: &Option<ejt::InService>,
    y: &[ejt::ComplexNumber], i: &[ejt::ComplexNumber], s: &[ejt::ComplexNumber],
) -> Result<(), String> {
    let nd_ids = get_nd_ids(id, &cons.0)?.remove(0);
    let n = nd_ids.len();
    let branch_wiring = match *wiring {
        ejt::Wiring::Wye => {
            check_wye(id, &cons[0])?;
            (0..n - 1).map(|k| (k, n - 1)).collect()
        },
        ejt::Wiring::Delta => match n {
            2 => vec![(0, 1)],
            3 => vec![(0, 1), (1, 2), (2, 0)],
            _ => return Err(format!("Load {id}: a delta connection has 2 or 3 phases")),
        },
    };
    // Empty (absent) components are None.
    let convert = |v: &[ejt::ComplexNumber], factor| (!v.is_empty()).then(|| convert_complexes(v.iter(), factor));
    let (y, i, s) = (convert(y, Y_FACTOR), convert(i, I_FACTOR), convert(s, S_FACTOR));
    let spec = Load::new(n, branch_wiring, y, i, s, None);
    spec.validate().map_err(|e| format!("Load {id}: {e}"))?;
    let elem = netw.add_element(spec.into_element(id, nd_ids))?;
    elem.borrow_mut().set_is_in_service(convert_in_service(in_service));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ejson_file() {
        let mut network = parse_ejson_file("test_data/netw-i1l1s1.json")
            .expect("Failed to parse e-JSON");
        println!("{}", Wrap(&network));

        // Add assertions based on what you expect in the network
        // For example:
        // assert_eq!(network.nodes.len(), 5);
        // assert_eq!(network.name, "TestNetwork");
    }

    // The transformer impedance can be on either side, or split between them: z_s alone is equivalent to z_p alone if
    // z_p = r^2 z_s, where r is the turns ratio.
    #[test]
    fn test_transformer_z_p_z_s() {
        let base: serde_json::Value =
            serde_json::from_reader(File::open("test_data/netw-txdyn11.json").unwrap()).unwrap();
        let (z, r): (c64, f64) = (c!(0.01, 0.04), 45.91);
        let parse = |z_p: Option<c64>, z_s: Option<c64>| {
            let mut json = base.clone();
            for comp in json["components"].as_array_mut().unwrap() {
                if comp["type"] == "Transformer" {
                    let obj = comp.as_object_mut().unwrap();
                    assert!(obj["nom_turns_ratio"] == serde_json::json!([r, 0]));
                    for (k, v) in [("z_p", z_p), ("z_s", z_s)] {
                        match v {
                            Some(v) => obj.insert(k.to_string(), serde_json::json!([v.re, v.im])),
                            None => obj.remove(k),
                        };
                    }
                }
            }
            parse_ejson(json.to_string().as_bytes())
        };
        let solve = |z_p: Option<c64>, z_s: Option<c64>| -> Vec<c64> {
            let mut netw = parse(z_p, z_s).unwrap();
            let result = crate::solve_network(&mut netw, "nodal_rect", None, None).unwrap();
            assert!(result.statuses.iter().all(|s| s.status.flags.contains(crate::SolverStatusFlags::SUCCESS)));
            let mut buses: Vec<_> = netw.buses().map(|b| (b.borrow().uid().to_string(), b.borrow().vs().collect()))
                .collect::<Vec<(String, Vec<c64>)>>();
            buses.sort_by(|a, b| a.0.cmp(&b.0));
            buses.into_iter().flat_map(|(_, vs)| vs).collect()
        };
        let vs_s = solve(None, Some(z));
        let max_diff = |vs: Vec<c64>| vs.iter().zip(&vs_s).map(|(a, b)| (a - b).norm()).fold(0.0, f64::max);
        assert!(max_diff(solve(Some(C_ZERO), Some(z))) < 1e-12);
        assert!(max_diff(solve(Some(r * r * z), None)) < 1e-9);
        assert!(max_diff(solve(Some(0.5 * r * r * z), Some(0.5 * z))) < 1e-9);
        // The impedance makes a difference.
        assert!(max_diff(solve(None, Some(0.1 * z))) > 1e-4);

        assert!(parse(None, None).is_err());
        assert!(parse(Some(C_ZERO), Some(C_ZERO)).is_err());
    }

    // An invalid load is a parse error rather than a panic.
    #[test]
    fn test_load_errors() {
        let base: serde_json::Value =
            serde_json::from_reader(File::open("test_data/netw-i1l1s1.json").unwrap()).unwrap();
        let parse_with_load = |phs: serde_json::Value, y: serde_json::Value| {
            let mut json = base.clone();
            json["components"].as_array_mut().unwrap().push(serde_json::json!({
                "id": "extra_load", "type": "Load", "cons": [{"node": "nd2", "phs": phs}], "wiring": "wye", "y": y,
            }));
            parse_ejson(json.to_string().as_bytes())
        };

        let netw = parse_with_load(serde_json::json!(["A", "G"]), serde_json::json!([[0.0, 1e-3]])).unwrap();
        assert!(netw.element("extra_load").is_some());

        let result = parse_with_load(serde_json::json!(["A", "G"]), serde_json::json!([[0.0, 1e-3], [0.0, 1e-3]]));
        assert!(result.is_err_and(|e| e.to_string().contains("extra_load")));

        // A wye connection needs a star point.
        let result = parse_with_load(serde_json::json!(["A"]), serde_json::json!([[0.0, 1e-3]]));
        assert!(result.is_err_and(|e| e.to_string().contains("extra_load")));
    }

    // A neutral is a real node: here, the infeeder's star point is N, which a connector grounds at b1, and N runs to b2
    // in a four wire line, so an unbalanced load to N at b2 shifts b2's neutral voltage.
    #[test]
    fn test_ejson_neutral_and_ground() {
        let z: Vec<Vec<[f64; 2]>> =
            (0..4).map(|r| (0..4).map(|c| if r == c {[0.1, 0.1]} else {[0.0, 0.02]}).collect()).collect();
        let netw_json = |version: &str, con_phs: [&str; 2]| serde_json::json!({
            "ejson_version": version, "voltage_type": "lg",
            "components": [
                {"id": "b1", "type": "Node", "phs": ["A", "B", "C", "N", "G"], "v_base": 230.0},
                {"id": "b2", "type": "Node", "phs": ["A", "B", "C", "N"], "v_base": 230.0},
                {"id": "in", "type": "Infeeder", "cons": [{"node": "b1", "phs": ["A", "B", "C", "N"]}],
                 "v_setpoint": 230.0},
                {"id": "earth", "type": "Connector",
                 "cons": [{"node": "b1", "phs": [con_phs[0]]}, {"node": "b1", "phs": [con_phs[1]]}]},
                {"id": "ln", "type": "Line", "length": 1.0, "z_matrix": z,
                 "cons": [{"node": "b1", "phs": ["A", "B", "C", "N"]}, {"node": "b2", "phs": ["A", "B", "C", "N"]}]},
                {"id": "ld", "type": "Load", "wiring": "wye", "cons": [{"node": "b2", "phs": ["A", "N"]}],
                 "s": [[5000.0, 1000.0]]},
            ]
        }).to_string();

        let mut netw = parse_ejson(netw_json("2.0.0", ["N", "G"]).as_bytes()).unwrap();
        let result = crate::solve_network(&mut netw, "nodal_rect", None, None).unwrap();
        assert!(result.statuses.iter().all(|s| s.status.flags.contains(crate::SolverStatusFlags::SUCCESS)));
        let v = |b: &str, p: Phase| netw.bus(b).unwrap().borrow().node(p).unwrap().v();
        assert!(v("b1", Phase::N).norm() < 1e-9);
        assert!(v("b2", Phase::N).norm() > 1e-3); // In kV: about 3 V.

        assert!(parse_ejson(netw_json("1.0.0", ["N", "G"]).as_bytes()).is_err());
        // Connectors joining different phases aren't supported.
        assert!(parse_ejson(netw_json("2.0.0", ["A", "G"]).as_bytes()).is_err_and(|e| e.to_string().contains("earth")));
    }

    // Numbered phases are separate bus nodes: here, b1's neutral runs to b2's N1.
    #[test]
    fn test_ejson_numbered_phases() {
        let netw_json = serde_json::json!({
            "ejson_version": "2.0.0", "voltage_type": "lg",
            "components": [
                {"id": "b1", "type": "Node", "phs": ["A", "N", "G"], "v_base": 230.0},
                {"id": "b2", "type": "Node", "phs": ["A", "N", "N1"], "v_base": 230.0},
                {"id": "in", "type": "Infeeder", "cons": [{"node": "b1", "phs": ["A", "N"]}], "v_setpoint": 230.0},
                {"id": "earth", "type": "Connector",
                 "cons": [{"node": "b1", "phs": ["N"]}, {"node": "b1", "phs": ["G"]}]},
                {"id": "ln", "type": "Line", "length": 1.0,
                 "z_matrix": [[[0.1, 0.1], [0.0, 0.02]], [[0.0, 0.02], [0.1, 0.1]]],
                 "cons": [{"node": "b1", "phs": ["A", "N"]}, {"node": "b2", "phs": ["A", "N1"]}]},
                {"id": "ld", "type": "Load", "wiring": "wye", "cons": [{"node": "b2", "phs": ["A", "N1"]}],
                 "s": [[5000.0, 1000.0]]},
            ]
        }).to_string();
        let mut netw = parse_ejson(netw_json.as_bytes()).unwrap();
        let result = crate::solve_network(&mut netw, "nodal_rect", None, None).unwrap();
        assert!(result.statuses.iter().all(|s| s.status.flags.contains(crate::SolverStatusFlags::SUCCESS)));
        let v = |p: Phase| netw.bus("b2").unwrap().borrow().node(p).unwrap().v();
        assert!(v(Phase::N1).norm() > 1e-3); // In kV: about 3 V.
        assert_eq!(Phase::N1.kind(), Phase::N);
        assert_eq!(Phase::B2.va_nom(), Phase::B.va_nom());
    }
}

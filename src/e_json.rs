//! Parsing the e-JSON data network format.

use log::warn;
use sprs::vec;
use std::fs::File;
use std::io::{BufReader, Read};
use std::iter::once;
use serde::Deserialize;
use serde::de::{DeserializeSeed, Deserializer};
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

// Stores state for deserialization.
struct EJsonParser<'a> {
    ejson_phase_map: &'a HashMap<String, Phase>,
}

// TODO: much cleaning up is needed!

const V_FACTOR: f64 = 1e-3; // Convert e-JSON V to internal kV
const I_FACTOR: f64 = 1e-3; // Convert e-JSON A to internal kA
const S_FACTOR: f64 = 1e-6; // Convert e-JSON W to internal MW
const Z_FACTOR: f64 = 1.0; // Convert e-JSON Ohm to internal Ohm
const Y_FACTOR: f64 = 1.0; // Convert e-JSON S to internal S

#[derive(Deserialize)]
#[serde(untagged)]
#[allow(clippy::large_enum_variant)]
enum Component {
    Connector(ejt::Connector),
    Gen(ejt::Gen),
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

/// Parses the e-JSON file at path, using the specified e-JSON -> griphos phase map.
///
/// # Examples
///
/// ```
/// # use griphos::{parse_ejson_file, ejson_phase_map_abcng};
/// let netw = parse_ejson_file("test_data/netw-i1l1s1.json", &ejson_phase_map_abcng());
/// ```
pub fn parse_ejson_file(path: &str, ejson_phase_map: &HashMap<String, Phase>) -> serde_json::Result<Network> {
    let file = File::open(path).expect("Failed to open test file");
    let reader = BufReader::new(file);
    parse_ejson(reader, ejson_phase_map)
}

/// Parses the e-JSON file like object, using the specified e-JSON -> griphos phase map.
///
/// # Examples
///
/// ```
/// # use griphos::{parse_ejson, ejson_phase_map_abcng};
/// # use std::io::BufReader;
/// # use std::fs::File;
/// let file = File::open("test_data/netw-i1l1s1.json").expect("Failed to open test file");
/// let reader = BufReader::new(file);
/// let netw = parse_ejson(reader, &ejson_phase_map_abcng());
/// ```
pub fn parse_ejson<R: Read>(reader: R, ejson_phase_map: &HashMap<String, Phase>) -> serde_json::Result<Network> {
    let mut json_value: serde_json::Value = serde_json::from_reader(reader)?;
    fix_transformers_kludge(&mut json_value);

    let parser = EJsonParser { ejson_phase_map };
    parser.deserialize(json_value)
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

/// Returns an e-JSON to griphos phase mapping, A->A, B->B, C->C, N->N, G->N and lowercase variants.
pub fn ejson_phase_map_abcng() -> HashMap<String, Phase> {
    HashMap::from_iter(vec![
        ("A".to_string(), Phase::A),
        ("B".to_string(), Phase::B),
        ("C".to_string(), Phase::C),
        ("N".to_string(), Phase::N),
        ("G".to_string(), Phase::N),
        ("a".to_string(), Phase::A),
        ("b".to_string(), Phase::B),
        ("c".to_string(), Phase::C),
        ("n".to_string(), Phase::N),
        ("g".to_string(), Phase::N),
    ])
}

/// Returns an e-JSON to griphos phase mapping, R->A, W->B, B->C, N->N, G->N and lowercase variants.
pub fn ejson_phase_map_rwbng() -> HashMap<String, Phase> {
    HashMap::from_iter(vec![
        ("R".to_string(), Phase::A),
        ("W".to_string(), Phase::B),
        ("B".to_string(), Phase::C),
        ("N".to_string(), Phase::N),
        ("G".to_string(), Phase::N),
        ("r".to_string(), Phase::A),
        ("w".to_string(), Phase::B),
        ("b".to_string(), Phase::C),
        ("n".to_string(), Phase::N),
        ("g".to_string(), Phase::N),
    ])
}

impl<'de> DeserializeSeed<'de> for EJsonParser<'de> {
    type Value = Network;

    fn deserialize<D>(self, deserializer: D) -> Result<Self::Value, D::Error> where D: Deserializer<'de> {
        let root = Root::deserialize(deserializer)?;

        let network = convert_to_network(root, self.ejson_phase_map)
            .map_err(serde::de::Error::custom)?;

        Ok(network)
    }
}

fn convert_to_network(schema: Root, ejson_phase_map: &HashMap<String, Phase>) -> Result<Network, String> {
    let mut netw = Network::new();

    // Add an explicit ground node.
    let _ = netw.add_bus(Bus::new("G", vec![Phase::N], 1.0));

    // Make sure it's explicitly grounded.
    let _ = netw.add_element(Grounding::new(1).into_element("G", vec![nd_id!("G", Phase::N)])).unwrap();

    let vt = schema.voltage_type;
    let vt_factor = if vt == "ll" {SQRT_3_INV} else {1.0};
    let comps = &schema.components;
    for comp in comps {
        match comp {
            Component::Node(ejt::Node{
                id, lat_long: _, phs, type_: _, user_data: _, v, v_base, xy: _
            }) => {
                handle_node(&mut netw, ejson_phase_map, vt_factor, id, phs, v_base.0, v)?
            },
            Component::Infeeder(ejt::Infeeder{
                cons, i_max, id, in_service, type_, user_data, v_setpoint
            }) => {
                handle_infeeder(&mut netw, ejson_phase_map, vt_factor, id, cons, in_service, v_setpoint)?
            },
            Component::Gen(ejt::Gen{
                cons, cost, fixed_voltage, id, in_service, is_reference, p_max, p_min, q_max, q_min, type_, user_data,
                v_setpoint, wiring
            }) => {
                warn!("Unimplemented ejson {type_}. Ignoring.");
            },
            Component::Line(ejt::Line::Variant0{
                b0_chg, b_chg, cons, i_max, id, in_service, length, type_: _, user_data: _, z, z0
            }) => {
                handle_line_variant_0(
                    &mut netw, ejson_phase_map, id, cons, in_service, i_max, z, z0, b_chg, b0_chg, *length
                )?;
            },
            Component::Line(ejt::Line::Variant1{
                cons, i_max, id, in_service, length, type_, user_data, y_bus
            }) => {
                warn!("Unimplemented ejson {type_}. Ignoring.");
            },
            Component::Line(ejt::Line::Variant2{
                cons, i_max: _, id, in_service, length, type_: _, user_data: _, y_shunt_matrix, z_matrix
            }) => {
                handle_line_variant_2(
                    &mut netw, ejson_phase_map, id, cons, in_service, z_matrix, y_shunt_matrix, *length
                )?;
            },
            Component::Transformer(transformer @ ejt::Transformer::Variant0 {..}) => {
                handle_transformer(&mut netw, ejson_phase_map, transformer)?;
            },
            Component::Transformer(transformer @ ejt::Transformer::Variant1 {..}) => {
                handle_transformer(&mut netw, ejson_phase_map, transformer)?;
            },
            Component::Connector(ejt::Connector{
                cons, i_max, id, in_service, switch_state,
                type_,
                user_data,
            }) => {
                handle_connector(&mut netw, ejson_phase_map, id, cons, in_service, i_max, switch_state).unwrap();
            },
            Component::Load(ejt::Load{
                cons, i, id, s, type_: _, user_data: _, wiring, in_service, y,
            }) => {
                handle_load(&mut netw, ejson_phase_map, id, cons, wiring, in_service, y, i, s)?;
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

fn convert_phases(phs: &ejt::Phs, ejson_phase_map: &HashMap<String, Phase>) -> Vec<Phase> {
    phs.iter().map(|ph| ejson_phase_map[ph]).collect()
}

fn ensure_no_ground(phs: Vec<Phase>) -> Vec<Phase> {
    phs.into_iter().filter(|ph| !matches!(ph, Phase::N)).collect()
}

fn ensure_ground(phs: Vec<Phase>) -> Vec<Phase> {
    phs.into_iter().filter(|ph| !matches!(ph, Phase::N)).chain(once(Phase::N)).collect()
}

fn convert_in_service(in_service: &Option<ejt::InService>) -> bool {
    match in_service {
        Some(x) => x.0,
        None => true,
    }
}

fn get_nd_ids(
    // TODO: We're ignoring *any* explicit neutrals, for the time being, since they seem to cause issues that are
    // not yet fully understood.
    cons: &[ejt::Connection],
    ejson_phase_map: &HashMap<String, Phase>
) -> Vec<Vec<NodeId>> {
    let bus_ids: Vec<&String> = cons.iter().map(|x| {&x.node}).collect();
    let phs: Vec<Vec<Phase>> = cons.iter().map(|x| {convert_phases(&x.phs, ejson_phase_map)}).collect();
    bus_ids.iter().cloned().zip(phs.iter())
        .map(|(b, ps)| ps.iter()
            .cloned()
            .filter(|p| *p != Phase::N)
            .map(|p| nd_id!(b.clone(), p)).collect())
        .collect()
}

fn flatten_nd_ids(nd_ids: &[Vec<NodeId>]) -> Vec<NodeId> {
    nd_ids.iter().flatten().cloned().collect()
}

fn handle_node(
    netw: &mut Network, ejson_phase_map: &HashMap<String, Phase>, vt_factor: f64,
    id: &str, phs: &ejt::Phs, v_base: f64, maybe_v: &Option<ejt::ComplexArray>,
) -> Result<(), String> {
    let phs = convert_phases(phs, ejson_phase_map);
    let bus = netw.add_bus(Bus::new(id, phs, v_base * vt_factor * V_FACTOR))?;
    if let Some(v) = maybe_v {
        bus.borrow_mut().set_vs(convert_complexes(v.iter(), V_FACTOR).into_iter());
    }
    Ok(())
}

fn handle_infeeder(
    netw: &mut Network, ejson_phase_map: &HashMap<String, Phase>, vt_factor: f64,
    id: &str, cons: &ejt::OneConnection, in_service: &Option<ejt::InService>,
    v_setpoint: &ejt::PositiveNumber,
) -> Result<(), String> {
    let con = &cons[0];
    let bus_id: &str = &con.node;
    let phs = convert_phases(&con.phs, ejson_phase_map);
    // Construct Nodes that always have ground last.
    let mut nd_ids: Vec<NodeId> = Vec::with_capacity(phs.len() + 1);
    phs.iter().filter(|p| !matches!(p, Phase::N)).for_each(|p| nd_ids.push(nd_id!(bus_id, *p)));
    nd_ids.push(nd_id!("G".to_string(), Phase::N));
    let vmag = v_setpoint.0 * vt_factor * V_FACTOR;
    let elem = netw.add_element(Source::new_wye_slack(vmag, nd_ids.len() - 1, true).into_element(id, nd_ids, true)).unwrap();
    elem.borrow_mut().set_is_in_service(convert_in_service(in_service));
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn handle_line_variant_0(
    netw: &mut Network, ejson_phase_map: &HashMap<String, Phase>,
    id: &str, cons: &ejt::TwoConnections, in_service: &Option<ejt::InService>, i_max: &Option<ejt::IMax>,
    z: &ejt::ComplexNumber, z0: &ejt::ComplexNumber, b_chg: &Option<f64>, b0_chg: &Option<f64>, length: f64
) -> Result<(), String> {
    let nd_ids = get_nd_ids(&cons.0, ejson_phase_map);
    let [nd_ids_0, nd_ids_1] = nd_ids.as_slice() else {panic!("Expected 2 elements")};
    let n_phases = nd_ids_0.len();
    let z = length * convert_complex(z, Z_FACTOR);
    let z0= length * convert_complex(z0, Z_FACTOR);
    // b0_chg defaults to b_chg.
    let b = length * Y_FACTOR * b_chg.unwrap_or(0.0);
    let b0 = length * Y_FACTOR * b0_chg.or(*b_chg).unwrap_or(0.0);
    let (nd_ids_0, nd_ids_1) = (nd_ids_0.clone(), nd_ids_1.clone());
    let elem = if b == 0.0 && b0 == 0.0 {
        let line = Line::new_from_sym_seq(z, z0, n_phases).expect("error creating line");
        netw.add_element(line.into_element(id, nd_ids_0, nd_ids_1))
    } else {
        let line = Line::new_from_sym_seq_with_charging(z, z0, b, b0, n_phases).expect("error creating line");
        netw.add_element(line.into_element_with_ground(id, nd_ids_0, nd_ids_1, nd_id!("G", Phase::N)))
    }.expect("error adding line");
    elem.borrow_mut().set_is_in_service(convert_in_service(in_service));
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn handle_line_variant_2(
    netw: &mut Network, ejson_phase_map: &HashMap<String, Phase>,
    id: &str, cons: &ejt::TwoConnections, in_service: &Option<ejt::InService>,
    z_matrix: &ejt::ComplexMatrix, y_shunt_matrix: &Option<ejt::ComplexMatrix>, length: f64
) -> Result<(), String> {
    let phs: Vec<Vec<Phase>> = cons.0.iter().map(|con| convert_phases(&con.phs, ejson_phase_map)).collect();
    let n = phs[0].len();
    if phs[1].len() != n || phs[1].iter().zip(&phs[0]).any(|(a, b)| (*a == Phase::N) != (*b == Phase::N)) {
        return Err(format!("Line {id}: connections must have matching phases (including any neutral)"));
    }
    let is_n_by_n = |m: &ejt::ComplexMatrix| m.len() == n && m.iter().all(|row| row.len() == n);
    if !is_n_by_n(z_matrix) {
        return Err(format!("Line {id}: z_matrix must be {n} x {n}"));
    }
    if y_shunt_matrix.as_ref().is_some_and(|m| !is_n_by_n(m)) {
        return Err(format!("Line {id}: y_shunt_matrix must be {n} x {n}"));
    }
    let z = Mat::<c64>::from_fn(n, n, |r, c| length * convert_complex(&z_matrix[r][c], Z_FACTOR));
    let y = z.try_inverse().ok_or_else(|| format!("Line {id}: z_matrix is singular"))?;
    // Explicit neutrals are dropped from the line's nodes (see get_nd_ids), i.e. taken to be at ground potential, so we
    // keep only the non-neutral rows and columns of y (this is equivalent to Kron reducing z) and of y_shunt.
    let keep: Vec<usize> = (0..n).filter(|&i| phs[0][i] != Phase::N).collect();
    let keep_entries = |f: &dyn Fn(usize, usize) -> c64| -> CooMat<c64> {
        keep.iter().enumerate()
            .flat_map(|(r, &kr)| keep.iter().enumerate().map(move |(c, &kc)| ((r, c), f(kr, kc))))
            .collect()
    };
    let y_const = keep_entries(&|r, c| y[(r, c)]);
    let y_shunt = y_shunt_matrix.as_ref()
        .map(|m| keep_entries(&|r, c| length * convert_complex(&m[r][c], Y_FACTOR)));

    let nd_ids = get_nd_ids(&cons.0, ejson_phase_map);
    let (nd_ids_0, nd_ids_1) = (nd_ids[0].clone(), nd_ids[1].clone());
    let elem = if let Some(y_shunt) = y_shunt {
        let line = Line::new(keep.len(), true, y_branch_with_shunt(&y_const, &y_shunt, keep.len()));
        netw.add_element(line.into_element_with_ground(id, nd_ids_0, nd_ids_1, nd_id!("G", Phase::N)))?
    } else {
        netw.add_element(Line::new(keep.len(), false, y_const).into_element(id, nd_ids_0, nd_ids_1))?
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

fn handle_transformer(
    netw: &mut Network, ejson_phase_map: &HashMap<String, Phase>,
    transformer: &ejt::Transformer
) -> Result<(), String> {
    let (
        id, mut nd_ids, vector_group, n_winding_pairs, nom_turns_ratio, z0_p, z0_s, tap_side, tap_factor, tap_range, taps,
        user_data
    ) = match transformer {
        ejt::Transformer::Variant0 {
            id, cons, vector_group, n_winding_pairs, nom_turns_ratio, z0_p, z0_s, user_data,
            tap_side, tap_factor, tap_range, taps, ..
        } => {
            (
                id, get_nd_ids(&cons.0, ejson_phase_map), vector_group, n_winding_pairs, nom_turns_ratio, z0_p, z0_s,
                tap_side, tap_factor, tap_range, taps, user_data.as_ref().unwrap(),
            )
        },
        ejt::Transformer::Variant1 {
            id, cons, vector_group, n_winding_pairs, nom_turns_ratio, z0_p, z0_s, user_data,
            tap_side, tap_factor, tap_range, taps, ..
        } => {
            (
                id, get_nd_ids(&cons.0, ejson_phase_map), vector_group, n_winding_pairs, nom_turns_ratio, z0_p, z0_s,
                tap_side, tap_factor, tap_range, taps, user_data.as_ref().unwrap()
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

    if z0_p.is_some() || z0_s.is_some() {
        warn!("Unimplemented z0_p / z0_s for e-JSON transformer {id}. Ignoring.");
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

    // For each side of the transformer, work out whether we need to add an additional grounding bus node that is not
    // explicitly specified in the e-JSON.
    let vg_parsed = VectorGroup::from_str(vector_group)?;
    let wt0 = vg_parsed.winding_types[0];
    let wt1 = vg_parsed.winding_types[1];
    #[allow(clippy::needless_range_loop)]
    for i in 0..=1 {
        let wt = vg_parsed.winding_types[i];
        if wt == WindingType::Y && nd_ids[i].iter().all(|x| x.p != Phase::N) {
            nd_ids[i].push(nd_id!("G", Phase::N));
        }
    }

    let nd_ids: Vec<NodeId> = nd_ids[0].iter().chain(nd_ids[1].iter()).cloned().collect();

    netw.add_element(
        Transformer::new_with_vector_group(
            n_winding_pairs,
            turns,
            tx_taps,
            vec![z_p, z_s],
            vector_group
        )?.into_element(id, nd_ids)
    ).unwrap();

    Ok(())
}

fn handle_connector(
    netw: &mut Network, ejson_phase_map: &HashMap<String, Phase>,
    id: &str, cons: &ejt::TwoOrMoreConnections, in_service: &Option<ejt::InService>, i_max: &Option<ejt::IMax>,
    switch_state: &Option<ejt::ConnectorSwitchState>
) -> Result<(), String> {
    let nd_ids = get_nd_ids(&cons.0, ejson_phase_map);
    let nd_ids_flat = flatten_nd_ids(&nd_ids);
    let switch_state = if let Some(x) = switch_state {
        match x {
            ejt::ConnectorSwitchState::NoSwitch => SwitchState::NoSwitch,
            ejt::ConnectorSwitchState::Closed => SwitchState::Closed,
            ejt::ConnectorSwitchState::Open => SwitchState::Open,
        }
    } else {SwitchState::NoSwitch};
    let elem = netw.add_element(Connector::new(nd_ids_flat.len(), switch_state).into_element(id, nd_ids_flat)).unwrap();
    elem.borrow_mut().set_is_in_service(convert_in_service(in_service));
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn handle_load(
    netw: &mut Network, ejson_phase_map: &HashMap<String, Phase>,
    id: &str, cons: &ejt::OneConnection,
    wiring: &ejt::Wiring, in_service: &Option<ejt::InService>,
    y: &[ejt::ComplexNumber], i: &[ejt::ComplexNumber], s: &[ejt::ComplexNumber],
) -> Result<(), String> {
    let mut nd_ids = get_nd_ids(&cons.0, ejson_phase_map)[0].clone();
    if nd_ids.is_empty() {
        // Only connected to explicit neutrals, which are dropped (see get_nd_ids), i.e. grounded, so it would carry no
        // current.
        warn!("e-JSON load {id} is only connected to neutrals, which are treated as grounded. Ignoring.");
        return Ok(());
    }
    // Empty (absent) components are None.
    let convert = |v: &[ejt::ComplexNumber], factor| (!v.is_empty()).then(|| convert_complexes(v.iter(), factor));
    let (y, i, s) = (convert(y, Y_FACTOR), convert(i, I_FACTOR), convert(s, S_FACTOR));
    let spec = match *wiring {
        ejt::Wiring::Delta => {Load::new_delta(nd_ids.len(), y, i, s)},
        ejt::Wiring::Wye => {
            let n_terms = nd_ids.len();
            nd_ids.push(nd_id!("G", Phase::N));
            Load::new_wye(n_terms, y, i, s, true)
        },
    };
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
        // Setup: create a phase map (adjust based on your actual Phase type)
        let ejson_phase_map = ejson_phase_map_abcng();

        let mut network = parse_ejson_file("test_data/netw-i1l1s1.json", &ejson_phase_map)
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
            parse_ejson(json.to_string().as_bytes(), &ejson_phase_map_abcng())
        };
        let solve = |z_p: Option<c64>, z_s: Option<c64>| -> Vec<c64> {
            let mut netw = parse(z_p, z_s).unwrap();
            let result = crate::solve_network(&mut netw, "nodal_rect", None).unwrap();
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

    // A load that's only connected to neutrals is ignored, since they're treated as grounded, and an invalid load is a
    // parse error rather than a panic.
    #[test]
    fn test_load_errors() {
        let base: serde_json::Value =
            serde_json::from_reader(File::open("test_data/netw-i1l1s1.json").unwrap()).unwrap();
        let parse_with_load = |phs: serde_json::Value, y: serde_json::Value| {
            let mut json = base.clone();
            json["components"].as_array_mut().unwrap().push(serde_json::json!({
                "id": "extra_load", "type": "Load", "cons": [{"node": "nd2", "phs": phs}], "wiring": "wye", "y": y,
            }));
            parse_ejson(json.to_string().as_bytes(), &ejson_phase_map_abcng())
        };

        let netw = parse_with_load(serde_json::json!(["N"]), serde_json::json!([[0.0, 1e-3]])).unwrap();
        assert!(netw.element("extra_load").is_none());

        let netw = parse_with_load(serde_json::json!(["A"]), serde_json::json!([[0.0, 1e-3]])).unwrap();
        assert!(netw.element("extra_load").is_some());

        let result = parse_with_load(serde_json::json!(["A"]), serde_json::json!([[0.0, 1e-3], [0.0, 1e-3]]));
        assert!(result.is_err_and(|e| e.to_string().contains("extra_load")));
    }
}

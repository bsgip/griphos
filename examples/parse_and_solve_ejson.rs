// Parses an e-JSON network file, solves it, and prints the results.

use griphos::{SolverStatusFlags, c64, parse_ejson_file, solve_network};

fn main() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/test_data/netw-78node3ph-cyc.json");
    let mut netw = parse_ejson_file(path).unwrap();

    // Solve with the nodal_rect solver and its default parameters. The results are stored in the network.
    let result = solve_network(&mut netw, "nodal_rect", None, None).unwrap();
    assert!(result.statuses.iter().all(|s| s.status.flags.contains(SolverStatusFlags::SUCCESS)));

    // Complex values in polar form, with angles in degrees.
    let polar = |z: c64| format!("{:.4}∠{:.2}°", z.norm(), z.arg().to_degrees());

    for bus in netw.buses() {
        let bus = bus.borrow();
        let vs: Vec<String> = bus.nodes().map(|nd| format!("{}={}", nd.phase(), polar(nd.v()))).collect();
        println!("{}: {}", bus.uid(), vs.join(", "));
    }
    for elem in netw.elements() {
        let elem = elem.borrow();
        for (b, br) in elem.branches().enumerate() {
            println!("{}[{}]: v={}, i={}", elem.uid(), b, polar(br.v()), polar(br.i()));
        }
    }

    // To solve again (e.g. after changing loads), pass the solvers back in, so that they can be reused.
    let _result = solve_network(&mut netw, "nodal_rect", Some(result.solvers), None).unwrap();
}

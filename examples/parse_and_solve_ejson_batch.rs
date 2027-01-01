// Parses an e-JSON network file and solves a time series of load values in batch mode. A batch solve changes only
// constant power (S) values, and returns the results without changing the network.

use griphos::{BatchSpec, ElementSeries, Load, parse_ejson_file, solve_network};

fn main() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/test_data/netw-78node3ph-cyc.json");
    let mut netw = parse_ejson_file(path).unwrap();

    // Batch mode uses solvers from an ordinary solve. Warm starts suit time series, where steps are similar.
    let params = serde_json::json!({"warm_start": true});
    let mut solvers = solve_network(&mut netw, "nodal_rect", None, Some(&params)).unwrap().solvers;

    // Every load's constant power, in MW, scaled by these factors at each step. Each series is step by step, with the
    // values for all of the load's branches at each step.
    let factors = [0.5, 0.8, 1.0, 1.2];
    let series = netw.elements_of_type::<Load>()
        .map(|ld| {
            let ld = ld.borrow();
            let s = ld.ld_s_const().unwrap();
            let s = factors.iter().flat_map(|&f| s.iter().map(move |&s| s * f)).collect();
            ElementSeries {uid: ld.uid().to_string(), s}
        })
        .collect();

    // Output all nodes and branches (`None`), or give a list of them.
    let spec = BatchSpec {n_steps: factors.len(), series, nodes: None, branches: None};
    let result = solvers.solve_batch(&netw, &spec).unwrap();

    // The outputs are step by step: at step t, the voltage of node k is node_vs[t * nodes.len() + k], and similarly
    // for branch_vs and branch_is.
    let (n_nodes, k) = (result.nodes.len(), result.nodes.len() - 1);
    let nd = &result.nodes[k];
    for t in 0..spec.n_steps {
        let v = result.node_vs[t * n_nodes + k];
        println!("Step {t}: {} {} v = {:.4}∠{:.2}°, status {:?}", nd.b, nd.p, v.norm(), v.arg().to_degrees(),
                 result.statuses[t][0].status.flags);
    }
}

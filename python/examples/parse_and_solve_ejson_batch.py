# Parses an e-JSON network file and solves a time series of load values in batch mode. A batch solve changes only
# constant power (S) values, and returns the results as NumPy arrays without changing the network.

from pathlib import Path

import numpy as np

import griphos as gr

path = Path(__file__).parents[2] / "test_data" / "netw-78node3ph-cyc.json"
netw = gr.parse_ejson_file(str(path))

# Batch mode uses solvers from an ordinary solve. Warm starts suit time series, where steps are similar.
solvers = gr.solve_network(netw, "nodal_rect", params={"warm_start": True}).solvers

# Every load's constant power, in MW, scaled by these factors at each step: an array with a row for each step and a
# column for each of the load's branches.
factors = np.array([0.5, 0.8, 1.0, 1.2])
series = {ld.uid: np.outer(factors, ld.ld_s_const()) for ld in netw.elements_of_type(gr.Load)}

# Output all nodes and branches (the default), or give lists of them with nodes=... and branches=....
result = solvers.solve_batch(netw, len(factors), series)

# The outputs have a row for each step and a column for each node (node_vs) or branch (branch_vs, branch_is).
k = len(result.nodes) - 1
nd = result.nodes[k]
for t, v in enumerate(result.node_vs[:, k]):
    flags = gr.SolverStatusFlags(result.statuses[t][0].status.flags)
    print(f"Step {t}: {nd.b} {nd.p} v = {abs(v):.4f}∠{np.angle(v, deg=True):.2f}°, status {flags.name}")

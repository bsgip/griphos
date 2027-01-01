# Parses an e-JSON network file, solves it, and prints the results.

import cmath
import math
from pathlib import Path

import griphos as gr

path = Path(__file__).parents[2] / "test_data" / "netw-78node3ph-cyc.json"
netw = gr.parse_ejson_file(str(path))

# Solve with the nodal_rect solver and its default parameters. The results are stored in the network.
result = gr.solve_network(netw, "nodal_rect")
assert all(gr.SolverStatusFlags.SUCCESS in gr.SolverStatusFlags(s.status.flags) for s in result.statuses)


def polar(z):
    """Formats a complex value in polar form, with the angle in degrees."""
    return f"{abs(z):.4f}∠{math.degrees(cmath.phase(z)):.2f}°"


for bus in netw.buses():
    print(f"{bus.uid}: " + ", ".join(f"{ph}={polar(v)}" for ph, v in zip(bus.phases(), bus.vs())))
for elem in netw.elements():
    for b, br in enumerate(elem.branches()):
        print(f"{elem.uid}[{b}]: v={polar(br.v)}, i={polar(br.i)}")

# To solve again (e.g. after changing loads), pass the solvers back in, so that they can be reused.
result = gr.solve_network(netw, "nodal_rect", result.solvers)

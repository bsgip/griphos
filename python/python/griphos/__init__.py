"""
Python bindings for [griphos](https://github.com/bsgip/griphos), a library for modelling electricity networks and
solving power flow.

A `Network` is made up of `Bus`es, each having one node per phase, and `Element`s (`Source`, `Line`, `Transformer`,
`Load`, ...) whose terminals connect to bus nodes. Networks are usually read from e-JSON files with
`parse_ejson_file`, but can also be built in code, and are solved with `solve_network`.

```python
import griphos as gr

netw = gr.parse_ejson_file("network.json")
result = gr.solve_network(netw, "nodal_rect")
assert gr.SolverStatusFlags(result.statuses[0].status.flags) == gr.SolverStatusFlags.SUCCESS

for bus in netw.buses():
    print(bus.uid, [abs(v) for v in bus.vs()])
```

For a complete example of building, solving and inspecting a network in code, see
[`python/examples/network_tutorial.py`](https://github.com/bsgip/griphos/blob/main/python/examples/network_tutorial.py).
The underlying Rust library is documented [here](https://bsgip.github.io/griphos/griphos/).
"""

from enum import IntFlag
from . import griphos as _ext
from .griphos import *   # noqa: F403
from .griphos import SUCCESS, FAILURE, LINEAR_SOLVER_FAILURE, TIMEOUT, MAX_ITER_EXCEEDED, UNSUPPLIED
from .utils import *  # noqa: F403

class SolverStatusFlags(IntFlag):
    """Flags reported in `SolverStatusItem.flags`."""
    SUCCESS = SUCCESS
    FAILURE = FAILURE
    LINEAR_SOLVER_FAILURE = LINEAR_SOLVER_FAILURE
    TIMEOUT = TIMEOUT
    MAX_ITER_EXCEEDED = MAX_ITER_EXCEEDED
    UNSUPPLIED = UNSUPPLIED

__all__ = [name for name in dir(_ext) if not name.startswith("_")] + ["SolverStatusFlags", "parse_ejson_file"]

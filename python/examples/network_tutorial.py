# This tutorial builds a small network in code, solves it, and inspects the results. In practice networks are usually
# read from e-JSON (see `griphos.parse_ejson_file`), but building one by hand shows how buses and elements fit together.
#
# The network is: source - line - transformer - load
#
# - An 11 kV wye-connected, grounded slack source.
# - A three-wire 11 kV line.
# - An 11 kV / 400 V Dyn11 transformer.
# - An unbalanced, wye-connected, grounded constant power load.

from griphos import (
    C_ZERO, SQRT_3, Bus, Line, Load, Network, Phase, SolverStatusFlags, Source, Transformer, nd_id, solve_network,
    typical_tx_z_series,
)

ABC = [Phase.A, Phase.B, Phase.C]
ABCN = [Phase.A, Phase.B, Phase.C, Phase.N]

# Bus voltages are always line-to-ground.
V_MV = 11.0e3 / SQRT_3  # 11 kV line-to-line.
V_LV = 230.0            # 400 V line-to-line.


def nodes(bus_uid, phases):
    """The node IDs for the given phases of a bus."""
    return [nd_id(bus_uid, ph) for ph in phases]


netw = Network()

# A bus is a set of nodes, one per phase. Buses are identified by a unique ID.
netw.add_bus(Bus("src_bus", ABCN, V_MV))
netw.add_bus(Bus("tx_mv_bus", ABC, V_MV))
netw.add_bus(Bus("tx_lv_bus", ABCN, V_LV))

# Elements connect to bus nodes through their terminals. Each element type has its own constructors.

# Slack source on phases ABC, with neutral N grounded.
netw.add_element(Source.new_wye_slack("source", nodes("src_bus", ABCN), V_MV, True))

# Line from symmetrical sequence impedances: z+ = 0.4 + 0.4j, z0 = 0.9 + 1.2j ohms.
netw.add_element(
    Line.new_from_sym_seq("line", nodes("src_bus", ABC), nodes("tx_mv_bus", ABC), 0.4 + 0.4j, 0.9 + 1.2j, 3)
)

# Dyn11 transformer: terminals are the primary nodes followed by the secondary nodes (including neutral).
netw.add_element(
    Transformer.new_with_vector_group(
        "transformer",
        nodes("tx_mv_bus", ABC) + nodes("tx_lv_bus", ABCN),
        3,                                            # Number of phases.
        [11000.0, 230.0],                             # Turns on each side; only the ratio matters.
        None,                                         # No taps.
        [C_ZERO, typical_tx_z_series(500e3, 400.0)],  # Series impedance of the primary and secondary windings.
        "dyn11",
    )
)

# Load with only a constant power component (no constant impedance or current), one value per phase.
load = netw.add_element(
    Load.new_wye("load", nodes("tx_lv_bus", ABCN), None, None, [10e3 + 5e3j, 20e3 + 4e3j, 15e3 + 1e3j], True)
)

# Simple values, like `uid` and `n_buses`, are properties. Lists and other computed values are methods, which return
# copies, e.g. `netw.buses()`; change them with the corresponding `set_...` methods.
print(netw.n_buses, "buses:", [b.uid for b in netw.buses()])
print(netw.n_elements, "elements:", [e.uid for e in netw.elements()])

# Elements from the network have their specific type, so type-specific attributes are available.
print("Source voltage setpoints (V):", netw.element("source").control().vmag)
print("Transformer series impedance:", netw.element("transformer").z_series())

# Element attributes can be changed after the element has been added, e.g. the load's constant power...
load.set_ld_s_const([12e3 + 5e3j, 20e3 + 4e3j, 15e3 + 1e3j])
# ...or whether it is in service. An out of service element has no branches (current paths).
load.is_in_service = False
print("Load branches when out of service:", len(load.branches()))
load.is_in_service = True

# Solve the power flow. This updates the bus voltages and element branch voltages and currents in place.
result = solve_network(netw, "nodal_rect")
print("Solver status:", SolverStatusFlags(result.statuses[0].status.flags).name)

print("\nBus node voltages (magnitude V):")
for bus in netw.buses():
    print(f"  {bus.uid}: " + ", ".join(f"{ph}={abs(v):.1f}" for ph, v in zip(bus.phases(), bus.vs())))

print("\nLoad branches:")
for br in netw.element("load").branches():
    (nd0, nd1) = br.node_ids
    print(f"  {nd0.p}-{nd1.p}: |V| = {abs(br.v):.1f} V, |I| = {abs(br.i):.1f} A, S = {br.v * br.i.conjugate():.0f} VA")

# Elements can also be selected by type.
print("\nTransformers:", [tx.uid for tx in netw.elements_of_type(Transformer)])

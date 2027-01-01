import griphos as gr
from griphos import nd_id

from pathlib import Path
import pytest

TEST_DATA_DIR = Path(__file__).resolve().parents[2] / "test_data"

def test_complex():
    c: complex[float] = complex(1.0, 0.0)
    assert c == gr.C_ONE
    assert type(c) is type(gr.C_ONE)


def test_phase():
    pa: gr.Phase = gr.Phase.A
    pb: gr.Phase = gr.Phase.B
    assert pa != pb
    assert type(pa) is type(pb)


def test_bus():
    b = gr.Bus("my_bus", [gr.Phase.A, gr.Phase.B, gr.Phase.C], 11000.0)
    assert b.uid == "my_bus"
    assert b.phases() == [gr.Phase.A, gr.Phase.B, gr.Phase.C]
    assert b.v_base == 11000.0
    assert len(b.vs()) == 3
    assert abs(b.vs()[0] - complex(11000.0, 0.0)) < 1e-6


def test_generic_element():
    yc = [
            ((0, 0), gr.C_ONE),
            ((1, 1), gr.C_ONE),
            ((1, 1), complex(0.5, 0.25)),
    ]
    e: gr.GenericElement = gr.GenericElement(
        "my_ge",
        [
            nd_id("bus_1", gr.Phase.A),
            nd_id("bus_1", gr.Phase.B),
            nd_id("bus_1", gr.Phase.C),
        ],
        [(0, 1), (1, 2), (2, 0)],
        live_y_const=yc
    )
    assert e.y_const() == yc
    assert e.i_const() == []
    assert e.s_const() == []
    assert e.uid == "my_ge"


def test_transformer():
    taps_data: gr.TransformerTapsData = gr.TransformerTapsData(
        0, 0.01, -3, 3
    )

    tx: gr.Transformer = gr.Transformer.new_with_vector_group(
        "tx",
        [
            nd_id("bus_p", gr.Phase.A),
            nd_id("bus_p", gr.Phase.B),
            nd_id("bus_p", gr.Phase.C),
            nd_id("bus_s", gr.Phase.A),
            nd_id("bus_s", gr.Phase.B),
            nd_id("bus_s", gr.Phase.C),
            nd_id("bus_s", gr.Phase.N),
        ],
        3,
        [11000+0j, 230+0j],
        taps_data,
        [0+0j, 0+0.01j],
        "dyn11"
    )

    taps = tx.taps
    assert tx.turns_ratio(0, 1, 0) == (11000+0j)/(230+0j)
    assert tx.turns_ratio(0, 1, 1) == (11000+0j)/(230+0j)
    assert tx.turns(0, 0) == 11000+0j
    assert tx.turns(0, 1) == 11000+0j
    assert tx.turns(1, 0) == 230+0j
    assert tx.turns(1, 1) == 230+0j
    taps.set(1, 1)
    assert tx.turns(0, 0) == 11000+0j
    assert tx.turns(0, 1) == 1.01 * 11000+0j
    assert tx.turns(1, 0) == 230+0j
    assert tx.turns(1, 1) == 230+0j

    # Invalid tap settings raise ValueError, leaving the settings unchanged.
    import pytest
    for bad in (lambda: taps.set(3, 0), lambda: taps.set(0, 4), lambda: taps.set_all([0, 0]),
                lambda: taps.set_all([0, 0, 5])):
        with pytest.raises(ValueError):
            bad()
    assert taps.get_all() == [0, 1, 0]

def test_network():
    netw = gr.parse_ejson_file(f"{TEST_DATA_DIR}/netw-i3l3s3.json")
    results = gr.solve_network(netw, "nodal_rect")
    assert results.statuses[0].status.flags & gr.SUCCESS != 0
    assert results.statuses[0].status.flags & gr.FAILURE == 0


def test_add_bus_and_element():
    netw = gr.Network()
    an = [gr.Phase.A, gr.Phase.N]
    b = gr.Bus("bus", an, 230.0)
    assert netw.add_bus(b) is b
    b.set_vs([complex(200.0, 0.0), 0j])
    assert netw.bus("bus").vs() == b.vs()
    assert netw.bus("bus") == b
    assert hash(netw.bus("bus")) == hash(b)

    ld = gr.Load.new_wye("load", [nd_id("bus", p) for p in an], None, None, [gr.C_ONE], True)
    assert netw.add_element(ld) is ld
    assert isinstance(netw.element("load"), gr.Load)
    assert netw.element("load") == ld
    assert hash(netw.element("load")) == hash(ld)
    assert gr.Load.new_wye("load", [nd_id("bus", p) for p in an], None, None, [gr.C_ONE], True) != ld


def test_set_source_control():
    abcn = [gr.Phase.A, gr.Phase.B, gr.Phase.C, gr.Phase.N]
    nodes = [nd_id("bus", p) for p in abcn]
    netw = gr.Network()
    netw.add_bus(gr.Bus("bus", abcn, 230.0))
    src = netw.add_element(gr.Source.new_wye_slack("source", nodes, 230.0, True))
    netw.add_element(gr.Load.new_wye("load", nodes, None, None, [complex(1e3, 0.0)] * 3, True))

    vang = src.control().vang
    src.set_control(gr.SourceControl.SL([240.0] * 3, vang))
    assert src.control().vmag == [240.0] * 3
    assert netw.element("source").control().vmag == [240.0] * 3

    result = gr.solve_network(netw, "nodal_rect")
    assert gr.SolverStatusFlags(result.statuses[0].status.flags) == gr.SolverStatusFlags.SUCCESS
    assert all(abs(abs(v) - 240.0) < 1e-6 for v in netw.bus("bus").vs()[:3])

    try:
        src.set_control(gr.SourceControl.SL([240.0] * 2, vang))
        assert False, "expected ValueError"
    except ValueError:
        pass
    assert src.control().vmag == [240.0] * 3

    # Change individual setpoints, keeping the others.
    import pytest
    src.set_vmag([250.0] * 3)
    assert src.control().vmag == [250.0] * 3 and src.control().vang == vang
    src.set_vang([0.0, -2.0, 2.0])
    assert src.control().vang == [0.0, -2.0, 2.0] and src.control().vmag == [250.0] * 3
    with pytest.raises(ValueError):
        src.set_vmag([250.0] * 2)        # Wrong number of values.
    with pytest.raises(ValueError):
        src.set_p([1e3] * 3)             # Not a PV source.
    with pytest.raises(ValueError):
        src.set_s([1e3 + 0j] * 3)        # Not a PQ source.
    src.set_control(gr.SourceControl.PQ([1e3 + 0j] * 3))
    src.set_s([2e3 + 0j] * 3)
    assert src.control().s == [2e3 + 0j] * 3
    with pytest.raises(ValueError):
        src.set_vmag([250.0] * 3)        # A PQ source has no voltage magnitude setpoint.


def _two_bus_network(sw_state=gr.SwitchState.Closed):
    abcn = [gr.Phase.A, gr.Phase.B, gr.Phase.C, gr.Phase.N]
    netw = gr.Network()
    for b in ["b1", "b2"]:
        netw.add_bus(gr.Bus(b, abcn, 230.0))
    nodes_1 = [nd_id("b1", p) for p in abcn]
    nodes_2 = [nd_id("b2", p) for p in abcn]
    netw.add_element(gr.Source.new_wye_slack("source", nodes_1, 230.0, True))
    return netw, nodes_1, nodes_2


def test_connector_switch_state():
    netw, nodes_1, nodes_2 = _two_bus_network()
    sw = netw.add_element(gr.Connector("sw", nodes_1 + nodes_2, gr.SwitchState.Closed))
    netw.add_element(gr.Load.new_wye("load", nodes_2, None, None, [complex(1e3, 0.0)] * 3, True))
    assert sw.switch_state == gr.SwitchState.Closed and sw.is_live

    sw.switch_state = gr.SwitchState.Open
    assert netw.element("sw").switch_state == gr.SwitchState.Open
    assert not netw.element("sw").is_live
    result = gr.solve_network(netw, "nodal_rect")
    # The load's section is now unsupplied: it isn't solved, and its voltages are zero.
    flags = [gr.SolverStatusFlags(s.status.flags) for s in result.statuses]
    assert all(gr.SolverStatusFlags.SUCCESS in f for f in flags)
    assert any(gr.SolverStatusFlags.UNSUPPLIED in f for f in flags)
    assert all(v == 0 for v in netw.bus("b2").vs())

    sw.switch_state = gr.SwitchState.Closed
    assert netw.element("sw").is_live
    result = gr.solve_network(netw, "nodal_rect", result.solvers)
    assert gr.SolverStatusFlags(result.statuses[0].status.flags) == gr.SolverStatusFlags.SUCCESS
    assert all(abs(abs(v) - 230.0) < 1e-6 for v in netw.bus("b2").vs()[:3])


def test_solver_params():
    netw = gr.parse_ejson_file(f"{TEST_DATA_DIR}/netw-i3l3s3.json")
    gr.solve_network(netw, "nodal_rect")
    vs_default = netw.bus("nd2").vs()
    result = gr.solve_network(netw, "nodal_rect", params={"method": "nr", "tol": 1e-9})
    assert all(gr.SolverStatusFlags.SUCCESS in gr.SolverStatusFlags(s.status.flags) for s in result.statuses)
    assert max(abs(a - b) for a, b in zip(netw.bus("nd2").vs(), vs_default)) < 1e-6
    for bad in [{"method": "gauss"}, {"tolerance": 1e-9}, {"tol": "small"}]:
        with pytest.raises(ValueError):
            gr.solve_network(netw, "nodal_rect", params=bad)



def test_solve_batch():
    import numpy as np

    path = f"{TEST_DATA_DIR}/netw-78node3ph-cyc.json"
    params = {"warm_start": True}
    netw = gr.parse_ejson_file(path)
    solvers = gr.solve_network(netw, "nodal_rect", params=params).solvers
    nominal = {ld.uid: np.array(ld.ld_s_const()) for ld in netw.elements_of_type(gr.Load)}
    factors = np.array([1.0, 1.3, 0.6, 1.1])
    series = {uid: np.outer(factors, s) for uid, s in nominal.items()}

    batch = solvers.solve_batch(netw, len(factors), series)
    assert batch.node_vs.shape == (len(factors), len(batch.nodes))
    assert batch.branch_vs.shape == batch.branch_is.shape == (len(factors), len(batch.branches))
    assert all(gr.SolverStatusFlags.SUCCESS in gr.SolverStatusFlags(s.status.flags)
               for step in batch.statuses for s in step)

    # The same as solving each step in the usual way.
    netw_ref = gr.parse_ejson_file(path)
    solvers_ref = None
    for t, f in enumerate(factors):
        for uid, s in nominal.items():
            netw_ref.element(uid).set_ld_s_const(list(s * f))
        solvers_ref = gr.solve_network(netw_ref, "nodal_rect", solvers_ref, params=params).solvers
        for k, nd in enumerate(batch.nodes):
            bus = netw_ref.bus(nd.b)
            v = bus.vs()[bus.phases().index(nd.p)]
            assert abs(batch.node_vs[t, k] - v) <= 1e-9 * (1 + abs(v))
        for k, (e, b) in enumerate(batch.branches):
            br = netw_ref.element(e).branches()[b]
            assert abs(batch.branch_vs[t, k] - br.v) <= 1e-9 * (1 + abs(br.v))
            assert abs(batch.branch_is[t, k] - br.i) <= 1e-9 * (1 + abs(br.i))

    # Chosen outputs, flattened series given as lists, and invalid batches.
    sub = solvers.solve_batch(netw, 2, {uid: list(s[:2].ravel()) for uid, s in series.items()},
                              nodes=batch.nodes[:3], branches=[batch.branches[0]])
    assert sub.node_vs.shape == (2, 3) and sub.branch_is.shape == (2, 1)
    assert np.allclose(sub.node_vs, batch.node_vs[:2, :3])
    with pytest.raises(ValueError):
        solvers.solve_batch(netw, 3, series)
    with pytest.raises(ValueError):
        solvers.solve_batch(netw, 1, {"nope": [1j]})

    # The solvers can still be used as usual.
    result = gr.solve_network(netw, "nodal_rect", solvers, params=params)
    assert gr.SolverStatusFlags.SUCCESS in gr.SolverStatusFlags(result.statuses[0].status.flags)

def test_generic_element_setters():
    import pytest

    netw, nodes_1, nodes_2 = _two_bus_network()
    netw.add_element(gr.Line.new_from_sym_seq("line", nodes_1[:3], nodes_2[:3], 0.1 + 0.1j, 0.3 + 0.3j, 3))
    branches = [(0, 3), (1, 3), (2, 3)]
    ge = netw.add_element(gr.GenericElement("ge", nodes_2, branches, live_s_const=[(i, 1e3 + 0j) for i in range(3)],
                                            live_grounding=[3]))

    def solve_vmag():
        gr.solve_network(netw, "nodal_rect")
        return abs(netw.bus("b2").vs()[0])

    v_light = solve_vmag()
    ge.set_live_s_const([(i, 10e3 + 0j) for i in range(3)])
    assert netw.element("ge").s_const() == [(i, 10e3 + 0j) for i in range(3)]
    assert solve_vmag() < v_light

    ge.set_live_y_const([((0, 0), 0.01 + 0j)])
    ge.set_live_i_const([(1, 1.0 + 0j)])
    ge.set_live_vmag_const([])
    ge.set_live_vang_const([])
    assert ge.live_y_const() == [((0, 0), 0.01 + 0j)] and ge.live_i_const() == [(1, 1.0 + 0j)]

    # Out of range branch indices are rejected, leaving the old value.
    with pytest.raises(ValueError):
        ge.set_live_s_const([(3, 1e3 + 0j)])
    with pytest.raises(ValueError):
        ge.set_live_y_const([((0, 5), 1.0 + 0j)])
    assert ge.live_s_const() == [(i, 10e3 + 0j) for i in range(3)]
    assert ge.live_y_const() == [((0, 0), 0.01 + 0j)]


def test_live_and_effective_values():
    # The unprefixed properties give the values currently in effect, which are empty when the element isn't live; the
    # live_ (and, for loads, ld_) ones give the values that apply when it is live. This is the same for all element types.
    netw, nodes_1, _ = _two_bus_network()
    s = [1e3 + 0j] * 3
    s_sparse = [(i, v) for i, v in enumerate(s)]
    load = netw.add_element(gr.Load.new_wye("load", nodes_1, None, None, s, True))
    ge = netw.add_element(gr.GenericElement("ge", nodes_1, [(0, 3), (1, 3), (2, 3)], live_s_const=s_sparse,
                                            live_grounding=[3]))
    for elem in (load, ge):
        assert elem.s_const() == s_sparse
        elem.is_in_service = False
        assert elem.s_const() == [] and elem.grounding() == [] and elem.branch_wiring() == []
    assert load.ld_s_const() == s and load.ld_grounding() == [3]
    load.set_terminal_grounded(3, False)
    assert load.ld_grounding() == []
    load.set_terminal_grounded(3, True)
    assert load.ld_grounding() == [3]
    import pytest
    with pytest.raises(ValueError):
        load.set_terminal_grounded(4, True)
    assert ge.live_s_const() == s_sparse


def test_methods_cannot_be_assigned():
    # List values are methods, so assigning to them is an error rather than silently doing nothing.
    import pytest
    netw = gr.Network()
    bus = netw.add_bus(gr.Bus("bus", [gr.Phase.A], 230.0))
    with pytest.raises(AttributeError):
        bus.vs = [1.0]
    bus.set_vs([1.0])
    assert bus.vs() == [1.0]


def test_line_with_charging():
    import pytest

    netw, nodes_1, nodes_2 = _two_bus_network()
    gnd = nodes_1[3]
    line = netw.add_element(gr.Line.new_from_sym_seq_with_charging(
        "line", nodes_1[:3], nodes_2[:3], 0.1 + 0.3j, 0.3 + 0.9j, gnd, 0.01, 0.005, 3))
    assert line.n_terms == 7 and line.n_branches == 9

    # The charging current raises the voltage at the open end (the Ferranti effect).
    gr.solve_network(netw, "nodal_rect")
    assert all(abs(v) > 230.0 + 0.1 for v in netw.bus("b2").vs()[:3])

    # The general constructor, given the same branch admittance matrix (including the shunt branches), is equivalent.
    vs = netw.bus("b2").vs()
    netw2, nodes_1, nodes_2 = _two_bus_network()
    line2 = netw2.add_element(gr.Line("line", nodes_1[:3], nodes_2[:3], line.y_const(), gnd))
    assert line2.n_terms == 7 and line2.n_branches == 9
    gr.solve_network(netw2, "nodal_rect")
    assert all(abs(v - v2) < 1e-9 for v, v2 in zip(vs, netw2.bus("b2").vs()))

    y_series = [((i, i), 1.0 + 0j) for i in range(3)]
    assert gr.Line("l", nodes_1[:3], nodes_2[:3], y_series).n_terms == 6
    with pytest.raises(ValueError):
        gr.Line("l", nodes_1[:3], nodes_2[:3], line.y_const())  # Shunt branches, but no ground.
    with pytest.raises(ValueError):
        gr.Line("l", nodes_1[:3], nodes_2[:3], y_series + [((9, 9), 0.01j)], gnd)
    with pytest.raises(ValueError):
        gr.Line("l", nodes_1[:3], nodes_2[:2], y_series)

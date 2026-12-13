import griphos as gr
from griphos import nd_id

from pathlib import Path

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
    assert b.phases == [gr.Phase.A, gr.Phase.B, gr.Phase.C]
    assert b.v_base == 11000.0
    assert len(b.vs) == 3
    assert abs(b.vs[0] - complex(11000.0, 0.0)) < 1e-6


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
        y_const=yc
    )
    assert e.y_const == yc
    assert e.i_const == []
    assert e.s_const == []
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
    b.vs = [complex(200.0, 0.0), 0j]
    assert netw.bus("bus").vs == b.vs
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

    vang = src.control.vang
    src.control = gr.SourceControl.SL([240.0] * 3, vang)
    assert src.control.vmag == [240.0] * 3
    assert netw.element("source").control.vmag == [240.0] * 3

    result = gr.solve_network(netw, "nodal_rect")
    assert gr.SolverStatusFlags(result.statuses[0].status.flags) == gr.SolverStatusFlags.SUCCESS
    assert all(abs(abs(v) - 240.0) < 1e-6 for v in netw.bus("bus").vs[:3])

    try:
        src.control = gr.SourceControl.SL([240.0] * 2, vang)
        assert False, "expected ValueError"
    except ValueError:
        pass
    assert src.control.vmag == [240.0] * 3

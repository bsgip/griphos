#[cfg(test)]
mod tests {
    use griphos::*;

    #[test]
    fn test_network() {
        let mut netw = Network::new();
        assert!(netw.add_bus(Bus::new("bus_g", vec![Phase::N], 1.0)).is_ok());
        assert!(netw.add_bus(Bus::new("bus_1", vec![Phase::A, Phase::B, Phase::C], 1.0)).is_ok());
        assert!(netw.add_bus(Bus::new("bus_2", vec![Phase::A, Phase::B, Phase::C], 1.0)).is_ok());
        assert!(netw.add_bus(Bus::new("bus_3", vec![Phase::A], 1.0)).is_ok());

        let bpg = nd_id!("bus_g", Phase::N);
        let bp1a = nd_id!("bus_1", Phase::A);
        let bp1b = nd_id!("bus_1", Phase::B);
        let bp1c = nd_id!("bus_1", Phase::C);
        let bp2a = nd_id!("bus_2", Phase::A);
        let bp2b = nd_id!("bus_2", Phase::B);
        let bp2c = nd_id!("bus_2", Phase::C);
        let bp3a = nd_id!("bus_3", Phase::A);

        netw.add_element(Grounding::new(1).into_element("gr", vec![bpg.clone()])).unwrap();

        netw.add_element(
            Line::new_from_sym_seq(c!(1.2, 1.3), c!(1.21, 1.32), 3).unwrap()
                .into_element(
                    "ln_1abc_2abc",
                    vec![bp1a.clone(), bp1b.clone(), bp1c.clone()],
                    vec![bp2a.clone(), bp2b.clone(), bp2c.clone()]
                )).unwrap();

        netw.add_element(
            Line::new_from_sym_seq(c!(1.2, 1.3), c!(1.21, 1.32), 1).unwrap()
                .into_element(
                    "ln_2b_3a",
                    vec![bp2b.clone()],
                    vec![bp3a.clone()]
                )).unwrap();

        netw.add_element(
            Source::new_wye_slack(1.0, 3, false)
                .into_element("src_1abc", vec![bpg.clone(), bp1a.clone(), bp1b.clone(), bp1c.clone()], true)
        ).unwrap();

        println!("\nNetwork:\n{}", &Wrap(&netw));

        assert_eq!(netw.n_buses(), 4);
        assert_eq!(netw.n_elements(), 4);

        let nmod = NetworkModel::new_master(&netw).unwrap();

        println!("Network y_const:\n{}", Wrap(&nmod.y_const));
        println!("Network i_const:\n{}", Wrap(&nmod.i_const));
        println!("Network s_const:\n{}", Wrap(&nmod.s_const));
        println!("Network vmag_const:\n{}", Wrap(&nmod.vmag_const));
        println!("Network vang_const:\n{}", Wrap(&nmod.vang_const));
        println!("Network structure_graph:\n{:?}", graph_dot(&nmod.structure_graph));
    }

    fn test_solve_netw(filename: &str, solver_key: &str) {
        let mut netw = test_netw_ejson(filename);
        let solve_result = solve_network(&mut netw, solver_key, None);
        assert!(solve_result.is_ok());
        if let Ok(SolveNetworkResult {statuses, solvers: _}) = solve_result {
            println!("----------------");
            println!("Testing: {filename}");
            for status in statuses.iter() {
                println!("\n    Overall:");
                println!("        {:?}", status.status);
                for iter_status in status.iteration_statuses.iter() {
                    println!("\n    Iter:");
                    println!("        {:?}", iter_status);
                }
            }
        }
    }

    #[test]
    fn test_solve_networks() {
        test_solve_netw("netw-i1l1s1.json", "nodal_rect");
        test_solve_netw("netw-i2l2s2.json", "nodal_rect");
        test_solve_netw("netw-i3l3s3.json", "nodal_rect");
    }

    #[test]
    fn test_structure_hash() {
        let netw = test_netw_ejson("netw-i3l3s3.json");
        let hash = netw.structure_hash();
        assert_eq!(hash, test_netw_ejson("netw-i3l3s3.json").structure_hash());

        // Changing values doesn't change the structure.
        let ld = netw.element("ld2").unwrap().downcast::<Load>().unwrap();
        for s in ld.borrow_mut().ld_s_const_mut().unwrap() {
            *s *= 3.0;
        }
        assert_eq!(netw.structure_hash(), hash);

        // Taking an element out of service does.
        ld.borrow_mut().set_is_in_service(false);
        assert_ne!(netw.structure_hash(), hash);
    }

    // The structure version increases on structural changes, and only then, whatever the kind of element.
    #[test]
    fn test_structure_version() {
        let mut netw = test_netw_ejson("netw-i3l3s3.json");
        let ld = netw.element("ld2").unwrap().downcast::<Load>().unwrap();
        let ln = netw.element("ln1_2").unwrap().downcast::<Line>().unwrap();
        let src = netw.element("in1").unwrap().downcast::<Source>().unwrap();
        let (nd2a, nd2b, nd2c) = (nd_id!("nd2", Phase::A), nd_id!("nd2", Phase::B), nd_id!("nd2", Phase::C));
        let conn = Connector::new(2, SwitchState::Closed).into_element("c", vec![nd2a.clone(), nd2a]);
        let conn = netw.add_element(conn).unwrap();
        let gen_elem = GenericElement::new(2, vec![(0, 1)]).into_element("ge", vec![nd2b, nd2c]);
        let gen_elem = netw.add_element(gen_elem).unwrap();

        // Checks whether f changes the structure version, and that it does if it changes the structure hash.
        let mut check = |changes: bool, f: &dyn Fn()| {
            let (version, hash) = (netw.structure_version(), netw.structure_hash());
            f();
            assert_eq!(netw.structure_version() > version, changes);
            assert!(netw.structure_hash() == hash || netw.structure_version() > version);
        };
        check(false, &|| ld.borrow_mut().ld_s_const_mut().unwrap().iter_mut().for_each(|s| *s *= 2.0));
        check(false, &|| ld.borrow_mut().set_is_in_service(true));
        check(true, &|| ld.borrow_mut().set_is_in_service(false));
        check(true, &|| ld.borrow_mut().set_is_in_service(true));
        check(true, &|| ld.borrow_mut().set_terminal_grounded(0, true).unwrap());
        check(false, &|| ld.borrow_mut().set_terminal_grounded(0, true).unwrap());
        let y = ln.borrow().live_y_const();
        check(false, &|| ln.borrow_mut().set_live_y_const(y.iter().map(|&(ij, x)| (ij, 2.0 * x)).collect()).unwrap());
        check(true, &|| ln.borrow_mut().set_live_y_const(y[1..].to_vec()).unwrap());
        check(false, &|| src.borrow_mut().set_vmag(vec![0.25; 3]).unwrap());
        check(true, &|| src.borrow_mut().set_control(SourceControl::PQ {s: vec![C_ZERO; 3]}).unwrap());
        check(false, &|| conn.borrow_mut().set_switch_state(SwitchState::NoSwitch));
        check(true, &|| conn.borrow_mut().set_switch_state(SwitchState::Open));
        check(true, &|| gen_elem.borrow_mut().set_live_s_const(vec![(0, c!(1.0, 0.0))]).unwrap());
        check(false, &|| gen_elem.borrow_mut().set_live_s_const(vec![(0, c!(2.0, 0.0))]).unwrap());
        drop(check);

        let version = netw.structure_version();
        netw.add_bus(Bus::new("nd3", vec![Phase::A], 1.0)).unwrap();
        assert!(netw.structure_version() > version);
    }

    fn bus_vs(netw: &Network) -> Vec<c64> {
        netw.buses().flat_map(|b| b.borrow().vs().collect::<Vec<_>>()).collect()
    }

    fn scale_load(netw: &Network, uid: &str, factor: f64) {
        let ld = netw.element(uid).unwrap().downcast::<Load>().unwrap();
        for s in ld.borrow_mut().ld_s_const_mut().unwrap() {
            *s *= factor;
        }
    }

    #[test]
    fn test_reused_solvers_pick_up_new_values() {
        let mut netw = test_netw_ejson("netw-i3l3s3.json");
        let SolveNetworkResult {solvers, ..} = solve_network(&mut netw, "nodal_rect", None).unwrap();
        let vs_orig = bus_vs(&netw);

        // Twice, to check that values are picked up on every reuse, not just the first.
        let mut solvers = Some(solvers);
        for factor in [3.0, 0.5] {
            scale_load(&netw, "ld2", factor);
            let SolveNetworkResult {statuses, solvers: used} =
                solve_network(&mut netw, "nodal_rect", solvers.take()).unwrap();
            assert!(statuses.iter().all(|s| s.status.flags.contains(SolverStatusFlags::SUCCESS)));
            solvers = Some(used);
            let vs_reused = bus_vs(&netw);
            assert!(vs_reused.iter().zip(&vs_orig).any(|(a, b)| (a - b).norm() > 1e-3));

            // Should match fresh solvers on an identically modified network.
            let mut netw_fresh = test_netw_ejson("netw-i3l3s3.json");
            for ld in netw_fresh.elements_of_type::<Load>() {
                let src = netw.element(ld.borrow().uid()).unwrap().downcast::<Load>().unwrap();
                ld.borrow_mut().ld_s_const_mut().unwrap().copy_from_slice(src.borrow().ld_s_const().unwrap());
            }
            solve_network(&mut netw_fresh, "nodal_rect", None).unwrap();
            for (a, b) in vs_reused.iter().zip(&bus_vs(&netw_fresh)) {
                assert!((a - b).norm() < 1e-6, "reused {a} != fresh {b}");
            }
        }
    }

    #[test]
    fn test_solvers_reused_or_rebuilt() {
        fn ptrs(solvers: &NetworkSolvers) -> Vec<*const u8> {
            solvers.solvers().iter().map(|s| &**s as *const dyn NetworkSolver as *const u8).collect()
        }

        let mut netw = test_netw_ejson("netw-i3l3s3.json");
        let SolveNetworkResult {solvers, ..} = solve_network(&mut netw, "nodal_rect", None).unwrap();
        let hash = netw.structure_hash();
        assert_eq!(solvers.structure_hash(), hash);

        // Unchanged structure: the same solvers are reused.
        let ptrs_orig = ptrs(&solvers);
        let SolveNetworkResult {solvers, ..} = solve_network(&mut netw, "nodal_rect", Some(solvers)).unwrap();
        assert_eq!(ptrs(&solvers), ptrs_orig);

        // Changed structure: new solvers are created and the solve still succeeds.
        netw.element("ld2").unwrap().borrow_mut().set_is_in_service(false);
        let SolveNetworkResult {statuses, solvers} = solve_network(&mut netw, "nodal_rect", Some(solvers)).unwrap();
        assert!(statuses.iter().all(|s| s.status.flags.contains(SolverStatusFlags::SUCCESS)));
        let new_hash = netw.structure_hash();
        assert_ne!(new_hash, hash);
        assert_eq!(solvers.structure_hash(), new_hash);
    }

    fn bus_vs_of(netw: &Network, bus_uid: &str) -> Vec<c64> {
        netw.bus(bus_uid).unwrap().borrow().vs().collect()
    }

    #[test]
    fn test_switched_section_unsupplied() {
        // Nothing couples the phases in this network, and each phase's circuit closes through ground, so each phase is
        // its own island. Hence the checks below are per kind of island rather than on the number of islands.
        let unsupplied = SolverStatusFlags::SUCCESS | SolverStatusFlags::UNSUPPLIED;
        let count = |statuses: &[SolverStatus], flags: SolverStatusFlags| {
            statuses.iter().filter(|s| s.status.flags == flags).count()
        };

        // Closed: all islands are supplied.
        let mut netw = test_netw_switched(SwitchState::Closed);
        let SolveNetworkResult {statuses, solvers} = solve_network(&mut netw, "nodal_rect", None).unwrap();
        assert_eq!(count(&statuses, SolverStatusFlags::SUCCESS), statuses.len());
        assert!(bus_vs_of(&netw, "bus_ld")[..3].iter().all(|v| v.norm() > 0.9));

        // Open: the load's section only touches the supplied section at ground, so its islands (one per phase) are
        // unsupplied, with zero voltages and currents; the supplied islands solve as normal.
        netw.element("sw").unwrap().downcast::<Connector>().unwrap().borrow_mut().set_switch_state(SwitchState::Open);
        let SolveNetworkResult {statuses, solvers} = solve_network(&mut netw, "nodal_rect", Some(solvers)).unwrap();
        assert_eq!(count(&statuses, unsupplied), 3);
        assert_eq!(count(&statuses, SolverStatusFlags::SUCCESS), statuses.len() - 3);
        assert!(bus_vs_of(&netw, "bus_src")[..3].iter().all(|v| (v.norm() - 1.0).abs() < 1e-9));
        assert!(bus_vs_of(&netw, "bus_ld").iter().all(|&v| v == C_ZERO));
        let ld = netw.element("ld").unwrap();
        assert!(ld.borrow().branches().all(|br| br.v() == C_ZERO && br.i() == C_ZERO));

        // Reusing the solvers, with the switch still open.
        let SolveNetworkResult {statuses, ..} = solve_network(&mut netw, "nodal_rect", Some(solvers)).unwrap();
        assert_eq!(count(&statuses, unsupplied), 3);
        assert!(bus_vs_of(&netw, "bus_ld").iter().all(|&v| v == C_ZERO));
    }

    #[test]
    fn test_transformer_single_island() {
        // All the secondary windings of a Dyn11 transformer end at the grounded neutral; the transformer must still be
        // in a single, supplied island, with an energised secondary.
        let mut netw = test_netw_ejson("netw-txdyn11.json");
        let mods = NetworkModels::new(&netw);
        assert_eq!(mods.islands.len(), 1);
        let SolveNetworkResult {statuses, ..} = solve_network(&mut netw, "nodal_rect", None).unwrap();
        assert_eq!(statuses.len(), 1);
        assert_eq!(statuses[0].status.flags, SolverStatusFlags::SUCCESS);
        assert!(bus_vs_of(&netw, "node_2").iter().all(|v| v.norm() > 0.1));
    }

    #[test]
    fn test_spur_line() {
        // The end of an unloaded line isn't on a cycle, but solves fine: the line carries no current, so the end of the
        // line has the same voltages as the source.
        let mut netw = test_netw_spur();
        let SolveNetworkResult {statuses, ..} = solve_network(&mut netw, "nodal_rect", None).unwrap();
        assert_eq!(statuses.len(), 1);
        assert_eq!(statuses[0].status.flags, SolverStatusFlags::SUCCESS);
        let (v_src, v_end) = (bus_vs_of(&netw, "bus_src"), bus_vs_of(&netw, "bus_end"));
        for (a, b) in v_src[..3].iter().zip(&v_end) {
            assert!((a - b).norm() < 1e-9, "source {a} vs end of line {b}");
        }
    }
}

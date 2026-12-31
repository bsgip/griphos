use clap::Parser;

use griphos::{Load, NetworkSolvers, c64, parse_ejson_file, solve_network};

#[derive(Parser)]
struct Args {
    infile: String,
    solver: String,

    #[arg(long, default_value_t = 50)]
    iters_outer: u32,

    #[arg(long, default_value_t = 50)]
    iters_inner: u32,

    /// The solver's parameters, as JSON, e.g. '{"warm_start": true}'.
    #[arg(long, default_value = "{}")]
    params: String,

    /// Before each solve, scale every load by a smooth daily profile spread over the inner iterations (with a phase
    /// offset for each load), so that solves are like the steps of a time series rather than repeats.
    #[arg(long)]
    vary_loads: bool,
}

fn main() {
    let args = Args::parse();
    let params: serde_json::Value = serde_json::from_str(&args.params)
        .unwrap_or_else(|e| panic!("Invalid --params {}: {}", args.params, e));

    // Parse once — profiling the parser too would blur the solver-specific hotspots.
    let mut netw = parse_ejson_file(&args.infile)
        .unwrap_or_else(|e| panic!("Error parsing ejson file {}: {}", args.infile, e));

    // The loads, with their nominal components.
    type Components = (Option<Vec<c64>>, Option<Vec<c64>>, Option<Vec<c64>>);
    let loads: Vec<_> = netw.elements_of_type::<Load>().into_iter().map(|ld| {
        let nominal: Components = {
            let ld = ld.borrow();
            (ld.ld_y_const().map(<[c64]>::to_vec), ld.ld_i_const().map(<[c64]>::to_vec),
             ld.ld_s_const().map(<[c64]>::to_vec))
        };
        (ld, nominal)
    }).collect();
    let scale = |dst: Option<&mut [c64]>, src: &Option<Vec<c64>>, m: f64| {
        if let (Some(dst), Some(src)) = (dst, src) {
            dst.iter_mut().zip(src).for_each(|(d, s)| *d = s * m);
        }
    };

    for _ in 0..args.iters_outer {
        let mut solvers: Option<NetworkSolvers> = None;
        for t in 0..args.iters_inner {
            if args.vary_loads {
                let day = t as f64 / args.iters_inner as f64;
                for (k, (ld, (y, i, s))) in loads.iter().enumerate() {
                    // Between about 0.4 and 1.1, with phases spread by the golden ratio.
                    let phase = (k as f64 * 0.618_033_988_75).fract() * 0.1;
                    let m = 0.75 + 0.35 * (std::f64::consts::TAU * (day + phase)).sin();
                    let mut ld = ld.borrow_mut();
                    scale(ld.ld_y_const_mut(), y, m);
                    scale(ld.ld_i_const_mut(), i, m);
                    scale(ld.ld_s_const_mut(), s, m);
                }
            }
            let result = std::hint::black_box(solve_network(&mut netw, &args.solver, solvers, Some(&params)).unwrap());
            solvers = Some(result.solvers);
        }
    }
}

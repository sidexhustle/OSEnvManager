//! Developer tool: prints differences between Windows' fresh environment and the simulation (names and values
//! of non-sensitive variables only). Usage: simcheck [NAME...]
fn main() {
    #[cfg(windows)]
    {
        use envcore::winenv::*;
        use envsys::win::envkeys::*;
        let state = load_state(&EnvKeys::real()).unwrap();
        let fresh = fresh_environment().unwrap();
        let base = derive_base(&fresh, &state.system, &state.volatile, &state.user);
        let sim = simulate_fresh_env(&base, &state.system, &state.volatile, &state.user);
        for name in simulation_mismatches(&sim, &fresh) {
            if envcore::sensitive::is_sensitive_name(&name) {
                continue;
            }
            println!(
                "== {name}\n  fresh: {:?}\n  sim:   {:?}",
                fresh.get(&name),
                sim.get(&name)
            );
            for (scope, list) in [
                ("system", &state.system),
                ("volatile", &state.volatile),
                ("user", &state.user),
            ] {
                for v in list.iter().filter(|v| v.name.eq_ignore_ascii_case(&name)) {
                    println!("  {scope}: {:?} {:?}", v.kind, v.value);
                }
            }
        }
    }
}

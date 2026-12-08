#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Some(code) = graft_lib::git::askpass::run_askpass_shim_if_requested() {
        std::process::exit(code);
    }
    if let Some(code) = graft_lib::git::rebase::run_rebase_shim_if_requested() {
        std::process::exit(code);
    }
    graft_lib::run();
}

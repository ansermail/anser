#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--mcp")) {
        if let Err(error) = anser_lib::run_mcp(args) {
            eprintln!("Anser MCP: {error}");
            std::process::exit(1);
        }
        return;
    }
    anser_lib::run();
}

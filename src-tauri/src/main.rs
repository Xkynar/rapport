// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // `rapport --mcp`: the MCP server an AI assistant launches. No window.
    if std::env::args().any(|a| a == "--mcp") {
        return rapport_app_lib::ai::serve_stdio();
    }
    rapport_app_lib::run()
}

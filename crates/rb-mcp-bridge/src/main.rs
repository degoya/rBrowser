//! `rbrowser-mcp`, the stdio MCP bridge without CEF (RB-099-40): see the library.

fn main() {
    std::process::exit(rb_mcp_bridge::main_code());
}

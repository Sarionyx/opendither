//! `opendither-mcp`: OpenDither as an MCP server for Claude Code and other AI assistants (spec/MCP.md).
fn main() {
    if std::env::args().nth(1).is_some_and(|a| matches!(a.as_str(), "-h" | "--help" | "--version")) {
        println!("opendither-mcp {}: the OpenDither MCP server. Add it to Claude Code with\n  claude mcp add opendither -- /path/to/opendither-mcp", env!("CARGO_PKG_VERSION"));
        return;
    }
    let stdin = std::io::stdin();
    if let Err(e) = opendither::mcp::serve(stdin.lock(), std::io::stdout().lock()) {
        eprintln!("opendither-mcp: {e}");
        std::process::exit(1);
    }
}

//! Serveur MCP de Veka, sur l'entrée et la sortie standard (un message JSON par ligne).
//!
//! `cargo run -q -p veka-mcp` ; voir `crates/veka-mcp/README.md` pour le brancher à Claude.

use std::io::{BufRead, Write};

fn main() {
    let stdin = std::io::stdin();
    let mut out = std::io::stdout().lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        if let Some(reply) = veka_mcp::handle_line(&line)
            && writeln!(out, "{reply}").and_then(|_| out.flush()).is_err()
        {
            break;
        }
    }
}

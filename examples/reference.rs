//! Start a read-only fixture site for a local browser. Stop with Ctrl+C.
#[path = "../tests/support/fixture_server.rs"]
mod fixture_server;
use std::net::TcpListener;
fn main() -> std::io::Result<()> {
    let server = TcpListener::bind(("127.0.0.1", 0))?;
    println!(
        "Open http://{}/ in the browser you want to check. Stop with Ctrl+C.",
        server.local_addr()?
    );
    for stream in server.incoming() {
        if let Err(e) = fixture_server::serve(stream?, true) {
            eprintln!("Test request ended with {e}")
        }
    }
    Ok(())
}

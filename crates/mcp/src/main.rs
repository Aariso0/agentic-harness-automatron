//! The `automatron-mcp` binary: MCP over stdio, harness IPC over a socket.
//!
//! stdout is reserved for JSON-RPC. Every diagnostic goes to stderr.

use automatron_mcp::{AutomatronMcp, HarnessClient};
use rmcp::ServiceExt;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    eprintln!("[automatron-mcp] starting (stdio)");

    let client = HarnessClient::from_env();
    eprintln!(
        "[automatron-mcp] forwarding UI tools to the harness daemon at {:?}",
        client.endpoint()
    );

    let service = AutomatronMcp::new(client);
    let transport = rmcp::transport::stdio();

    service.serve(transport).await?.waiting().await?;

    eprintln!("[automatron-mcp] stopped");
    Ok(())
}

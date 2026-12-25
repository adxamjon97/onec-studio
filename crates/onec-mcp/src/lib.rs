//! onec-mcp: MCP server (stdio) that gives AI agents access to 1C configurations.
//! Design: projects/1C_Launcher/docs/adr/0002-mcp-dev-and-app-control.md.

pub mod check;
pub mod convert;
pub mod dump;
pub mod launcher;
pub mod output;
pub mod reader;
pub mod releases;
pub mod server;
pub mod workspace;

/// Serve MCP over stdin/stdout until the client disconnects. stdout belongs to the protocol.
pub async fn serve_stdio() -> anyhow::Result<()> {
    use rmcp::ServiceExt;
    let svc = server::OnecMcp::new(workspace::default_root())
        .serve(rmcp::transport::stdio())
        .await?;
    svc.waiting().await?;
    Ok(())
}

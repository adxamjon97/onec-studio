//! Standalone binary; the same server is `1studio-cli mcp`.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    onec_mcp::serve_stdio().await
}

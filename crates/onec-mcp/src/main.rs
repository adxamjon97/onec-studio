//! Standalone binary until `onec-launcher mcp` exists in apps/onec-launcher.
#[tokio::main]
async fn main() -> anyhow::Result<()> {
    onec_mcp::serve_stdio().await
}

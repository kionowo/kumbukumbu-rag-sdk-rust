#[tokio::main]
async fn main() -> kumbukumbu_rag_sdk_rust::Result<()> {
    let client = kumbukumbu_rag_sdk_rust::client()
        .base_url(std::env::var("KUMBUKUMBU_RAG_URL").unwrap_or("http://localhost:8000".into()))
        .api_key(std::env::var("KUMBUKUMBU_RAG_API_KEY").unwrap_or_default())
        .build()?;

    // Health check
    let health = client.health().health().await?;
    println!(
        "Status: {}, Version: {}, Uptime: {}s",
        health.status, health.version, health.uptime_seconds
    );

    // Liveness probe
    let live = client.health().liveness().await?;
    println!("Live: {}", live.live);

    // Readiness probe
    let ready = client.health().readiness().await?;
    println!("Ready: {}", ready.ready);
    for (check, ok) in &ready.checks {
        println!("  {check}: {ok}");
    }

    // System info
    let info = client.health().info().await?;
    println!(
        "Server: {} v{} ({}/{})",
        info.name, info.version, info.os, info.arch
    );

    // Metrics (raw Prometheus text)
    let metrics = client.health().metrics().await?;
    println!("Metrics:\n{metrics}");

    Ok(())
}

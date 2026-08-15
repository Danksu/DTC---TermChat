fn main() -> anyhow::Result<()> {
    if let Err(error) = tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "dtc=info".into()))
        .with_target(false)
        .without_time()
        .try_init()
    {
        eprintln!("Aviso: logging estruturado indisponível: {error}");
    }

    dtc::ui::run(dtc::app::App::new()?)
}

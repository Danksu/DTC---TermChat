fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "dtc=info".into()))
        .with_target(false)
        .without_time()
        .try_init()
        .ok();

    dtc::ui::run(dtc::app::App::new()?)
}

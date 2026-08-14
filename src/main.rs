mod app;
mod cache;
mod config;
mod discord;
mod markdown;
mod models;
mod parser;
mod session;
mod ui;
mod unicode;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "dtc=info".into()))
        .with_target(false)
        .without_time()
        .try_init()
        .ok();

    ui::run(app::App::new())
}

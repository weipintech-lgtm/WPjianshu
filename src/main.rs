use anyhow::Result;
use sharemouse_rs::config::AppConfig;
use sharemouse_rs::engine;
use sharemouse_rs::ui::ShareMouseApp;
use tracing_subscriber::EnvFilter;

fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let headless = std::env::args().any(|a| a == "--headless");
    let config = AppConfig::load();

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;

    let handle = runtime.block_on(engine::start_engine(config.clone()))?;

    if headless {
        tracing::info!("Running ShareMouse-RS in --headless daemon mode. Press Ctrl+C to exit.");
        runtime.block_on(async {
            std::future::pending::<()>().await;
        });
        return Ok(());
    }

    let native_options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([1040.0, 680.0])
            .with_min_inner_size([860.0, 560.0])
            .with_title("ShareMouse-RS Pro"),
        ..Default::default()
    };

    eframe::run_native(
        "ShareMouse-RS Pro",
        native_options,
        Box::new(move |cc| Ok(Box::new(ShareMouseApp::new(cc, handle, config)))),
    )
    .map_err(|e| anyhow::anyhow!("eframe error: {e}"))?;

    Ok(())
}

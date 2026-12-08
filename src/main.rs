use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

use wine_api::{AppState, app, db};

fn env_or(name: &str, default: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| default.to_string())
}

/// `wine-api healthcheck`: exit 0 when GET /health answers 200.
/// The runtime image has no curl, so the binary checks itself.
fn healthcheck(port: &str) -> ! {
    let ok = (|| -> std::io::Result<bool> {
        let mut stream = TcpStream::connect(format!("127.0.0.1:{port}"))?;
        stream.set_read_timeout(Some(Duration::from_secs(3)))?;
        stream.write_all(b"GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n")?;
        let mut response = String::new();
        stream.read_to_string(&mut response)?;
        Ok(response.starts_with("HTTP/1.0 200") || response.starts_with("HTTP/1.1 200"))
    })()
    .unwrap_or(false);
    std::process::exit(if ok { 0 } else { 1 });
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let port = env_or("PORT", "3000");
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        healthcheck(&port);
    }

    let database_url = env_or("DATABASE_URL", "sqlite://wine.db");
    let csv_path = PathBuf::from(env_or("WINE_CSV", "data/wine-ratings.csv"));

    let pool = db::connect(&database_url).await?;
    db::migrate(&pool).await?;
    let imported = db::import_csv_if_empty(&pool, &csv_path)
        .await
        .map_err(|e| format!("importing {}: {e}", csv_path.display()))?;
    if imported > 0 {
        println!("imported {imported} wines from {}", csv_path.display());
    }

    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}")).await?;
    println!("wine-api listening on http://0.0.0.0:{port}");
    axum::serve(listener, app(AppState::new(pool)))
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}

/// Ctrl-C locally, SIGTERM from Docker.
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut sigterm) = signal(SignalKind::terminate()) {
            sigterm.recv().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
}

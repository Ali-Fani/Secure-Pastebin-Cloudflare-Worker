#[tokio::main]
async fn main() {
    #[cfg(windows)]
    {
        if let Err(error) = vaultnest_lib::service::start_windows_service() {
            eprintln!("VaultNest service failed to start: {error}");
            std::process::exit(1);
        }
    }
    #[cfg(not(windows))]
    {
        if let Err(error) = vaultnest_lib::service::run_forever().await {
            eprintln!("VaultNest service stopped: {error}");
            std::process::exit(1);
        }
    }
}

use crate::backup;
use crate::store::AppStore;
use chrono::{Local, Timelike};
use std::time::Duration;

pub async fn run_forever() -> Result<(), String> {
    loop {
        if let Ok(store) = AppStore::load() {
            if is_due(&store) {
                let _ = backup::run_backup(&store).await;
            }
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

fn is_due(store: &AppStore) -> bool {
    let public = match store.public.lock() {
        Ok(value) => value.clone(),
        Err(_) => return false,
    };
    if !public.schedule_enabled {
        return false;
    }
    let parts: Vec<u32> = public
        .schedule_time
        .split(':')
        .filter_map(|value| value.parse().ok())
        .collect();
    if parts.len() != 2 || parts[0] > 23 || parts[1] > 59 {
        return false;
    }
    let now = Local::now();
    if now.hour() < parts[0] || (now.hour() == parts[0] && now.minute() < parts[1]) {
        return false;
    }
    store
        .history()
        .ok()
        .and_then(|entries| entries.into_iter().find(|entry| entry.status == "success"))
        .map(|entry| {
            entry
                .timestamp
                .starts_with(&now.format("%Y-%m-%d").to_string())
        })
        .map(|already_ran| !already_ran)
        .unwrap_or(true)
}

#[cfg(windows)]
pub fn start_windows_service() -> Result<(), windows_service::Error> {
    use windows_service::{define_windows_service, service_dispatcher};
    define_windows_service!(ffi_service_main, service_main);
    service_dispatcher::start("VaultNestService", ffi_service_main)
}

#[cfg(windows)]
fn service_main(_arguments: Vec<std::ffi::OsString>) {
    use std::sync::mpsc;
    use std::thread;
    use windows_service::service::{
        ServiceControl, ServiceControlAccept, ServiceExitCode, ServiceState, ServiceStatus,
        ServiceType,
    };
    use windows_service::service_control_handler::{self, ServiceControlHandlerResult};

    let (shutdown_tx, shutdown_rx) = mpsc::channel::<()>();
    let handler = move |control_event| -> ServiceControlHandlerResult {
        match control_event {
            ServiceControl::Stop | ServiceControl::Shutdown => {
                let _ = shutdown_tx.send(());
                ServiceControlHandlerResult::NoError
            }
            _ => ServiceControlHandlerResult::NotImplemented,
        }
    };
    let status_handle = match service_control_handler::register("VaultNestService", handler) {
        Ok(handle) => handle,
        Err(_) => return,
    };
    let running = ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: ServiceState::Running,
        controls_accepted: ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN,
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: Duration::default(),
        process_id: None,
    };
    let _ = status_handle.set_service_status(running);
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(_) => return,
    };
    runtime.block_on(async {
        let task = tokio::spawn(run_forever());
        loop {
            if shutdown_rx.try_recv().is_ok() {
                task.abort();
                break;
            }
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
    });
    let stopped = ServiceStatus {
        service_type: ServiceType::OWN_PROCESS,
        current_state: ServiceState::Stopped,
        controls_accepted: ServiceControlAccept::empty(),
        exit_code: ServiceExitCode::Win32(0),
        checkpoint: 0,
        wait_hint: Duration::default(),
        process_id: None,
    };
    let _ = status_handle.set_service_status(stopped);
    thread::yield_now();
}

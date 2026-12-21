//! Tauri IPC commands for Windows Muse multi-account switching and proxies.

use crate::modules::muse_account::{self, MuseStateView};
use crate::modules::muse_host::{self, MuseInstallStatus, MuseSwitchResult};
use crate::modules::muse_proxy::{self, MuseProxyInput, MuseProxyInspectResult};

#[tauri::command]
pub async fn muse_get_state() -> Result<MuseStateView, String> {
    tokio::task::spawn_blocking(muse_account::get_state)
        .await
        .map_err(|e| format!("读取 Muse 状态失败: {}", e))?
}

#[tauri::command]
pub async fn muse_check_status() -> Result<MuseInstallStatus, String> {
    tokio::task::spawn_blocking(muse_host::check_muse_install)
        .await
        .map_err(|e| format!("检测 Muse 状态失败: {}", e))
}

#[tauri::command]
pub async fn muse_add_account(
    name: String,
    note: String,
    proxy: MuseProxyInput,
) -> Result<MuseStateView, String> {
    tokio::task::spawn_blocking(move || {
        muse_account::add_account(name, note, proxy).map(|(_, state)| state)
    })
    .await
    .map_err(|e| format!("添加 Muse 账号失败: {}", e))?
}

#[tauri::command]
pub async fn muse_update_account(
    id: String,
    name: String,
    note: String,
    proxy: MuseProxyInput,
) -> Result<MuseStateView, String> {
    tokio::task::spawn_blocking(move || muse_account::update_account(id, name, note, proxy))
        .await
        .map_err(|e| format!("更新 Muse 账号失败: {}", e))?
}

#[tauri::command]
pub async fn muse_archive_account(id: String, archived: bool) -> Result<MuseStateView, String> {
    tokio::task::spawn_blocking(move || muse_account::set_archived(id, archived))
        .await
        .map_err(|e| format!("归档 Muse 账号失败: {}", e))?
}

#[tauri::command]
pub async fn muse_delete_account(id: String) -> Result<MuseStateView, String> {
    tokio::task::spawn_blocking(move || muse_account::delete_account(id))
        .await
        .map_err(|e| format!("删除 Muse 账号失败: {}", e))?
}

#[tauri::command]
pub async fn muse_update_settings(
    proxy: MuseProxyInput,
    quick_switch: bool,
) -> Result<MuseStateView, String> {
    tokio::task::spawn_blocking(move || muse_account::update_settings(proxy, quick_switch))
        .await
        .map_err(|e| format!("保存 Muse 设置失败: {}", e))?
}

#[tauri::command]
pub async fn muse_switch_and_launch(
    target_id: String,
    restart: bool,
) -> Result<MuseSwitchResult, String> {
    muse_host::run_muse_switch_and_launch(&target_id, restart).await
}

#[tauri::command]
pub async fn muse_focus_or_launch() -> Result<MuseSwitchResult, String> {
    let state = tokio::task::spawn_blocking(muse_account::get_state)
        .await
        .map_err(|e| format!("读取 Muse 状态失败: {}", e))??;
    muse_host::run_muse_switch_and_launch(&state.active_id, false).await
}

#[tauri::command]
pub async fn muse_stop_client() -> Result<MuseInstallStatus, String> {
    tokio::task::spawn_blocking(|| {
        muse_host::stop_muse()?;
        muse_proxy::stop_bridge();
        Ok::<MuseInstallStatus, String>(muse_host::check_muse_install())
    })
    .await
    .map_err(|e| format!("退出 Muse 失败: {}", e))?
}

#[tauri::command]
pub async fn muse_recover_transfer() -> Result<MuseStateView, String> {
    tokio::task::spawn_blocking(|| muse_account::recover_transfer_locked(muse_host::is_muse_busy))
        .await
        .map_err(|e| format!("恢复 Muse 资料失败: {}", e))?
}

#[tauri::command]
pub async fn muse_inspect_proxy(
    account_id: Option<String>,
    proxy: Option<MuseProxyInput>,
) -> Result<MuseProxyInspectResult, String> {
    let route = if let Some(input) = proxy {
        let existing_route = if let Some(ref id) = account_id {
            muse_account::get_raw_account_proxy(id).ok()
        } else {
            muse_account::get_global_proxy_route().ok()
        };
        let built = muse_proxy::build_stored_route(&input, existing_route.as_deref(), true)?;
        if built.is_empty() {
            muse_account::get_global_proxy_route()?
        } else {
            built
        }
    } else {
        muse_account::resolve_account_route(account_id.as_deref())?.1
    };
    muse_proxy::inspect_muse_proxy(&route).await
}

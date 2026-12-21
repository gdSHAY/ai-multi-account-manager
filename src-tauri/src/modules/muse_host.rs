//! Windows Microsoft Store Muse (Facebook.Muse_8xx8rvfyw5nnt) host control:
//! install detection, session-scoped process tracking, graceful stop,
//! MSIX desktop package launch with per-account proxy injection, and focus.
//! Ported from MRtianchao/MuseDock Host.cs & Launch.ps1 (MIT License).

use crate::modules::muse_account::{
    get_muse_live_dir, load_config_in_dir, get_muse_home_dir, record_launch_metadata,
    resolve_account_route, switch_profile_locked, MuseStateView, MUSE_PACKAGE_FAMILY,
};
use crate::modules::muse_proxy;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseInstallStatus {
    pub supported: bool,
    pub installed: bool,
    pub version: String,
    pub install_location: String,
    pub live_dir: String,
    pub live_dir_exists: bool,
    pub running: bool,
    pub busy: bool,
    pub bridge_active: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseSwitchResult {
    pub state: MuseStateView,
    pub status: MuseInstallStatus,
    pub message: String,
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use base64::Engine;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    use sysinfo::{ProcessesToUpdate, System};
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, TerminateProcess, WaitForSingleObject,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
    };

    #[link(name = "kernel32")]
    extern "system" {
        fn ProcessIdToSessionId(dw_process_id: u32, p_session_id: *mut u32) -> i32;
    }
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
    };

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    const LAUNCH_PS1: &str = r#"
$ErrorActionPreference = 'Stop'
$family = 'Facebook.Muse_8xx8rvfyw5nnt'
$pkg = Get-AppxPackage -Name Facebook.Muse | Where-Object PackageFamilyName -eq $family | Select-Object -First 1
if (!$pkg) { throw 'Muse package not installed' }
$exe = Join-Path $pkg.InstallLocation 'Muse.Root.exe'
if (!(Test-Path -LiteralPath $exe)) { throw 'Muse.Root.exe missing' }
if ($env:RYB_MUSE_MODE -eq 'check') {
  @{ version = [string]$pkg.Version; installLocation = [string]$pkg.InstallLocation } | ConvertTo-Json -Compress
  exit 0
}
$proxy = $env:RYB_MUSE_PROXY
if ($proxy -and $proxy -notmatch '^http://[a-zA-Z0-9.-]+:[0-9]{1,5}$') { throw 'Invalid proxy' }
$command = @"
    `$si = New-Object Diagnostics.ProcessStartInfo
    `$si.FileName = '$($exe.Replace("'","''"))'
    `$si.WorkingDirectory = '$($pkg.InstallLocation.Replace("'","''"))'
    `$si.UseShellExecute = `$false
    if ('$proxy') {
        `$si.EnvironmentVariables.Remove('NO_PROXY')
        `$si.EnvironmentVariables.Remove('ALL_PROXY')
        `$si.EnvironmentVariables['HTTP_PROXY'] = '$proxy'
        `$si.EnvironmentVariables['HTTPS_PROXY'] = '$proxy'
        `$si.EnvironmentVariables['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'] = '--proxy-server=$proxy'
    } else {
        foreach (`$k in 'HTTP_PROXY','HTTPS_PROXY','ALL_PROXY','WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS') { `$si.EnvironmentVariables.Remove(`$k) }
    }
    [Diagnostics.Process]::Start(`$si) | Out-Null
"@
$arg = '-NoProfile -NonInteractive -WindowStyle Hidden -Command "' + $command + '"'
Invoke-CommandInDesktopPackage -PackageFamilyName $family -AppId App -Command "$env:WINDIR\System32\WindowsPowerShell\v1.0\powershell.exe" -Args $arg
"#;

    fn encode_utf16_base64(script: &str) -> String {
        let mut bytes = Vec::with_capacity(script.len() * 2);
        for unit in script.encode_utf16() {
            bytes.extend_from_slice(&unit.to_le_bytes());
        }
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    fn current_session_id() -> Option<u32> {
        let mut session_id = 0u32;
        let ok = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session_id) };
        if ok != 0 {
            Some(session_id)
        } else {
            None
        }
    }

    fn process_session_id(pid: u32) -> Option<u32> {
        let mut session_id = 0u32;
        let ok = unsafe { ProcessIdToSessionId(pid, &mut session_id) };
        if ok != 0 {
            Some(session_id)
        } else {
            None
        }
    }

    pub fn is_pid_alive(pid: u32) -> bool {
        unsafe {
            let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else {
                return false;
            };
            let wait = WaitForSingleObject(handle, 0);
            let _ = windows::Win32::Foundation::CloseHandle(handle);
            wait != WAIT_OBJECT_0
        }
    }

    pub fn find_running_muse_pid() -> Option<u32> {
        let my_session = current_session_id();
        let mut sys = System::new();
        sys.refresh_processes(ProcessesToUpdate::All, true);
        for (pid, proc_) in sys.processes() {
            let name = proc_.name().to_string_lossy();
            if !name.eq_ignore_ascii_case("Muse.Root.exe")
                && !name.eq_ignore_ascii_case("Muse.Root")
            {
                continue;
            }
            let pid_u32 = pid.as_u32();
            if let Some(session) = my_session {
                if process_session_id(pid_u32) != Some(session) {
                    continue;
                }
            }
            return Some(pid_u32);
        }
        None
    }

    pub fn is_muse_running() -> bool {
        find_running_muse_pid().is_some()
    }

    pub fn is_muse_busy() -> bool {
        let my_session = current_session_id();
        let mut sys = System::new();
        sys.refresh_processes(ProcessesToUpdate::All, true);
        let family_lower = MUSE_PACKAGE_FAMILY.to_ascii_lowercase();
        for (pid, proc_) in sys.processes() {
            let name = proc_.name().to_string_lossy().to_ascii_lowercase();
            let interesting = name == "muse.root.exe"
                || name == "muse.root"
                || name == "muse.fileworker.exe"
                || name == "muse.chromehost.exe"
                || name == "msedgewebview2.exe";
            if !interesting {
                continue;
            }
            let pid_u32 = pid.as_u32();
            if let Some(session) = my_session {
                if process_session_id(pid_u32) != Some(session) {
                    continue;
                }
            }
            if name.starts_with("muse.") {
                return true;
            }
            let cmd = proc_
                .cmd()
                .iter()
                .map(|s| s.to_string_lossy().to_ascii_lowercase())
                .collect::<Vec<_>>()
                .join(" ");
            if cmd.contains(&family_lower) || cmd.contains("--webview-exe-name=muse.root.exe") {
                return true;
            }
        }
        false
    }

    struct CloseTarget {
        pid: u32,
        closed_any: bool,
    }

    unsafe extern "system" fn enum_close_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let target = &mut *(lparam.0 as *mut CloseTarget);
        let mut win_pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
        if win_pid == target.pid && IsWindowVisible(hwnd).as_bool() {
            let _ = PostMessageW(hwnd, WM_CLOSE, None, None);
            target.closed_any = true;
        }
        BOOL(1)
    }

    struct FindWindowTarget {
        pid: u32,
        found: bool,
    }

    unsafe extern "system" fn enum_find_visible_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let target = &mut *(lparam.0 as *mut FindWindowTarget);
        let mut win_pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut win_pid));
        if win_pid == target.pid && IsWindowVisible(hwnd).as_bool() {
            target.found = true;
            return BOOL(0);
        }
        BOOL(1)
    }

    fn has_visible_window(pid: u32) -> bool {
        let mut target = FindWindowTarget { pid, found: false };
        unsafe {
            let _ = EnumWindows(
                Some(enum_find_visible_proc),
                LPARAM(&mut target as *mut _ as isize),
            );
        }
        target.found
    }

    fn force_kill_muse_helper(process_name: &str) {
        let my_session = current_session_id();
        let mut sys = System::new();
        sys.refresh_processes(ProcessesToUpdate::All, true);
        for (pid, proc_) in sys.processes() {
            let name = proc_.name().to_string_lossy();
            if !name.eq_ignore_ascii_case(process_name) {
                continue;
            }
            let pid_u32 = pid.as_u32();
            if let Some(session) = my_session {
                if process_session_id(pid_u32) != Some(session) {
                    continue;
                }
            }
            let exe = proc_
                .exe()
                .map(|p| p.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            if exe.contains(r"\windowsapps\facebook.muse_") {
                unsafe {
                    if let Ok(handle) = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, pid_u32) {
                        let _ = TerminateProcess(handle, 1);
                        let _ = WaitForSingleObject(handle, 5000);
                        let _ = windows::Win32::Foundation::CloseHandle(handle);
                    }
                }
            }
        }
    }

    pub fn stop_muse() -> Result<(), String> {
        if let Some(pid) = find_running_muse_pid() {
            let mut sys = System::new();
            sys.refresh_processes(ProcessesToUpdate::All, true);
            if let Some(proc_) = sys.process(sysinfo::Pid::from_u32(pid)) {
                let exe = proc_
                    .exe()
                    .map(|p| p.to_string_lossy().to_ascii_lowercase())
                    .unwrap_or_default();
                if !exe.contains(r"\windowsapps\facebook.muse_") {
                    return Err("无法核对 Muse 进程位置。".to_string());
                }
            }
            let mut target = CloseTarget {
                pid,
                closed_any: false,
            };
            unsafe {
                let _ = EnumWindows(
                    Some(enum_close_proc),
                    LPARAM(&mut target as *mut _ as isize),
                );
                if let Ok(handle) = OpenProcess(
                    PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE | PROCESS_SYNCHRONIZE,
                    false,
                    pid,
                ) {
                    if !target.closed_any || WaitForSingleObject(handle, 2400) != WAIT_OBJECT_0 {
                        let _ = TerminateProcess(handle, 1);
                        let _ = WaitForSingleObject(handle, 5000);
                    }
                    let _ = windows::Win32::Foundation::CloseHandle(handle);
                }
            }
        }

        for i in 0..25 {
            std::thread::sleep(Duration::from_millis(350));
            if !is_muse_busy() {
                return Ok(());
            }
            if i == 3 && !is_muse_running() {
                force_kill_muse_helper("Muse.ChromeHost.exe");
            }
        }
        Err("仍有 Muse 组件占用资料。请关闭相关窗口后重试，未切换账号。".to_string())
    }

    pub fn focus_muse() -> Result<(), String> {
        Command::new("explorer.exe")
            .arg(format!(r"shell:AppsFolder\{}!App", MUSE_PACKAGE_FAMILY))
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("无法唤起 Muse: {}", e))?;
        Ok(())
    }

    fn run_launch_ps1(mode: &str, proxy_url: &str) -> Result<String, String> {
        let sys_root = std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_string());
        let ps_exe = Path::new(&sys_root)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        let encoded = encode_utf16_base64(LAUNCH_PS1);
        let ps_modules = format!(
            r"{}\System32\WindowsPowerShell\v1.0\Modules;{}\WindowsPowerShell\Modules",
            sys_root,
            std::env::var("ProgramFiles").unwrap_or_else(|_| r"C:\Program Files".to_string())
        );

        let output = Command::new(ps_exe)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-EncodedCommand",
                &encoded,
            ])
            .env("RYB_MUSE_MODE", mode)
            .env("RYB_MUSE_PROXY", proxy_url)
            .env("PSModulePath", ps_modules)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("无法调用 Windows PowerShell: {}", e))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "无法调用 Windows 商店版 Muse，请检查安装状态和 Windows PowerShell。".to_string()
            } else {
                format!("无法调用 Windows 商店版 Muse: {}", stderr)
            });
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    }

    pub fn check_muse_install() -> MuseInstallStatus {
        let live_dir = get_muse_live_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let live_dir_exists = !live_dir.is_empty() && Path::new(&live_dir).exists();
        let running = is_muse_running();
        let busy = if running { true } else { is_muse_busy() };
        let bridge_active = muse_proxy::is_bridge_active();

        match run_launch_ps1("check", "") {
            Ok(out) => {
                let parsed: serde_json::Value = serde_json::from_str(&out).unwrap_or_default();
                let version = parsed
                    .get("version")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let install_location = parsed
                    .get("installLocation")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                MuseInstallStatus {
                    supported: true,
                    installed: true,
                    version,
                    install_location,
                    live_dir,
                    live_dir_exists,
                    running,
                    busy,
                    bridge_active,
                    error: None,
                }
            }
            Err(err) => MuseInstallStatus {
                supported: true,
                installed: false,
                version: String::new(),
                install_location: String::new(),
                live_dir,
                live_dir_exists,
                running,
                busy,
                bridge_active,
                error: Some(err),
            },
        }
    }

    pub async fn launch_muse_with_route(effective_route: &str) -> Result<String, String> {
        let proxy_url = muse_proxy::start_bridge_for_route(effective_route).await?;
        if let Err(err) = tokio::task::spawn_blocking(move || run_launch_ps1("start", &proxy_url))
            .await
            .map_err(|e| format!("启动任务失败: {}", e))?
        {
            muse_proxy::stop_bridge();
            return Err(err);
        }

        for _ in 0..80 {
            tokio::time::sleep(Duration::from_millis(300)).await;
            if let Some(pid) = find_running_muse_pid() {
                if has_visible_window(pid) {
                    muse_proxy::attach_bridge_watcher(pid);
                    let ts = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0);
                    return Ok(format!("{} {}", pid, ts));
                }
            }
        }

        if let Some(pid) = find_running_muse_pid() {
            muse_proxy::attach_bridge_watcher(pid);
        } else {
            muse_proxy::stop_bridge();
        }
        Err("未检测到 Muse 主窗口。当前配置已保留，可重试启动或切回原账号。".to_string())
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    use super::*;

    pub fn is_pid_alive(_pid: u32) -> bool {
        false
    }

    pub fn is_muse_running() -> bool {
        false
    }

    pub fn is_muse_busy() -> bool {
        false
    }

    pub fn stop_muse() -> Result<(), String> {
        Err("Muse 切号功能仅支持 Windows 商店版 Muse。".to_string())
    }

    pub fn focus_muse() -> Result<(), String> {
        Err("Muse 切号功能仅支持 Windows 商店版 Muse。".to_string())
    }

    pub fn check_muse_install() -> MuseInstallStatus {
        MuseInstallStatus {
            supported: false,
            installed: false,
            version: String::new(),
            install_location: String::new(),
            live_dir: String::new(),
            live_dir_exists: false,
            running: false,
            busy: false,
            bridge_active: false,
            error: Some("Muse 切号功能仅支持 Windows 商店版 Muse。".to_string()),
        }
    }

    pub async fn launch_muse_with_route(_effective_route: &str) -> Result<String, String> {
        Err("Muse 切号功能仅支持 Windows 商店版 Muse。".to_string())
    }
}

pub use platform::{
    check_muse_install, focus_muse, is_muse_busy, is_muse_running, is_pid_alive, stop_muse,
};

pub async fn run_muse_switch_and_launch(
    target_id: &str,
    restart: bool,
) -> Result<MuseSwitchResult, String> {
    let home = get_muse_home_dir()?;
    let cfg = load_config_in_dir(&home)?;
    if cfg.pending.is_some() {
        return Err("请先恢复中断的切换。".to_string());
    }
    let active_id = cfg.active.clone();
    let target_account = cfg
        .items
        .iter()
        .find(|item| item.id == target_id && !item.archived)
        .cloned()
        .ok_or_else(|| "目标账号不可用。".to_string())?;

    if target_id == active_id && is_muse_running() && !restart {
        focus_muse()?;
        let state = crate::modules::muse_account::get_state()?;
        let status = tokio::task::spawn_blocking(check_muse_install)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(MuseSwitchResult {
            state,
            status,
            message: "已唤起 Muse。修改代理后需重启生效。".to_string(),
        });
    }

    let (_, effective_route) = resolve_account_route(Some(target_id))?;
    muse_proxy::preflight_route(&effective_route).await?;

    let status_before = tokio::task::spawn_blocking(check_muse_install)
        .await
        .map_err(|e| e.to_string())?;
    if !status_before.installed {
        return Err(status_before
            .error
            .unwrap_or_else(|| "未检测到 Microsoft Store 版 Muse。".to_string()));
    }
    if !status_before.live_dir_exists {
        return Err("找不到 Muse 的本地目录，请从开始菜单启动一次 Muse。".to_string());
    }

    tokio::task::spawn_blocking(stop_muse)
        .await
        .map_err(|e| e.to_string())??;
    muse_proxy::stop_bridge();

    if target_id != active_id {
        let target_owned = target_id.to_string();
        tokio::task::spawn_blocking(move || switch_profile_locked(&target_owned, is_muse_busy))
            .await
            .map_err(|e| e.to_string())??;
    }

    let stamp = platform::launch_muse_with_route(&effective_route).await?;
    let state = record_launch_metadata(stamp, effective_route)?;
    let status = tokio::task::spawn_blocking(check_muse_install)
        .await
        .map_err(|e| e.to_string())?;
    Ok(MuseSwitchResult {
        state,
        status,
        message: format!("已启动「{}」。若出现登录页，请在 Muse 中登录。", target_account.name),
    })
}

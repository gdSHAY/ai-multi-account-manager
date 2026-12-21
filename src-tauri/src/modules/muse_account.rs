//! Muse profile storage and crash-safe two-phase LocalState swapping.
//! Ported from MRtianchao/MuseDock Profiles.cs (MIT License).

use crate::modules::muse_proxy::{
    build_stored_route, format_route_label, to_proxy_view, MuseProxyInput, MuseProxyView,
};
use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use uuid::Uuid;

pub const MUSE_PACKAGE_FAMILY: &str = "Facebook.Muse_8xx8rvfyw5nnt";
const ACCOUNTS_FILE: &str = "accounts.json";
const PROFILES_DIR: &str = "profiles";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseAccountRecord {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub proxy: String,
    #[serde(default)]
    pub last_used_at: String,
    #[serde(default)]
    pub archived: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseTransfer {
    pub from: String,
    pub to: String,
    #[serde(default)]
    pub outgoing: Vec<String>,
    #[serde(default)]
    pub incoming: Vec<String>,
    #[serde(default)]
    pub restoring: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseConfig {
    pub items: Vec<MuseAccountRecord>,
    pub active: String,
    #[serde(default = "default_proxy_route")]
    pub proxy: String,
    #[serde(default)]
    pub quick_switch: bool,
    #[serde(default)]
    pub last_launch: String,
    #[serde(default)]
    pub last_proxy: String,
    #[serde(default)]
    pub pending: Option<MuseTransfer>,
}

fn default_proxy_route() -> String {
    "system".to_string()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseAccountView {
    pub id: String,
    pub name: String,
    pub note: String,
    pub last_used_at: String,
    pub archived: bool,
    pub is_active: bool,
    pub proxy: MuseProxyView,
    pub effective_proxy_label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseSettingsView {
    pub proxy: MuseProxyView,
    pub quick_switch: bool,
    pub last_launch: String,
    pub last_proxy_label: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseTransferView {
    pub from_id: String,
    pub from_name: String,
    pub to_id: String,
    pub to_name: String,
    pub restoring: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuseStateView {
    pub home_dir: String,
    pub live_dir: String,
    pub live_dir_exists: bool,
    pub active_id: String,
    pub accounts: Vec<MuseAccountView>,
    pub settings: MuseSettingsView,
    pub pending: Option<MuseTransferView>,
}

fn store_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

pub fn get_muse_home_dir() -> Result<PathBuf, String> {
    Ok(crate::modules::account::get_data_dir()?.join("muse"))
}

pub fn get_muse_live_dir() -> Result<PathBuf, String> {
    if let Ok(override_dir) = std::env::var("RYB_MUSE_LIVE_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    let local_app_data = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(dirs::data_local_dir)
        .ok_or_else(|| "无法定位 LocalAppData 目录。".to_string())?;
    Ok(local_app_data
        .join("Packages")
        .join(MUSE_PACKAGE_FAMILY)
        .join("LocalState"))
}

fn index_path(home: &Path) -> PathBuf {
    home.join(ACCOUNTS_FILE)
}

fn old_index_path(home: &Path) -> PathBuf {
    home.join("accounts.json.old")
}

fn profiles_root(home: &Path) -> PathBuf {
    home.join(PROFILES_DIR)
}

fn is_valid_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

fn new_id() -> String {
    Uuid::new_v4().simple().to_string()
}

fn is_safe_entry_name(name: &str) -> bool {
    if name.is_empty() || name == "." || name == ".." {
        return false;
    }
    if name.contains('/') || name.contains('\\') || name.contains('\0') {
        return false;
    }
    #[cfg(target_os = "windows")]
    if name.contains(':') {
        return false;
    }
    true
}

fn assert_plain_dir(dir: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(dir)
        .map_err(|e| format!("无法访问目录 {}: {}", dir.display(), e))?;
    if !meta.is_dir() {
        return Err(format!("路径不是目录: {}", dir.display()));
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err("不支持重定向的资料目录。".to_string());
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if meta.file_type().is_symlink() {
            return Err("不支持重定向的资料目录。".to_string());
        }
    }
    Ok(())
}

fn assert_plain_entry(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| format!("无法访问条目 {}: {}", path.display(), e))?;
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err("不支持重定向的资料文件或目录。".to_string());
        }
    }
    #[cfg(not(target_os = "windows"))]
    {
        if meta.file_type().is_symlink() {
            return Err("不支持重定向的资料文件或目录。".to_string());
        }
    }
    Ok(())
}

fn validate_config(cfg: &MuseConfig) -> Result<(), String> {
    if cfg.items.is_empty() {
        return Err("账号索引无效：账号列表为空。".to_string());
    }
    let mut seen = HashSet::new();
    for item in &cfg.items {
        if !is_valid_id(&item.id) {
            return Err("账号索引无效：存在非法账号 ID。".to_string());
        }
        let key = item.id.to_ascii_lowercase();
        if !seen.insert(key) {
            return Err("账号索引无效：存在重复账号 ID。".to_string());
        }
    }
    let active = cfg
        .items
        .iter()
        .find(|item| item.id == cfg.active)
        .ok_or_else(|| "账号索引无效：当前账号不存在。".to_string())?;
    if active.archived {
        return Err("账号索引无效：当前账号不能处于归档状态。".to_string());
    }
    if let Some(ref transfer) = cfg.pending {
        if transfer.from != cfg.active || transfer.from == transfer.to {
            return Err("切换记录无效。".to_string());
        }
        if !cfg.items.iter().any(|item| item.id == transfer.to) {
            return Err("切换记录无效：目标账号不存在。".to_string());
        }
        for name in transfer.outgoing.iter().chain(transfer.incoming.iter()) {
            if !is_safe_entry_name(name) {
                return Err("切换记录无效：存在非法文件名。".to_string());
            }
        }
    }
    Ok(())
}

pub fn load_config_in_dir(home: &Path) -> Result<MuseConfig, String> {
    if !home.exists() {
        fs::create_dir_all(home).map_err(|e| format!("创建 Muse 数据目录失败: {}", e))?;
    }
    assert_plain_dir(home)?;
    let idx = index_path(home);
    if idx.exists() {
        let raw = fs::read_to_string(&idx).map_err(|e| format!("读取 Muse 账号索引失败: {}", e))?;
        let cfg: MuseConfig =
            serde_json::from_str(&raw).map_err(|e| format!("解析 Muse 账号索引失败: {}", e))?;
        validate_config(&cfg)?;
        return Ok(cfg);
    }

    if profiles_root(home).exists() || old_index_path(home).exists() {
        return Err("缺少账号索引，已保留所有资料。请检查数据目录。".to_string());
    }

    let first = MuseAccountRecord {
        id: new_id(),
        name: "主账号".to_string(),
        note: "原有 Muse 配置".to_string(),
        proxy: String::new(),
        last_used_at: String::new(),
        archived: false,
    };
    let cfg = MuseConfig {
        active: first.id.clone(),
        items: vec![first],
        proxy: default_proxy_route(),
        quick_switch: false,
        last_launch: String::new(),
        last_proxy: String::new(),
        pending: None,
    };
    save_config_in_dir(home, &cfg)?;
    Ok(cfg)
}

pub fn save_config_in_dir(home: &Path, cfg: &MuseConfig) -> Result<(), String> {
    validate_config(cfg)?;
    if !home.exists() {
        fs::create_dir_all(home).map_err(|e| format!("创建 Muse 数据目录失败: {}", e))?;
    }
    assert_plain_dir(home)?;
    let idx = index_path(home);
    let old = old_index_path(home);
    let tmp = home.join(format!("accounts.json.{}.tmp", new_id()));
    let bytes = serde_json::to_vec_pretty(cfg)
        .map_err(|e| format!("序列化 Muse 账号索引失败: {}", e))?;
    {
        let mut f = File::create(&tmp).map_err(|e| format!("写入临时索引失败: {}", e))?;
        f.write_all(&bytes)
            .map_err(|e| format!("写入临时索引失败: {}", e))?;
        f.sync_all()
            .map_err(|e| format!("刷新临时索引失败: {}", e))?;
    }

    if idx.exists() {
        let _ = fs::remove_file(&old);
        if let Err(err) = fs::rename(&idx, &old) {
            let _ = fs::remove_file(&tmp);
            return Err(format!("备份旧索引失败: {}", err));
        }
        if let Err(err) = fs::rename(&tmp, &idx) {
            let _ = fs::rename(&old, &idx);
            let _ = fs::remove_file(&tmp);
            return Err(format!("替换账号索引失败: {}", err));
        }
    } else if let Err(err) = fs::rename(&tmp, &idx) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("保存账号索引失败: {}", err));
    }
    Ok(())
}

fn park_dir(home: &Path, id: &str) -> Result<PathBuf, String> {
    if !is_valid_id(id) {
        return Err("无效的账号编号。".to_string());
    }
    let parent = profiles_root(home);
    fs::create_dir_all(&parent).map_err(|e| format!("创建暂存根目录失败: {}", e))?;
    assert_plain_dir(&parent)?;
    let dir = parent.join(id);
    fs::create_dir_all(&dir).map_err(|e| format!("创建账号暂存目录失败: {}", e))?;
    assert_plain_dir(&dir)?;
    Ok(dir)
}

fn list_entry_names(dir: &Path) -> Result<Vec<String>, String> {
    assert_plain_dir(dir)?;
    let mut names = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| format!("读取目录 {} 失败: {}", dir.display(), e))?
    {
        let entry = entry.map_err(|e| format!("读取目录项失败: {}", e))?;
        let name = entry.file_name().to_string_lossy().to_string();
        names.push(name);
    }
    names.sort_by_key(|a| a.to_ascii_lowercase());
    Ok(names)
}

fn verify_names(dir: &Path, expected: &[String]) -> Result<(), String> {
    let actual: HashSet<String> = list_entry_names(dir)?
        .into_iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let want: HashSet<String> = expected.iter().map(|s| s.to_ascii_lowercase()).collect();
    if actual != want {
        return Err("切换期间资料目录发生变化。".to_string());
    }
    Ok(())
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), String> {
    fs::create_dir_all(dst).map_err(|e| format!("创建目录 {} 失败: {}", dst.display(), e))?;
    for entry in fs::read_dir(src).map_err(|e| format!("读取目录 {} 失败: {}", src.display(), e))?
    {
        let entry = entry.map_err(|e| format!("读取目录项失败: {}", e))?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        assert_plain_entry(&src_path)?;
        if src_path.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)
                .map_err(|e| format!("复制文件 {} 失败: {}", src_path.display(), e))?;
        }
    }
    Ok(())
}

fn is_cross_device_error(err: &std::io::Error) -> bool {
    match err.raw_os_error() {
        #[cfg(target_os = "windows")]
        Some(17) => true, // ERROR_NOT_SAME_DEVICE
        #[cfg(not(target_os = "windows"))]
        Some(18) => true, // EXDEV
        _ => false,
    }
}

fn move_entry(from: &Path, to: &Path, name: &str) -> Result<(), String> {
    if !is_safe_entry_name(name) {
        return Err("非法资料文件名。".to_string());
    }
    let src = from.join(name);
    let dst = to.join(name);
    if dst.exists() || fs::symlink_metadata(&dst).is_ok() {
        return Err("发现重复文件，已暂停切换，未覆盖任何文件。".to_string());
    }
    assert_plain_entry(&src)?;
    match fs::rename(&src, &dst) {
        Ok(()) => Ok(()),
        Err(err) if is_cross_device_error(&err) => {
            if src.is_dir() {
                copy_dir_recursive(&src, &dst)?;
                fs::remove_dir_all(&src)
                    .map_err(|e| format!("清理源目录 {} 失败: {}", src.display(), e))?;
            } else {
                fs::copy(&src, &dst)
                    .map_err(|e| format!("复制文件 {} 失败: {}", src.display(), e))?;
                fs::remove_file(&src)
                    .map_err(|e| format!("清理源文件 {} 失败: {}", src.display(), e))?;
            }
            Ok(())
        }
        Err(err) => Err(format!("移动资料失败 ({}): {}", name, err)),
    }
}

fn undo_entries<F>(
    src: &Path,
    dst: &Path,
    names: &[String],
    step: &mut F,
) -> Result<(), String>
where
    F: FnMut() -> Result<(), String>,
{
    for name in names {
        let a = src.join(name);
        let b = dst.join(name);
        if fs::symlink_metadata(&a).is_ok() {
            move_entry(src, dst, name)?;
            step()?;
        } else if fs::symlink_metadata(&b).is_err() {
            return Err("恢复时发现资料缺失，已停止操作。".to_string());
        }
    }
    Ok(())
}

fn recover_transfer_inner<F, G>(
    home: &Path,
    live: &Path,
    is_busy: &mut F,
    step: &mut G,
) -> Result<MuseConfig, String>
where
    F: FnMut() -> bool,
    G: FnMut() -> Result<(), String>,
{
    let mut cfg = load_config_in_dir(home)?;
    let Some(mut transfer) = cfg.pending.clone() else {
        return Ok(cfg);
    };
    if is_busy() {
        return Err("Muse 或其组件仍在运行，请完全退出后重试。".to_string());
    }
    assert_plain_dir(live)?;
    let src = park_dir(home, &transfer.from)?;
    let dst = park_dir(home, &transfer.to)?;
    if transfer.restoring {
        undo_entries(live, &dst, &transfer.incoming, step)?;
        verify_names(live, &[])?;
        verify_names(&dst, &transfer.incoming)?;
        transfer.restoring = false;
        cfg.pending = Some(transfer.clone());
        save_config_in_dir(home, &cfg)?;
    }
    undo_entries(&src, live, &transfer.outgoing, step)?;
    verify_names(live, &transfer.outgoing)?;
    verify_names(&src, &[])?;
    cfg.pending = None;
    save_config_in_dir(home, &cfg)?;
    Ok(cfg)
}

pub fn recover_transfer_in_dirs<F, G>(
    home: &Path,
    live: &Path,
    mut is_busy: F,
    mut step: G,
) -> Result<MuseConfig, String>
where
    F: FnMut() -> bool,
    G: FnMut() -> Result<(), String>,
{
    recover_transfer_inner(home, live, &mut is_busy, &mut step)
}

pub fn switch_profile_in_dirs<F, G>(
    home: &Path,
    live: &Path,
    target_id: &str,
    mut is_busy: F,
    mut step: G,
) -> Result<MuseConfig, String>
where
    F: FnMut() -> bool,
    G: FnMut() -> Result<(), String>,
{
    let mut cfg = load_config_in_dir(home)?;
    if cfg.pending.is_some() {
        return Err("请先恢复上次未完成的切换。".to_string());
    }
    if target_id == cfg.active {
        return Ok(cfg);
    }
    if !cfg.items.iter().any(|item| item.id == target_id && !item.archived) {
        return Err("目标账号不可用。".to_string());
    }
    if is_busy() {
        return Err("Muse 或其组件仍在运行，请完全退出后重试。".to_string());
    }
    assert_plain_dir(live)?;
    let src = park_dir(home, &cfg.active)?;
    let dst = park_dir(home, target_id)?;
    verify_names(&src, &[])?;

    let outgoing = list_entry_names(live)?;
    let incoming = list_entry_names(&dst)?;
    let mut transfer = MuseTransfer {
        from: cfg.active.clone(),
        to: target_id.to_string(),
        outgoing,
        incoming,
        restoring: false,
    };
    cfg.pending = Some(transfer.clone());
    save_config_in_dir(home, &cfg)?;

    let attempt = (|| -> Result<(), String> {
        for name in &transfer.outgoing {
            move_entry(live, &src, name)?;
            step()?;
        }
        verify_names(live, &[])?;
        if is_busy() {
            return Err("Muse 或其组件仍在运行，请完全退出后重试。".to_string());
        }
        transfer.restoring = true;
        cfg.pending = Some(transfer.clone());
        save_config_in_dir(home, &cfg)?;

        for name in &transfer.incoming {
            move_entry(&dst, live, name)?;
            step()?;
        }
        verify_names(live, &transfer.incoming)?;
        verify_names(&dst, &[])?;
        if is_busy() {
            return Err("Muse 或其组件仍在运行，请完全退出后重试。".to_string());
        }
        cfg.active = target_id.to_string();
        cfg.pending = None;
        cfg.last_launch.clear();
        cfg.last_proxy.clear();
        save_config_in_dir(home, &cfg)?;
        Ok(())
    })();

    if let Err(err) = attempt {
        let mut noop = || Ok(());
        match recover_transfer_inner(home, live, &mut is_busy, &mut noop) {
            Ok(_) => return Err(format!("切换未完成，已还原原账号。\n{}", err)),
            Err(recovery_err) => {
                return Err(format!(
                    "切换暂停。请勿启动 Muse，请先恢复资料。\n{}",
                    recovery_err
                ))
            }
        }
    }
    Ok(cfg)
}

pub fn effective_route(cfg: &MuseConfig, account: &MuseAccountRecord) -> String {
    if account.proxy.trim().is_empty() {
        cfg.proxy.clone()
    } else {
        account.proxy.clone()
    }
}

pub fn build_state_view(home: &Path, live: &Path, cfg: &MuseConfig) -> MuseStateView {
    let accounts = cfg
        .items
        .iter()
        .map(|item| {
            let eff = effective_route(cfg, item);
            MuseAccountView {
                id: item.id.clone(),
                name: item.name.clone(),
                note: item.note.clone(),
                last_used_at: item.last_used_at.clone(),
                archived: item.archived,
                is_active: item.id == cfg.active,
                proxy: to_proxy_view(&item.proxy),
                effective_proxy_label: format_route_label(&eff),
            }
        })
        .collect();

    let name_of = |id: &str| {
        cfg.items
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.name.clone())
            .unwrap_or_else(|| id.to_string())
    };
    let pending = cfg.pending.as_ref().map(|t| MuseTransferView {
        from_id: t.from.clone(),
        from_name: name_of(&t.from),
        to_id: t.to.clone(),
        to_name: name_of(&t.to),
        restoring: t.restoring,
    });

    MuseStateView {
        home_dir: home.display().to_string(),
        live_dir: live.display().to_string(),
        live_dir_exists: live.exists(),
        active_id: cfg.active.clone(),
        accounts,
        settings: MuseSettingsView {
            proxy: to_proxy_view(&cfg.proxy),
            quick_switch: cfg.quick_switch,
            last_launch: cfg.last_launch.clone(),
            last_proxy_label: if cfg.last_proxy.is_empty() {
                String::new()
            } else {
                format_route_label(&cfg.last_proxy)
            },
        },
        pending,
    }
}

pub fn get_state() -> Result<MuseStateView, String> {
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let home = get_muse_home_dir()?;
    let live = get_muse_live_dir()?;
    let cfg = load_config_in_dir(&home)?;
    Ok(build_state_view(&home, &live, &cfg))
}

/// Fast, non-blocking read for system tray menu rebuilds (never runs PowerShell).
pub fn read_tray_snapshot() -> Option<(String, usize)> {
    let home = get_muse_home_dir().ok()?;
    if !index_path(&home).exists() {
        return None;
    }
    let cfg = load_config_in_dir(&home).ok()?;
    let active_name = cfg
        .items
        .iter()
        .find(|item| item.id == cfg.active)
        .map(|item| item.name.clone())
        .unwrap_or_else(|| "主账号".to_string());
    let active_count = cfg.items.iter().filter(|item| !item.archived).count();
    Some((active_name, active_count))
}

pub fn add_account(
    name: String,
    note: String,
    proxy: MuseProxyInput,
) -> Result<(MuseAccountRecord, MuseStateView), String> {
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return Err("请输入账号别名。".to_string());
    }
    if trimmed_name.chars().count() > 40 {
        return Err("账号别名最多 40 个字符。".to_string());
    }
    let stored_proxy = build_stored_route(&proxy, None, true)?;
    let home = get_muse_home_dir()?;
    let live = get_muse_live_dir()?;
    let mut cfg = load_config_in_dir(&home)?;
    let record = MuseAccountRecord {
        id: new_id(),
        name: trimmed_name.to_string(),
        note: note.trim().chars().take(200).collect(),
        proxy: stored_proxy,
        last_used_at: String::new(),
        archived: false,
    };
    cfg.items.push(record.clone());
    save_config_in_dir(&home, &cfg)?;
    Ok((record, build_state_view(&home, &live, &cfg)))
}

pub fn update_account(
    id: String,
    name: String,
    note: String,
    proxy: MuseProxyInput,
) -> Result<MuseStateView, String> {
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return Err("请输入账号别名。".to_string());
    }
    let home = get_muse_home_dir()?;
    let live = get_muse_live_dir()?;
    let mut cfg = load_config_in_dir(&home)?;
    let existing_proxy = cfg
        .items
        .iter()
        .find(|item| item.id == id)
        .map(|item| item.proxy.clone())
        .ok_or_else(|| "找不到该 Muse 账号。".to_string())?;
    let stored_proxy = build_stored_route(&proxy, Some(&existing_proxy), true)?;
    if let Some(item) = cfg.items.iter_mut().find(|item| item.id == id) {
        item.name = trimmed_name.chars().take(40).collect();
        item.note = note.trim().chars().take(200).collect();
        item.proxy = stored_proxy;
    }
    save_config_in_dir(&home, &cfg)?;
    Ok(build_state_view(&home, &live, &cfg))
}

pub fn set_archived(id: String, archived: bool) -> Result<MuseStateView, String> {
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let home = get_muse_home_dir()?;
    let live = get_muse_live_dir()?;
    let mut cfg = load_config_in_dir(&home)?;
    if archived && id == cfg.active {
        return Err("不能归档当前正在使用的账号，请先切换到其他账号。".to_string());
    }
    if cfg.pending.is_some() {
        return Err("存在未完成的切换记录，请先恢复资料。".to_string());
    }
    let item = cfg
        .items
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| "找不到该 Muse 账号。".to_string())?;
    item.archived = archived;
    save_config_in_dir(&home, &cfg)?;
    Ok(build_state_view(&home, &live, &cfg))
}

pub fn delete_account(id: String) -> Result<MuseStateView, String> {
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let home = get_muse_home_dir()?;
    let live = get_muse_live_dir()?;
    let mut cfg = load_config_in_dir(&home)?;
    if cfg.pending.is_some() {
        return Err("存在未完成的切换记录，请先恢复资料。".to_string());
    }
    if id == cfg.active {
        return Err("不能删除当前正在使用的账号，请先切换到其他账号。".to_string());
    }
    let before = cfg.items.len();
    cfg.items.retain(|item| item.id != id);
    if cfg.items.len() == before {
        return Err("找不到该 Muse 账号。".to_string());
    }
    save_config_in_dir(&home, &cfg)?;
    let parked = profiles_root(&home).join(&id);
    if parked.exists() {
        let _ = fs::remove_dir_all(&parked);
    }
    Ok(build_state_view(&home, &live, &cfg))
}

pub fn update_settings(proxy: MuseProxyInput, quick_switch: bool) -> Result<MuseStateView, String> {
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let home = get_muse_home_dir()?;
    let live = get_muse_live_dir()?;
    let mut cfg = load_config_in_dir(&home)?;
    cfg.proxy = build_stored_route(&proxy, Some(&cfg.proxy), false)?;
    cfg.quick_switch = quick_switch;
    save_config_in_dir(&home, &cfg)?;
    Ok(build_state_view(&home, &live, &cfg))
}

pub fn get_global_proxy_route() -> Result<String, String> {
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let home = get_muse_home_dir()?;
    let cfg = load_config_in_dir(&home)?;
    Ok(cfg.proxy)
}

pub fn get_raw_account_proxy(id: &str) -> Result<String, String> {
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let home = get_muse_home_dir()?;
    let cfg = load_config_in_dir(&home)?;
    let item = cfg
        .items
        .iter()
        .find(|item| item.id == id)
        .ok_or_else(|| "找不到该 Muse 账号。".to_string())?;
    Ok(item.proxy.clone())
}

pub fn resolve_account_route(id: Option<&str>) -> Result<(String, String), String> {
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let home = get_muse_home_dir()?;
    let cfg = load_config_in_dir(&home)?;
    let target_id = id.unwrap_or(&cfg.active);
    let item = cfg
        .items
        .iter()
        .find(|item| item.id == target_id)
        .ok_or_else(|| "找不到该 Muse 账号。".to_string())?;
    Ok((item.id.clone(), effective_route(&cfg, item)))
}

pub fn switch_profile_locked<F>(target_id: &str, is_busy: F) -> Result<(), String>
where
    F: FnMut() -> bool,
{
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let home = get_muse_home_dir()?;
    let live = get_muse_live_dir()?;
    let _ = switch_profile_in_dirs(&home, &live, target_id, is_busy, || Ok(()))?;
    Ok(())
}

pub fn recover_transfer_locked<F>(is_busy: F) -> Result<MuseStateView, String>
where
    F: FnMut() -> bool,
{
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let home = get_muse_home_dir()?;
    let live = get_muse_live_dir()?;
    let cfg = recover_transfer_in_dirs(&home, &live, is_busy, || Ok(()))?;
    Ok(build_state_view(&home, &live, &cfg))
}

pub fn record_launch_metadata(stamp: String, effective_route_val: String) -> Result<MuseStateView, String> {
    let _guard = store_lock().lock().unwrap_or_else(|e| e.into_inner());
    let home = get_muse_home_dir()?;
    let live = get_muse_live_dir()?;
    let mut cfg = load_config_in_dir(&home)?;
    cfg.last_launch = stamp;
    cfg.last_proxy = effective_route_val;
    let now_str = Local::now().format("%Y-%m-%d %H:%M").to_string();
    let active_id = cfg.active.clone();
    if let Some(item) = cfg.items.iter_mut().find(|item| item.id == active_id) {
        item.last_used_at = now_str;
    }
    save_config_in_dir(&home, &cfg)?;
    Ok(build_state_view(&home, &live, &cfg))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_sandbox() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home");
        let live = dir.path().join("LocalState");
        fs::create_dir_all(&live).unwrap();
        (dir, home, live)
    }

    fn populate(live: &Path, tag: &str) {
        fs::write(live.join("state.txt"), tag).unwrap();
        fs::create_dir_all(live.join("WebView2")).unwrap();
        fs::write(live.join("WebView2").join("inner.txt"), tag).unwrap();
    }

    fn is_state(live: &Path, tag: &str) -> bool {
        fs::read_to_string(live.join("state.txt")).ok().as_deref() == Some(tag)
            && fs::read_to_string(live.join("WebView2").join("inner.txt"))
                .ok()
                .as_deref()
                == Some(tag)
    }

    #[test]
    fn profile_round_trip_and_nested_isolation() {
        let (_dir, home, live) = temp_sandbox();
        let mut cfg = load_config_in_dir(&home).unwrap();
        assert_eq!(cfg.proxy, "system");
        let first_id = cfg.active.clone();
        let second_id = new_id();
        cfg.items.push(MuseAccountRecord {
            id: second_id.clone(),
            name: "小号".to_string(),
            note: "独立配置".to_string(),
            proxy: "system".to_string(),
            last_used_at: String::new(),
            archived: false,
        });
        save_config_in_dir(&home, &cfg).unwrap();

        populate(&live, "A");
        fs::create_dir_all(live.join("auth").join("muse.auth.tokens")).unwrap();
        fs::write(live.join("auth").join("muse.auth.tokens").join("dummy"), "tokA").unwrap();

        switch_profile_in_dirs(&home, &live, &second_id, || false, || Ok(())).unwrap();
        assert!(list_entry_names(&live).unwrap().is_empty());

        populate(&live, "B");
        fs::create_dir_all(live.join("auth").join("muse.auth.tokens")).unwrap();
        fs::write(live.join("auth").join("muse.auth.tokens").join("dummy"), "tokB").unwrap();

        switch_profile_in_dirs(&home, &live, &first_id, || false, || Ok(())).unwrap();
        assert!(is_state(&live, "A"));
        assert_eq!(
            fs::read_to_string(live.join("auth").join("muse.auth.tokens").join("dummy")).unwrap(),
            "tokA"
        );

        switch_profile_in_dirs(&home, &live, &second_id, || false, || Ok(())).unwrap();
        assert!(is_state(&live, "B"));
        assert_eq!(
            fs::read_to_string(live.join("auth").join("muse.auth.tokens").join("dummy")).unwrap(),
            "tokB"
        );
    }

    #[test]
    fn busy_guard_blocks_switch() {
        let (_dir, home, live) = temp_sandbox();
        let mut cfg = load_config_in_dir(&home).unwrap();
        let first_id = cfg.active.clone();
        let second_id = new_id();
        cfg.items.push(MuseAccountRecord {
            id: second_id.clone(),
            name: "B".to_string(),
            note: String::new(),
            proxy: String::new(),
            last_used_at: String::new(),
            archived: false,
        });
        save_config_in_dir(&home, &cfg).unwrap();
        populate(&live, "A");
        assert!(switch_profile_in_dirs(&home, &live, &second_id, || true, || Ok(())).is_err());
        let after = load_config_in_dir(&home).unwrap();
        assert_eq!(after.active, first_id);
        assert!(after.pending.is_none());
        assert!(is_state(&live, "A"));
    }

    #[test]
    fn fault_injection_rolls_back_all_phases() {
        let (_dir, home, live) = temp_sandbox();
        let mut cfg = load_config_in_dir(&home).unwrap();
        let first_id = cfg.active.clone();
        let second_id = new_id();
        cfg.items.push(MuseAccountRecord {
            id: second_id.clone(),
            name: "B".to_string(),
            note: String::new(),
            proxy: String::new(),
            last_used_at: String::new(),
            archived: false,
        });
        save_config_in_dir(&home, &cfg).unwrap();
        populate(&live, "A");
        let dst = park_dir(&home, &second_id).unwrap();
        populate(&dst, "B");

        for fail_at in 1..=4 {
            let mut count = 0;
            let res = switch_profile_in_dirs(&home, &live, &second_id, || false, || {
                count += 1;
                if count == fail_at {
                    Err("simulated fault".to_string())
                } else {
                    Ok(())
                }
            });
            assert!(res.is_err(), "expected failure at phase {fail_at}");
            let after = load_config_in_dir(&home).unwrap();
            assert_eq!(after.active, first_id);
            assert!(after.pending.is_none());
            assert!(is_state(&live, "A"), "live must be restored after phase {fail_at}");
            assert!(is_state(&dst, "B"), "target must stay intact after phase {fail_at}");
        }
    }

    #[test]
    fn recovery_after_abrupt_crash_during_restore() {
        let (_dir, home, live) = temp_sandbox();
        let mut cfg = load_config_in_dir(&home).unwrap();
        let first_id = cfg.active.clone();
        let second_id = new_id();
        cfg.items.push(MuseAccountRecord {
            id: second_id.clone(),
            name: "B".to_string(),
            note: String::new(),
            proxy: String::new(),
            last_used_at: String::new(),
            archived: false,
        });
        populate(&live, "A");
        let src = park_dir(&home, &first_id).unwrap();
        let dst = park_dir(&home, &second_id).unwrap();
        populate(&dst, "B");

        // Simulate crash mid-restore: state.txt moved to src, WebView2 swapped
        fs::rename(live.join("state.txt"), src.join("state.txt")).unwrap();
        fs::rename(live.join("WebView2"), src.join("WebView2")).unwrap();
        fs::rename(dst.join("WebView2"), live.join("WebView2")).unwrap();

        cfg.pending = Some(MuseTransfer {
            from: first_id.clone(),
            to: second_id.clone(),
            outgoing: vec!["state.txt".to_string(), "WebView2".to_string()],
            incoming: vec!["state.txt".to_string(), "WebView2".to_string()],
            restoring: true,
        });
        save_config_in_dir(&home, &cfg).unwrap();

        let recovered = recover_transfer_in_dirs(&home, &live, || false, || Ok(())).unwrap();
        assert!(recovered.pending.is_none());
        assert_eq!(recovered.active, first_id);
        assert!(is_state(&live, "A"));
        assert!(is_state(&dst, "B"));
    }
}

import { Button } from 'glisse';
import { useCallback, useEffect, useMemo, useState } from 'react';
import {
  Archive,
  ArchiveRestore,
  CheckCircle2,
  Edit3,
  Globe2,
  Play,
  Plus,
  RefreshCw,
  RotateCw,
  Search,
  Settings,
  ShieldAlert,
  Square,
  Trash2,
  X,
} from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { MuseIcon } from '../components/icons/MuseIcon';
import { inspectMuseProxy } from '../services/museService';
import { useMuseAccountStore } from '../stores/useMuseAccountStore';
import type {
  MuseAccountView,
  MuseProxyInput,
  MuseProxyInspectResult,
  MuseProxyMode,
  MuseProxyView,
} from '../types/muse';
import './MuseAccountsPage.css';

interface ProbeEntry {
  loading: boolean;
  result?: MuseProxyInspectResult;
  error?: string;
}

const DEFAULT_PROXY_INPUT: MuseProxyInput = {
  mode: 'default',
  address: '',
  username: '',
  password: '',
  preserveExistingAuth: true,
};

function proxyInputFromView(view: MuseProxyView, fallbackMode: MuseProxyMode): MuseProxyInput {
  return {
    mode: view.mode || fallbackMode,
    address: view.address || (view.mode === 'http' ? 'http://127.0.0.1:7897' : ''),
    username: view.username || '',
    password: '',
    preserveExistingAuth: view.hasAuth,
  };
}

function ProxyConfigEditor({
  value,
  onChange,
  allowDefault,
  defaultLabel,
  accountId,
}: {
  value: MuseProxyInput;
  onChange: (next: MuseProxyInput) => void;
  allowDefault: boolean;
  defaultLabel: string;
  accountId?: string;
}) {
  const [testing, setTesting] = useState(false);
  const [probeMsg, setProbeMsg] = useState<{ kind: 'ok' | 'error'; text: string } | null>(null);

  const modes: Array<{ key: MuseProxyMode; label: string }> = allowDefault
    ? [
        { key: 'default', label: '默认' },
        { key: 'system', label: '系统' },
        { key: 'http', label: 'HTTP' },
        { key: 'socks5', label: 'SOCKS5' },
      ]
    : [
        { key: 'system', label: '系统' },
        { key: 'http', label: 'HTTP' },
        { key: 'socks5', label: 'SOCKS5' },
      ];

  const handleTest = async () => {
    setTesting(true);
    setProbeMsg(null);
    try {
      const res = await inspectMuseProxy({ accountId, proxy: value });
      const cc = res.countryCode ? ` (${res.countryCode})` : '';
      setProbeMsg({
        kind: 'ok',
        text: `出口 IP ${res.ip}${cc} · ${res.latencyMs} ms · ${res.routeLabel}`,
      });
    } catch (err) {
      setProbeMsg({
        kind: 'error',
        text: err instanceof Error ? err.message : String(err),
      });
    } finally {
      setTesting(false);
    }
  };

  return (
    <div className="muse-field">
      <label>{allowDefault ? '此账号的代理' : '全局默认代理'}</label>
      <div className="muse-proxy-modes">
        {modes.map((m) => (
          <Button
            key={m.key}
            type="button"
            size="sm"
            variant={value.mode === m.key ? 'filled' : 'glass'}
            onClick={() => {
              setProbeMsg(null);
              const nextAddress =
                m.key === 'http'
                  ? value.mode === 'http'
                    ? value.address
                    : 'http://127.0.0.1:7897'
                  : m.key === 'socks5'
                    ? value.mode === 'socks5'
                      ? value.address
                      : ''
                    : '';
              onChange({
                ...value,
                mode: m.key,
                address: nextAddress,
                username: m.key === 'socks5' ? value.username : '',
                password: '',
                preserveExistingAuth: m.key === 'socks5' ? value.preserveExistingAuth : false,
              });
            }}
          >
            {m.label}
          </Button>
        ))}
      </div>

      {(value.mode === 'http' || value.mode === 'socks5') && (
        <>
          <input
            type="text"
            value={value.address}
            placeholder={
              value.mode === 'socks5'
                ? 'proxy.example.com:1080'
                : 'http://127.0.0.1:7897'
            }
            onChange={(e) => {
              const addr = e.target.value;
              setProbeMsg(null);
              onChange({
                ...value,
                address: addr,
                ...(value.mode === 'socks5' && addr !== value.address
                  ? { username: '', password: '', preserveExistingAuth: false }
                  : {}),
              });
            }}
          />
        </>
      )}

      {value.mode === 'socks5' && (
        <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 8 }}>
          <input
            type="text"
            value={value.username}
            placeholder="SOCKS5 用户名（免认证留空）"
            onChange={(e) => {
              setProbeMsg(null);
              onChange({ ...value, username: e.target.value, preserveExistingAuth: false });
            }}
          />
          <input
            type="password"
            value={value.password}
            placeholder={
              value.preserveExistingAuth
                ? '已保存密码（留空保持不变）'
                : '密码（Windows DPAPI 加密）'
            }
            onChange={(e) => {
              setProbeMsg(null);
              onChange({ ...value, password: e.target.value });
            }}
          />
        </div>
      )}

      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8, marginTop: 4 }}>
        <span className="muse-proxy-hint">
          {value.mode === 'default'
            ? `跟随默认 · ${defaultLabel}`
            : value.mode === 'system'
              ? '跟随 Windows 系统网络设置'
              : value.mode === 'socks5'
                ? '凭据通过当前 Windows 用户 DPAPI 加密保存，启动时自动开启本机回环转发。'
                : 'HTTP 代理不支持账号密码。'}
        </span>
        <Button type="button" size="sm" loading={testing} onClick={() => void handleTest()}>
          检测出口
        </Button>
      </div>

      {probeMsg && (
        <div className={`muse-probe-result${probeMsg.kind === 'error' ? ' error' : ''}`}>
          <span>{probeMsg.text}</span>
        </div>
      )}
    </div>
  );
}

export function MuseAccountsPage() {
  const { t } = useTranslation();
  const {
    state,
    status,
    loading,
    busy,
    error,
    message,
    fetchState,
    refreshStatus,
    addAccount,
    updateAccount,
    archiveAccount,
    deleteAccount,
    updateSettings,
    switchAndLaunch,
    stopClient,
    recoverTransfer,
    clearFeedback,
  } = useMuseAccountStore();

  const [search, setSearch] = useState('');
  const [tab, setTab] = useState<'active' | 'archived'>('active');
  const [probes, setProbes] = useState<Record<string, ProbeEntry>>({});

  // Add / Edit Account Modal
  const [editorOpen, setEditorOpen] = useState(false);
  const [editing, setEditing] = useState<MuseAccountView | null>(null);
  const [draftName, setDraftName] = useState('');
  const [draftNote, setDraftNote] = useState('');
  const [draftProxy, setDraftProxy] = useState<MuseProxyInput>(DEFAULT_PROXY_INPUT);
  const [formError, setFormError] = useState<string | null>(null);

  // Settings Modal
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [settingsProxy, setSettingsProxy] = useState<MuseProxyInput>({
    mode: 'system',
    address: '',
    username: '',
    password: '',
    preserveExistingAuth: false,
  });
  const [settingsQuickSwitch, setSettingsQuickSwitch] = useState(false);
  const [settingsError, setSettingsError] = useState<string | null>(null);

  // Switch Confirmation
  const [confirmTarget, setConfirmTarget] = useState<{ account: MuseAccountView; restart: boolean } | null>(null);
  // Delete Confirmation (for archived accounts)
  const [confirmDelete, setConfirmDelete] = useState<MuseAccountView | null>(null);

  useEffect(() => {
    void fetchState();
    void refreshStatus();
  }, [fetchState, refreshStatus]);

  const filteredAccounts = useMemo(() => {
    if (!state) return [];
    const q = search.trim().toLowerCase();
    return state.accounts.filter((a) => {
      if (tab === 'archived' ? !a.archived : a.archived) return false;
      if (!q) return true;
      return a.name.toLowerCase().includes(q) || a.note.toLowerCase().includes(q);
    });
  }, [state, tab, search]);

  const activeCount = useMemo(
    () => state?.accounts.filter((a) => !a.archived).length ?? 0,
    [state],
  );
  const archivedCount = useMemo(
    () => state?.accounts.filter((a) => a.archived).length ?? 0,
    [state],
  );

  const openAdd = () => {
    setEditing(null);
    setDraftName('');
    setDraftNote('');
    setDraftProxy({ ...DEFAULT_PROXY_INPUT });
    setFormError(null);
    setEditorOpen(true);
  };

  const openEdit = (account: MuseAccountView) => {
    setEditing(account);
    setDraftName(account.name);
    setDraftNote(account.note);
    setDraftProxy(proxyInputFromView(account.proxy, 'default'));
    setFormError(null);
    setEditorOpen(true);
  };

  const openSettings = () => {
    if (!state) return;
    setSettingsProxy(proxyInputFromView(state.settings.proxy, 'system'));
    setSettingsQuickSwitch(state.settings.quickSwitch);
    setSettingsError(null);
    setSettingsOpen(true);
  };

  const handleSaveAccount = async (switchAfter: boolean) => {
    setFormError(null);
    if (!draftName.trim()) {
      setFormError('请输入账号别名。');
      return;
    }
    try {
      if (editing) {
        await updateAccount(editing.id, draftName, draftNote, draftProxy);
        setEditorOpen(false);
      } else {
        const nextState = await addAccount(draftName, draftNote, draftProxy);
        setEditorOpen(false);
        if (switchAfter) {
          const created = nextState.accounts[nextState.accounts.length - 1];
          if (created) {
            await switchAndLaunch(created.id, false);
          }
        }
      }
    } catch (err) {
      setFormError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleSaveSettings = async () => {
    setSettingsError(null);
    try {
      await updateSettings(settingsProxy, settingsQuickSwitch);
      setSettingsOpen(false);
    } catch (err) {
      setSettingsError(err instanceof Error ? err.message : String(err));
    }
  };

  const runProbe = useCallback(async (accountId: string) => {
    setProbes((prev) => ({ ...prev, [accountId]: { loading: true } }));
    try {
      const result = await inspectMuseProxy({ accountId });
      setProbes((prev) => ({ ...prev, [accountId]: { loading: false, result } }));
    } catch (err) {
      setProbes((prev) => ({
        ...prev,
        [accountId]: { loading: false, error: err instanceof Error ? err.message : String(err) },
      }));
    }
  }, []);

  const requestSwitch = (account: MuseAccountView, restart = false) => {
    const isSame = account.isActive && !restart;
    if (isSame || state?.settings.quickSwitch) {
      void switchAndLaunch(account.id, restart).catch(() => {});
      return;
    }
    setConfirmTarget({ account, restart });
  };

  return (
    <main className="main-content fade-in muse-page">
      <div className="muse-header">
        <div className="muse-title-group">
          <MuseIcon size={36} />
          <div>
            <h1>{t('nav.muse', 'Muse')}</h1>
            <p className="muse-subtitle">
              Windows 商店版 Muse 多账号资料隔离切换 · 独立 HTTP / SOCKS5 代理 · 出口 IP 检测（参考 MuseDock 实现）
            </p>
          </div>
        </div>
        <div className="muse-header-actions">
          <Button
            type="button"
            variant="filled"
            size="md"
            icon={<Plus size={15} />}
            disabled={busy || Boolean(state?.pending)}
            onClick={openAdd}
          >
            添加账号
          </Button>
          <Button
            type="button"
            size="md"
            icon={<Settings size={15} />}
            disabled={busy || !state}
            onClick={openSettings}
          >
            代理与设置
          </Button>
          {status?.running && (
            <Button
              type="button"
              destructive
              size="md"
              icon={<Square size={14} />}
              disabled={busy}
              onClick={() => void stopClient()}
            >
              退出 Muse
            </Button>
          )}
          <Button
            type="button"
            size="md"
            icon={<RefreshCw size={15} className={loading ? 'loading-spinner' : undefined} />}
            disabled={busy || loading}
            onClick={() => {
              void fetchState();
              void refreshStatus();
            }}
            aria-label="刷新"
          />
        </div>
      </div>

      {/* Status strip */}
      <div className="muse-status-strip">
        <div className="card muse-status-tile">
          <span className="muse-status-label">客户端状态</span>
          <span className="muse-status-value">
            <span className={`muse-dot ${status?.installed ? 'ok' : 'warn'}`} />
            {status
              ? status.installed
                ? `已安装${status.version ? ` v${status.version}` : ''}`
                : status.supported
                  ? '未检测到 Muse'
                  : '仅支持 Windows'
              : '检测中...'}
          </span>
        </div>
        <div className="card muse-status-tile">
          <span className="muse-status-label">运行状态</span>
          <span className="muse-status-value">
            <span className={`muse-dot ${status?.running ? 'ok' : ''}`} />
            {status?.running ? '运行中' : status?.busy ? '组件占用中' : '未运行'}
          </span>
        </div>
        <div className="card muse-status-tile">
          <span className="muse-status-label">全局默认代理</span>
          <span className="muse-status-value">
            <Globe2 size={15} />
            {state?.settings.proxy.label ?? '跟随系统'}
          </span>
        </div>
        <div className="card muse-status-tile">
          <span className="muse-status-label">SOCKS5 本机转发</span>
          <span className="muse-status-value">
            <span className={`muse-dot ${status?.bridgeActive ? 'ok' : ''}`} />
            {status?.bridgeActive ? '转发中（随 Muse 退出释放）' : '空闲'}
          </span>
        </div>
      </div>

      {/* Crash-safe recovery banner */}
      {state?.pending && (
        <div className="muse-banner warn" role="alert">
          <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
            <ShieldAlert size={18} />
            <span>
              检测到上次未完成的切换（{state.pending.fromName} → {state.pending.toName}
              {state.pending.restoring ? ' · 恢复阶段' : ''}）。请先完全退出 Muse，再点击恢复资料。
            </span>
          </div>
          <Button
            type="button"
            variant="filled"
            size="sm"
            loading={busy}
            onClick={() => void recoverTransfer()}
          >
            恢复资料
          </Button>
        </div>
      )}

      {/* Feedback banners */}
      {error && (
        <div className="muse-banner error" role="alert">
          <span>{error}</span>
          <button type="button" className="action-message-close" onClick={clearFeedback} aria-label="关闭">
            <X size={14} />
          </button>
        </div>
      )}
      {message && !error && (
        <div className="muse-banner info" role="status">
          <span>{message}</span>
          <button type="button" className="action-message-close" onClick={clearFeedback} aria-label="关闭">
            <X size={14} />
          </button>
        </div>
      )}

      {/* Toolbar */}
      <div className="toolbar muse-toolbar">
        <div className="filter-tabs">
          <button
            type="button"
            className={`filter-tab${tab === 'active' ? ' active' : ''}`}
            onClick={() => setTab('active')}
          >
            账号 ({activeCount})
          </button>
          <button
            type="button"
            className={`filter-tab${tab === 'archived' ? ' active' : ''}`}
            onClick={() => setTab('archived')}
          >
            已归档 ({archivedCount})
          </button>
        </div>
        <div className="muse-search-box">
          <Search size={14} />
          <input
            type="text"
            placeholder="搜索账号别名或备注..."
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
      </div>

      {/* Account Grid */}
      {filteredAccounts.length === 0 ? (
        <div className="card muse-empty">
          {tab === 'archived' ? '暂无已归档的 Muse 账号。' : '未找到匹配的 Muse 账号。'}
        </div>
      ) : (
        <div className="muse-account-grid">
          {filteredAccounts.map((account) => {
            const probe = probes[account.id];
            return (
              <div
                key={account.id}
                className={`card muse-account-card${account.isActive ? ' is-active' : ''}`}
              >
                <div className="muse-card-top">
                  <div style={{ minWidth: 0 }}>
                    <h3 className="muse-card-name">
                      <span>{account.name}</span>
                      {account.isActive && (
                        <span className="muse-badge">
                          <CheckCircle2 size={12} />
                          当前
                        </span>
                      )}
                      {account.archived && <span className="muse-badge muted">已归档</span>}
                    </h3>
                    {account.note && <p className="muse-card-note">{account.note}</p>}
                  </div>
                  <div style={{ display: 'flex', gap: 6 }}>
                    <button
                      type="button"
                      className="icon-btn"
                      onClick={() => openEdit(account)}
                      title="编辑"
                      aria-label="编辑"
                    >
                      <Edit3 size={14} />
                    </button>
                    {!account.isActive && (
                      <button
                        type="button"
                        className="icon-btn"
                        onClick={() => void archiveAccount(account.id, !account.archived)}
                        title={account.archived ? '恢复' : '归档'}
                        aria-label={account.archived ? '恢复' : '归档'}
                      >
                        {account.archived ? <ArchiveRestore size={14} /> : <Archive size={14} />}
                      </button>
                    )}
                    {!account.isActive && account.archived && (
                      <button
                        type="button"
                        className="icon-btn"
                        onClick={() => setConfirmDelete(account)}
                        title="删除"
                        aria-label="删除"
                      >
                        <Trash2 size={14} />
                      </button>
                    )}
                  </div>
                </div>

                <div className="muse-card-meta">
                  <span className="muse-meta-item">
                    <Globe2 size={13} />
                    {account.proxy.mode === 'default'
                      ? `默认 (${account.effectiveProxyLabel})`
                      : account.effectiveProxyLabel}
                  </span>
                  {account.lastUsedAt && (
                    <span className="muse-meta-item">上次启动：{account.lastUsedAt}</span>
                  )}
                </div>

                {probe && (
                  <div className={`muse-probe-result${probe.error ? ' error' : ''}`}>
                    {probe.loading ? (
                      <span>正在检测出口 IP...</span>
                    ) : probe.error ? (
                      <span>{probe.error}</span>
                    ) : probe.result ? (
                      <span>
                        出口 {probe.result.ip}
                        {probe.result.countryCode ? ` (${probe.result.countryCode})` : ''} · {probe.result.latencyMs} ms
                      </span>
                    ) : null}
                  </div>
                )}

                <div className="muse-card-actions">
                  {!account.archived && (
                    <>
                      <Button
                        type="button"
                        variant={account.isActive ? 'glass' : 'filled'}
                        size="sm"
                        icon={<Play size={13} />}
                        disabled={busy || Boolean(state?.pending)}
                        onClick={() => requestSwitch(account, false)}
                      >
                        {account.isActive
                          ? status?.running
                            ? '唤起 Muse'
                            : '启动 Muse'
                          : '切换并启动'}
                      </Button>
                      {account.isActive && status?.running && (
                        <Button
                          type="button"
                          size="sm"
                          icon={<RotateCw size={13} />}
                          disabled={busy || Boolean(state?.pending)}
                          onClick={() => requestSwitch(account, true)}
                        >
                          重启应用代理
                        </Button>
                      )}
                    </>
                  )}
                  <Button
                    type="button"
                    size="sm"
                    loading={Boolean(probe?.loading)}
                    onClick={() => void runProbe(account.id)}
                  >
                    检测出口
                  </Button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {state && (
        <div className="card muse-paths-note">
          <span>当前 Muse 资料目录：{state.liveDir}</span>
          <span>暂存与索引目录：{state.homeDir}</span>
        </div>
      )}

      {/* Add / Edit Account Modal */}
      {editorOpen && (
        <div className="modal-overlay" onClick={() => setEditorOpen(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()} style={{ maxWidth: 520, width: '92%' }}>
            <div className="modal-header">
              <h2>{editing ? `编辑账号 · ${editing.name}` : '添加 Muse 账号'}</h2>
              <button type="button" className="icon-btn" onClick={() => setEditorOpen(false)} aria-label="关闭">
                <X size={16} />
              </button>
            </div>
            <div className="modal-body">
              <div className="muse-field">
                <label>账号别名</label>
                <input
                  type="text"
                  maxLength={40}
                  value={draftName}
                  placeholder="例如：工作账号 / 小号"
                  onChange={(e) => setDraftName(e.target.value)}
                />
              </div>
              <div className="muse-field">
                <label>备注（可选）</label>
                <textarea
                  rows={2}
                  maxLength={200}
                  value={draftNote}
                  placeholder="用途、邮箱提示或节点说明"
                  onChange={(e) => setDraftNote(e.target.value)}
                />
              </div>
              <ProxyConfigEditor
                value={draftProxy}
                onChange={setDraftProxy}
                allowDefault={true}
                defaultLabel={state?.settings.proxy.label ?? '跟随系统'}
                accountId={editing?.id}
              />
              {formError && <div className="muse-banner error">{formError}</div>}
            </div>
            <div className="modal-footer" style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <button type="button" className="btn btn-secondary" onClick={() => setEditorOpen(false)}>
                取消
              </button>
              {!editing && (
                <button
                  type="button"
                  className="btn btn-secondary"
                  disabled={busy}
                  onClick={() => void handleSaveAccount(false)}
                >
                  仅添加
                </button>
              )}
              <button
                type="button"
                className="btn btn-primary"
                disabled={busy}
                onClick={() => void handleSaveAccount(!editing)}
              >
                {editing ? '保存修改' : '添加并切换'}
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Global Settings Modal */}
      {settingsOpen && (
        <div className="modal-overlay" onClick={() => setSettingsOpen(false)}>
          <div className="modal" onClick={(e) => e.stopPropagation()} style={{ maxWidth: 520, width: '92%' }}>
            <div className="modal-header">
              <h2>Muse 代理与设置</h2>
              <button type="button" className="icon-btn" onClick={() => setSettingsOpen(false)} aria-label="关闭">
                <X size={16} />
              </button>
            </div>
            <div className="modal-body">
              <ProxyConfigEditor
                value={settingsProxy}
                onChange={setSettingsProxy}
                allowDefault={false}
                defaultLabel="跟随系统"
              />
              <label className="muse-checkbox-row">
                <input
                  type="checkbox"
                  checked={settingsQuickSwitch}
                  onChange={(e) => setSettingsQuickSwitch(e.target.checked)}
                />
                <span>一键快速切换（跳过退出/重启 Muse 的确认提示）</span>
              </label>
              {settingsError && <div className="muse-banner error" style={{ marginTop: 12 }}>{settingsError}</div>}
            </div>
            <div className="modal-footer" style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <button type="button" className="btn btn-secondary" onClick={() => setSettingsOpen(false)}>
                取消
              </button>
              <button
                type="button"
                className="btn btn-primary"
                disabled={busy}
                onClick={() => void handleSaveSettings()}
              >
                保存设置
              </button>
            </div>
          </div>
        </div>
      )}

      {/* Switch Confirmation Modal */}
      {confirmTarget && (
        <div className="modal-overlay" onClick={() => setConfirmTarget(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()} style={{ maxWidth: 440, width: '90%' }}>
            <div className="modal-header">
              <h2>{confirmTarget.restart ? '重启 Muse 应用代理' : '切换 Muse 账号'}</h2>
              <button type="button" className="icon-btn" onClick={() => setConfirmTarget(null)} aria-label="关闭">
                <X size={16} />
              </button>
            </div>
            <div className="modal-body">
              <p style={{ margin: 0, lineHeight: 1.6, fontSize: 13 }}>
                {confirmTarget.restart
                  ? `将退出并重新启动「${confirmTarget.account.name}」，以应用最新代理配置。`
                  : `切换将退出当前运行的 Muse，安全交换本地资料后启动「${confirmTarget.account.name}」。未完成的任务可能会中断。`}
              </p>
            </div>
            <div className="modal-footer" style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <button type="button" className="btn btn-secondary" onClick={() => setConfirmTarget(null)}>
                取消
              </button>
              <button
                type="button"
                className="btn btn-primary"
                onClick={() => {
                  const { account, restart } = confirmTarget;
                  setConfirmTarget(null);
                  void switchAndLaunch(account.id, restart).catch(() => {});
                }}
              >
                确认{confirmTarget.restart ? '重启' : '切换'}
              </button>
            </div>
          </div>
        </div>
      )}
      {/* Delete Archived Account Confirmation Modal */}
      {confirmDelete && (
        <div className="modal-overlay" onClick={() => setConfirmDelete(null)}>
          <div className="modal" onClick={(e) => e.stopPropagation()} style={{ maxWidth: 440, width: '90%' }}>
            <div className="modal-header">
              <h2>删除已归档账号</h2>
              <button type="button" className="icon-btn" onClick={() => setConfirmDelete(null)} aria-label="关闭">
                <X size={16} />
              </button>
            </div>
            <div className="modal-body">
              <p style={{ margin: 0, lineHeight: 1.6, fontSize: 13 }}>
                确认永久删除「{confirmDelete.name}」及其暂存的 Muse 本地资料目录吗？此操作无法撤销。
              </p>
            </div>
            <div className="modal-footer" style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
              <button type="button" className="btn btn-secondary" onClick={() => setConfirmDelete(null)}>
                取消
              </button>
              <button
                type="button"
                className="btn btn-danger"
                disabled={busy}
                onClick={() => {
                  const target = confirmDelete;
                  setConfirmDelete(null);
                  void deleteAccount(target.id).catch(() => {});
                }}
              >
                确认删除
              </button>
            </div>
          </div>
        </div>
      )}
    </main>
  );
}

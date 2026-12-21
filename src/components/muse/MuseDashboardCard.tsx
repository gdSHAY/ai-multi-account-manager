import { useEffect, useMemo, type ReactNode } from 'react';
import { CheckCircle2, Globe2, Play, RotateCw, Users } from 'lucide-react';
import { useTranslation } from 'react-i18next';
import { useMuseAccountStore } from '../../stores/useMuseAccountStore';
import type { Page } from '../../types/navigation';
import { MuseIcon } from '../icons/MuseIcon';

interface MuseDashboardCardProps {
  onNavigate: (page: Page) => void;
  hideCardButton?: ReactNode;
}

export function MuseDashboardCard({ onNavigate, hideCardButton }: MuseDashboardCardProps) {
  const { t } = useTranslation();
  const state = useMuseAccountStore((s) => s.state);
  const status = useMuseAccountStore((s) => s.status);
  const busy = useMuseAccountStore((s) => s.busy);
  const loading = useMuseAccountStore((s) => s.loading);
  const fetchState = useMuseAccountStore((s) => s.fetchState);
  const refreshStatus = useMuseAccountStore((s) => s.refreshStatus);
  const focusOrLaunch = useMuseAccountStore((s) => s.focusOrLaunch);

  useEffect(() => {
    if (!state) void fetchState();
    if (!status) void refreshStatus();
  }, [state, status, fetchState, refreshStatus]);

  const activeAccount = useMemo(
    () => state?.accounts.find((a) => a.isActive) ?? null,
    [state],
  );
  const backupAccount = useMemo(
    () => state?.accounts.find((a) => !a.isActive && !a.archived) ?? null,
    [state],
  );

  return (
    <div className="main-card windsurf-card" aria-busy={loading || busy}>
      <div className="main-card-header">
        <div className="header-title">
          <MuseIcon size={18} />
          <h3>{t('nav.muse', 'Muse')}</h3>
        </div>
        <div className="header-action-group">
          <button
            type="button"
            className="header-action-btn"
            onClick={() => void focusOrLaunch()}
            disabled={busy || !activeAccount}
            title={status?.running ? '唤起 Muse' : '启动 Muse'}
          >
            <Play size={13} />
            <span>{status?.running ? '唤起' : '启动'}</span>
          </button>
          <button
            type="button"
            className="header-action-btn header-icon-btn"
            onClick={() => {
              void fetchState();
              void refreshStatus();
            }}
            disabled={busy}
            title={t('common.refresh', '刷新')}
            aria-label={t('common.refresh', '刷新')}
          >
            <RotateCw size={14} className={busy || loading ? 'loading-spinner' : undefined} />
          </button>
          {hideCardButton}
        </div>
      </div>

      <div className="split-content">
        <div className="split-half current-half">
          <span className="half-label">
            <CheckCircle2 size={12} aria-hidden="true" /> {t('dashboard.current', '当前账号')}
          </span>
          {activeAccount ? (
            <div className="account-mini-card">
              <div className="account-mini-header">
                <div className="account-info-row">
                  <span className="account-email" title={activeAccount.name}>
                    {activeAccount.name}
                  </span>
                  <span className="raw-value">
                    {status?.running ? '运行中' : '未运行'}
                  </span>
                </div>
              </div>
              <div className="account-mini-quotas">
                <div className="quota-row" style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12 }}>
                  <Globe2 size={12} />
                  <span>{activeAccount.effectiveProxyLabel}</span>
                </div>
              </div>
            </div>
          ) : (
            <div className="empty-slot">{loading ? t('common.loading', '加载中...') : '暂无 Muse 账号'}</div>
          )}
        </div>

        <div className="split-divider" />

        <div className="split-half recommend-half">
          <span className="half-label">
            <Users size={12} aria-hidden="true" /> 备用账号
          </span>
          {backupAccount ? (
            <div className="account-mini-card">
              <div className="account-mini-header">
                <div className="account-info-row">
                  <span className="account-email" title={backupAccount.name}>
                    {backupAccount.name}
                  </span>
                </div>
              </div>
              <div className="account-mini-quotas">
                <div className="quota-row" style={{ display: 'flex', alignItems: 'center', gap: 6, fontSize: 12 }}>
                  <Globe2 size={12} />
                  <span>{backupAccount.effectiveProxyLabel}</span>
                </div>
              </div>
            </div>
          ) : (
            <div className="empty-slot">点击下方管理并添加小号</div>
          )}
        </div>
      </div>

      <button
        type="button"
        className="card-footer-action"
        onClick={() => onNavigate('muse')}
      >
        管理 Muse 账号
      </button>
    </div>
  );
}

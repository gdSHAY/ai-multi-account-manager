import { WorkspaceMark } from '../../components/workspace/WorkspaceMark';
import { SettingsDesktopCliSection } from '../../components/SettingsDesktopCliSection';
import type { SettingsPageViewProps } from '../SettingsPageView';
import './SettingsAboutPanel.css';

type AboutProps = Pick<SettingsPageViewProps,
  'appVersion' | 'handleAboutAvatarTap' | 'handleCheckUpdate' | 'handleOpenReleaseHistory' |
  'openLink' | 'releaseHistoryLoading' | 'showUnlockFireworks' | 't' | 'updateChecking' | 'updateCheckMessage'
>;

function InstrumentScale() {
  return (
    <svg viewBox="0 0 136 62" fill="none" stroke="currentColor" strokeLinecap="round" aria-hidden="true">
      <path d="M4 31h82m12 0h32 M72 23h28 M61 39h47 M93 15h12 M97 47h11" opacity=".32" />
      <circle cx="92" cy="31" r="2.5" stroke="var(--accent)" strokeWidth="1.6" opacity=".42" />
      <path d="M124 4q-17 26 0 54" opacity=".18" />
      <path d="M116 13l4 2m-6 6l4 1m-4 19l4-1m-2 9l4-2" opacity=".32" />
    </svg>
  );
}

export function SettingsAboutPanel({
  appVersion, handleAboutAvatarTap, showUnlockFireworks, t,
}: AboutProps) {
  return (
    <div className="settings-about">
      <header className="settings-about-intro">
        <div className="settings-about-emblem" dir="ltr">
          <InstrumentScale />
          <button type="button" className={`workspace-plain-btn settings-about-mark${showUnlockFireworks ? ' unlock-fireworks-active' : ''}`}
            aria-label="RYB-Switch" onClick={handleAboutAvatarTap}
            onMouseDown={event => event.preventDefault()}>
            <WorkspaceMark size={104} />
          </button>
          <InstrumentScale />
        </div>
        <h2>RYB-Switch</h2>
        <span className="settings-about-version" dir="ltr">{appVersion}</span>
        <p style={{ color: 'var(--text-secondary)', fontSize: '14px', margin: '8px 0 0' }}>
          {t('settings.about.slogan')}
        </p>
      </header>
      <SettingsDesktopCliSection />
    </div>
  );
}

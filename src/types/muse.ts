export type MuseProxyMode = 'default' | 'system' | 'http' | 'socks5';

export interface MuseProxyInput {
  mode: MuseProxyMode;
  address: string;
  username: string;
  password: string;
  preserveExistingAuth: boolean;
}

export interface MuseProxyView {
  mode: MuseProxyMode;
  address: string;
  hasAuth: boolean;
  username: string;
  label: string;
}

export interface MuseProxyInspectResult {
  ip: string;
  countryCode: string;
  latencyMs: number;
  routeLabel: string;
}

export interface MuseAccountView {
  id: string;
  name: string;
  note: string;
  lastUsedAt: string;
  archived: boolean;
  isActive: boolean;
  proxy: MuseProxyView;
  effectiveProxyLabel: string;
}

export interface MuseSettingsView {
  proxy: MuseProxyView;
  quickSwitch: boolean;
  lastLaunch: string;
  lastProxyLabel: string;
}

export interface MuseTransferView {
  fromId: string;
  fromName: string;
  toId: string;
  toName: string;
  restoring: boolean;
}

export interface MuseStateView {
  homeDir: string;
  liveDir: string;
  liveDirExists: boolean;
  activeId: string;
  accounts: MuseAccountView[];
  settings: MuseSettingsView;
  pending: MuseTransferView | null;
}

export interface MuseInstallStatus {
  supported: boolean;
  installed: boolean;
  version: string;
  installLocation: string;
  liveDir: string;
  liveDirExists: boolean;
  running: boolean;
  busy: boolean;
  bridgeActive: boolean;
  error: string | null;
}

export interface MuseSwitchResult {
  state: MuseStateView;
  status: MuseInstallStatus;
  message: string;
}

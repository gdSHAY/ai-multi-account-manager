import { invoke } from '@tauri-apps/api/core';
import type {
  MuseInstallStatus,
  MuseProxyInput,
  MuseProxyInspectResult,
  MuseStateView,
  MuseSwitchResult,
} from '../types/muse';

export async function getMuseState(): Promise<MuseStateView> {
  return invoke<MuseStateView>('muse_get_state');
}

export async function checkMuseStatus(): Promise<MuseInstallStatus> {
  return invoke<MuseInstallStatus>('muse_check_status');
}

export async function addMuseAccount(
  name: string,
  note: string,
  proxy: MuseProxyInput,
): Promise<MuseStateView> {
  return invoke<MuseStateView>('muse_add_account', { name, note, proxy });
}

export async function updateMuseAccount(
  id: string,
  name: string,
  note: string,
  proxy: MuseProxyInput,
): Promise<MuseStateView> {
  return invoke<MuseStateView>('muse_update_account', { id, name, note, proxy });
}

export async function archiveMuseAccount(id: string, archived: boolean): Promise<MuseStateView> {
  return invoke<MuseStateView>('muse_archive_account', { id, archived });
}

export async function deleteMuseAccount(id: string): Promise<MuseStateView> {
  return invoke<MuseStateView>('muse_delete_account', { id });
}

export async function updateMuseSettings(
  proxy: MuseProxyInput,
  quickSwitch: boolean,
): Promise<MuseStateView> {
  return invoke<MuseStateView>('muse_update_settings', { proxy, quickSwitch });
}

export async function switchAndLaunchMuse(
  targetId: string,
  restart = false,
): Promise<MuseSwitchResult> {
  return invoke<MuseSwitchResult>('muse_switch_and_launch', { targetId, restart });
}

export async function focusOrLaunchMuse(): Promise<MuseSwitchResult> {
  return invoke<MuseSwitchResult>('muse_focus_or_launch');
}

export async function stopMuseClient(): Promise<MuseInstallStatus> {
  return invoke<MuseInstallStatus>('muse_stop_client');
}

export async function recoverMuseTransfer(): Promise<MuseStateView> {
  return invoke<MuseStateView>('muse_recover_transfer');
}

export async function inspectMuseProxy(options: {
  accountId?: string;
  proxy?: MuseProxyInput;
}): Promise<MuseProxyInspectResult> {
  return invoke<MuseProxyInspectResult>('muse_inspect_proxy', {
    accountId: options.accountId ?? null,
    proxy: options.proxy ?? null,
  });
}

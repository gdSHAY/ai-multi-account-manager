import { create } from 'zustand';
import type {
  MuseInstallStatus,
  MuseProxyInput,
  MuseStateView,
} from '../types/muse';
import * as museService from '../services/museService';

interface MuseAccountStore {
  state: MuseStateView | null;
  status: MuseInstallStatus | null;
  loading: boolean;
  busy: boolean;
  error: string | null;
  message: string | null;
  fetchState: () => Promise<MuseStateView | null>;
  refreshStatus: () => Promise<MuseInstallStatus | null>;
  addAccount: (name: string, note: string, proxy: MuseProxyInput) => Promise<MuseStateView>;
  updateAccount: (id: string, name: string, note: string, proxy: MuseProxyInput) => Promise<MuseStateView>;
  archiveAccount: (id: string, archived: boolean) => Promise<MuseStateView>;
  deleteAccount: (id: string) => Promise<MuseStateView>;
  updateSettings: (proxy: MuseProxyInput, quickSwitch: boolean) => Promise<MuseStateView>;
  switchAndLaunch: (targetId: string, restart?: boolean) => Promise<string>;
  focusOrLaunch: () => Promise<string>;
  stopClient: () => Promise<void>;
  recoverTransfer: () => Promise<void>;
  clearFeedback: () => void;
}

function errorText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

export const useMuseAccountStore = create<MuseAccountStore>((set) => ({
  state: null,
  status: null,
  loading: false,
  busy: false,
  error: null,
  message: null,

  fetchState: async () => {
    set({ loading: true, error: null });
    try {
      const state = await museService.getMuseState();
      set({ state, loading: false });
      return state;
    } catch (err) {
      set({ error: errorText(err), loading: false });
      return null;
    }
  },

  refreshStatus: async () => {
    try {
      const status = await museService.checkMuseStatus();
      set({ status });
      return status;
    } catch (err) {
      set({ error: errorText(err) });
      return null;
    }
  },

  addAccount: async (name, note, proxy) => {
    set({ busy: true, error: null, message: null });
    try {
      const state = await museService.addMuseAccount(name, note, proxy);
      set({ state, busy: false, message: `已添加账号「${name.trim()}」。` });
      return state;
    } catch (err) {
      set({ error: errorText(err), busy: false });
      throw err;
    }
  },

  updateAccount: async (id, name, note, proxy) => {
    set({ busy: true, error: null, message: null });
    try {
      const state = await museService.updateMuseAccount(id, name, note, proxy);
      set({ state, busy: false, message: '已保存账号配置。已运行的 Muse 需要重启才能应用新代理。' });
      return state;
    } catch (err) {
      set({ error: errorText(err), busy: false });
      throw err;
    }
  },

  archiveAccount: async (id, archived) => {
    set({ busy: true, error: null, message: null });
    try {
      const state = await museService.archiveMuseAccount(id, archived);
      set({ state, busy: false, message: archived ? '已归档账号，原有资料已保留。' : '已恢复账号。' });
      return state;
    } catch (err) {
      set({ error: errorText(err), busy: false });
      throw err;
    }
  },

  deleteAccount: async (id) => {
    set({ busy: true, error: null, message: null });
    try {
      const state = await museService.deleteMuseAccount(id);
      set({ state, busy: false, message: '已删除账号及暂存资料。' });
      return state;
    } catch (err) {
      set({ error: errorText(err), busy: false });
      throw err;
    }
  },

  updateSettings: async (proxy, quickSwitch) => {
    set({ busy: true, error: null, message: null });
    try {
      const state = await museService.updateMuseSettings(proxy, quickSwitch);
      set({ state, busy: false, message: '已保存默认代理与切换设置。' });
      return state;
    } catch (err) {
      set({ error: errorText(err), busy: false });
      throw err;
    }
  },

  switchAndLaunch: async (targetId, restart = false) => {
    set({ busy: true, error: null, message: null });
    try {
      const result = await museService.switchAndLaunchMuse(targetId, restart);
      set({ state: result.state, status: result.status, busy: false, message: result.message });
      return result.message;
    } catch (err) {
      const text = errorText(err);
      set({ error: text, busy: false });
      throw err;
    }
  },

  focusOrLaunch: async () => {
    set({ busy: true, error: null, message: null });
    try {
      const result = await museService.focusOrLaunchMuse();
      set({ state: result.state, status: result.status, busy: false, message: result.message });
      return result.message;
    } catch (err) {
      set({ error: errorText(err), busy: false });
      throw err;
    }
  },

  stopClient: async () => {
    set({ busy: true, error: null, message: null });
    try {
      const status = await museService.stopMuseClient();
      set({ status, busy: false, message: '已退出 Muse 并释放本地代理转发。' });
    } catch (err) {
      set({ error: errorText(err), busy: false });
      throw err;
    }
  },

  recoverTransfer: async () => {
    set({ busy: true, error: null, message: null });
    try {
      const state = await museService.recoverMuseTransfer();
      set({ state, busy: false, message: '已恢复中断的切换，原账号资料已还原。' });
    } catch (err) {
      set({ error: errorText(err), busy: false });
      throw err;
    }
  },

  clearFeedback: () => set({ error: null, message: null }),
}));

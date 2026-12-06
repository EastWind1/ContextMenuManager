import { invoke } from '@tauri-apps/api/core'
import type {
  BackupResult,
  CommandResult,
  IconDto,
  IconHint,
  MetaDto,
  ScanOptions,
  ScanResultDto,
  SearchResultDto,
  Settings,
  StatusDto,
} from './types'

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args)
  } catch (error) {
    throw new Error(typeof error === 'string' ? error : String(error))
  }
}

export const api = {
  getMeta: () => call<MetaDto>('get_meta'),
  getStatus: () => call<StatusDto>('get_status'),
  getSettings: () => call<Settings>('get_settings'),
  saveSettings: (settings: Settings) => call<void>('save_settings', { settings }),
  setAlwaysOnTop: (value: boolean) => call<void>('set_always_on_top', { value }),

  scanScene: (scene: string, options: ScanOptions) =>
    call<ScanResultDto>('scan_scene', { scene, options }),
  searchAll: (query: string, refresh = false) =>
    call<SearchResultDto>('search_all', { query, refresh }),
  resolveIcons: (hints: IconHint[]) => call<IconDto[]>('resolve_icons', { hints }),
  backupRegistry: (uid?: string | null) =>
    call<BackupResult>('backup_registry', { uid: uid ?? null }),
  openPath: (path: string) => call<void>('open_path', { path }),

  toggleItem: (uid: string, enabled: boolean) =>
    call<CommandResult>('toggle_item', { uid, enabled }),
  deleteItem: (uid: string) => call<CommandResult>('delete_item', { uid }),
  setName: (uid: string, value: string) => call<CommandResult>('set_name', { uid, value }),
  setCommand: (uid: string, value: string) =>
    call<CommandResult>('set_command', { uid, value }),
  setIcon: (uid: string, value: string) => call<CommandResult>('set_icon', { uid, value }),

  addShell: (
    scene: string,
    key: string,
    text: string,
    command: string,
    icon: string,
  ) => call<CommandResult>('add_shell', { scene, key, text, command, icon }),
  addShellEx: (scene: string, root: string, guid: string) =>
    call<CommandResult>('add_shellex', { scene, root, guid }),
  addNew: (extension: string) => call<CommandResult>('add_new', { extension }),
  addOpenWith: (path: string, name: string) =>
    call<CommandResult>('add_open_with', { path, name }),

  openRegedit: (uid: string) => call<void>('open_regedit', { uid }),
  openFileLocation: (uid: string) => call<void>('open_file_location', { uid }),
  openRegeditPath: (path: string) => call<void>('open_regedit_path', { path }),
  openSendTo: () => call<void>('open_send_to'),
  openWinX: () => call<void>('open_winx'),
  openConfigDir: () => call<void>('open_config_dir'),
  restartExplorer: () => call<void>('restart_explorer'),
  elevate: () => call<void>('elevate'),
  openUrl: (url: string) => call<void>('open_url', { url }),
}

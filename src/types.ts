export type TabId = 'general' | 'type' | 'rules' | 'about'

export type SceneId =
  | 'file'
  | 'folder'
  | 'directory'
  | 'background'
  | 'desktop'
  | 'drive'
  | 'allObjects'
  | 'computer'
  | 'recycleBin'
  | 'library'
  | 'new'
  | 'sendTo'
  | 'openWith'
  | 'winX'
  | 'lnkFile'
  | 'uwpLnk'
  | 'exeFile'
  | 'customExtension'
  | 'perceivedType'
  | 'directoryType'
  | 'unknownType'
  | 'menuAnalysis'
  | 'dragDrop'
  | 'commandStore'
  | 'customRegPath'
  | 'driverCheck'
  | 'settings'
  | 'about'

export interface IconHint {
  icon?: string | null
  guid?: string | null
  filePath?: string | null
  command?: string | null
  kind: string
  keyName: string
}

export interface TabDto {
  id: TabId
  title: string
}

export interface SceneDto {
  id: SceneId
  tab: TabId
  title: string
  desc: string
  groupStart: boolean
  primaryRoot?: string | null
  usesShellEx: boolean
}

export interface MetaDto {
  tabs: TabDto[]
  scenes: SceneDto[]
  version: string
  admin: boolean
  hint: string
  configDir: string
  windows11: boolean
}

export interface StatusDto {
  admin: boolean
  hint: string
  configDir: string
}

export interface Settings {
  dark: boolean
  showFilePath: boolean
  hideDisabled: boolean
  mergeDesktopBackground: boolean
  scan32Bit: boolean
  hideSysStoreItems: boolean
  confirmDelete: boolean
  alwaysOnTop: boolean
  graphicsOnly: boolean
}

export interface ItemDto {
  uid: string
  kind: string
  kindLabel: string
  name: string
  subtitle: string
  enabled: boolean
  command?: string | null
  regPath: string
  physicalPaths: string[]
  sourceText: string
  filePath?: string | null
  guid?: string | null
  icon?: string | null
  hasSubmenu: boolean
  isGraphic: boolean
  modern: boolean
  canToggle: boolean
  canEdit: boolean
  canDelete: boolean
  isGroup: boolean
  note?: string | null
  keyName: string
  protected: boolean
  iconKey: string
  iconHint: IconHint
  rules: string[]
  jumpScene?: SceneId | null
  jumpExtension?: string | null
  jumpPerceivedType?: string | null
}

export interface RootDto {
  label: string
  path: string
}

export type AddDialogKind = 'shell' | 'shellex' | 'openwith'

export interface AddDialogState {
  visible: boolean
  kind: AddDialogKind
  scene: string
  key: string
  text: string
  command: string
  icon: string
  rootIndex: number
  guid: string
  path: string
  name: string
}

export interface ScanResultDto {
  scene: SceneId
  items: ItemDto[]
  note: string
  roots: RootDto[]
}

export interface CommandResult extends ScanResultDto {
  message: string
}

export interface SearchHitDto {
  scene: SceneId
  uid: string
  name: string
  detail: string
  source: string
  enabled: boolean
  isGraphic: boolean
  modern: boolean
  iconKey: string
  iconHint: IconHint
}

export interface SearchResultDto {
  hits: SearchHitDto[]
  indexed: number
}

export interface IconDto {
  key: string
  dataUrl: string | null
}

export interface BackupResult {
  directory: string
  exported: number
  failed: number
  errors: string[]
}

export interface ScanOptions {
  customExtension: string
  perceivedType: string
  directoryType: string
  customRegPath: string
  analysisPath: string
}

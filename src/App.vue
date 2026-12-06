<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import {
  CopyDocument,
  Menu as MenuIcon,
  Moon,
  Refresh,
  Search,
  Sunny,
} from '@element-plus/icons-vue'
import { ElMessage, ElMessageBox } from 'element-plus'
import { api } from './api'
import ItemIcon from './components/ItemIcon.vue'
import type {
  CommandResult,
  IconHint,
  ItemDto,
  MetaDto,
  RootDto,
  ScanOptions,
  SearchHitDto,
  Settings,
  StatusDto,
  TabId,
} from './types'

type BoolSettingKey = Exclude<keyof Settings, never>
type AddKind = 'shell' | 'shellex' | 'openwith'

const meta = ref<MetaDto | null>(null)
const admin = ref(false)
const settings = ref<Settings>({
  dark: true,
  showFilePath: true,
  hideDisabled: false,
  mergeDesktopBackground: true,
  scan32Bit: true,
  hideSysStoreItems: true,
  confirmDelete: true,
  alwaysOnTop: false,
  graphicsOnly: false,
})

const tab = ref<TabId>('general')
const scene = ref('file')
const items = ref<ItemDto[]>([])
const roots = ref<RootDto[]>([])
const note = ref('')
const loading = ref(false)
const selectedUid = ref<string | null>(null)

const search = ref('')
const globalSearch = ref(false)
const searchHits = ref<SearchHitDto[]>([])
const indexCount = ref(0)
const searching = ref(false)
const backupLoading = ref(false)
const graphicsOnly = ref(false)
const menuFilter = ref<'all' | 'modern' | 'legacy'>('all')

const iconMap = reactive<Record<string, string>>({})
const iconTried = new Set<string>()

let scanSeq = 0
let searchSeq = 0

const options = reactive<ScanOptions>({
  customExtension: '.txt',
  perceivedType: 'Text',
  directoryType: 'Document',
  customRegPath: 'HKEY_CLASSES_ROOT\\Directory\\Background',
  analysisPath: '',
})

const addDialog = reactive({
  visible: false,
  kind: 'shell' as AddKind,
  scene: '',
  key: '',
  text: '',
  command: '',
  icon: '',
  rootIndex: 0,
  guid: '',
  path: '',
  name: '',
})

const uiSettings: { key: BoolSettingKey; title: string; desc: string }[] = [
  { key: 'dark', title: '深色主题', desc: '在深色与浅色配色之间切换' },
  { key: 'alwaysOnTop', title: '窗口置顶', desc: '让管理器始终显示在其他窗口之上' },
  { key: 'showFilePath', title: '显示命令与路径', desc: '在列表第二行显示命令或文件路径' },
  { key: 'hideDisabled', title: '默认隐藏已禁用项', desc: '只显示当前启用的菜单项' },
]

const scanSettings: { key: BoolSettingKey; title: string; desc: string }[] = [
  {
    key: 'mergeDesktopBackground',
    title: '桌面场景合并 Directory\\Background',
    desc: '推荐开启；显卡驱动经常只注册在该位置',
  },
  {
    key: 'scan32Bit',
    title: '同时扫描 32 位注册表视图',
    desc: '部分旧版 NVIDIA / AMD / Intel 驱动写入 WOW6432Node',
  },
  {
    key: 'hideSysStoreItems',
    title: '隐藏公共引用中的 Windows.* 系统项',
    desc: '减少 CommandStore 中的系统内置项',
  },
]

const tabOptions = computed(
  () => meta.value?.tabs.map((t) => ({ label: t.title, value: t.id })) ?? [],
)
const currentScene = computed(() => meta.value?.scenes.find((s) => s.id === scene.value))
const tabScenes = computed(() =>
  (meta.value?.scenes ?? []).filter((s) => s.tab === tab.value),
)

const sceneGroups = computed(() => {
  const groups: { title: string; scenes: typeof tabScenes.value }[] = []
  let current: { title: string; scenes: typeof tabScenes.value } | null = null
  for (const item of tabScenes.value) {
    if (!current || item.groupStart) {
      current = { title: groupTitle(item.id), scenes: [] }
      groups.push(current)
    }
    current.scenes.push(item)
  }
  return groups
})

const selectedItem = computed(
  () => items.value.find((item) => item.uid === selectedUid.value) ?? null,
)
const showDetails = computed(
  () =>
    !globalSearch.value &&
    scene.value !== 'settings' &&
    scene.value !== 'about',
)
const hasControls = computed(() =>
  [
    'customExtension',
    'perceivedType',
    'directoryType',
    'customRegPath',
    'menuAnalysis',
  ].includes(scene.value),
)
const canAddShell = computed(
  () =>
    scene.value === 'commandStore' ||
    (currentScene.value?.primaryRoot != null &&
      ![
        'new',
        'sendTo',
        'openWith',
        'winX',
        'customExtension',
        'perceivedType',
        'directoryType',
        'customRegPath',
        'menuAnalysis',
        'settings',
        'about',
      ].includes(scene.value)),
)
const canAddShellEx = computed(() => currentScene.value?.usesShellEx === true)

const scopedItems = computed(() => {
  const query = search.value.trim().toLowerCase()
  let list = items.value
  if (settings.value.hideDisabled) {
    list = list.filter((item) => item.enabled || item.isGroup)
  }
  if (scene.value === 'driverCheck' && graphicsOnly.value) {
    list = list.filter((item) => item.isGraphic)
  }
  if (query) {
    list = list.filter((item) =>
      [item.name, item.subtitle, item.regPath, item.sourceText, item.keyName].some(
        (value) => value.toLowerCase().includes(query),
      ),
    )
  }
  return list
})

function matchesMenuFilter(modern: boolean): boolean {
  if (menuFilter.value === 'all') return true
  return menuFilter.value === 'modern' ? modern : !modern
}

const filteredItems = computed(() =>
  scopedItems.value.filter((item) => matchesMenuFilter(item.modern)),
)

const visibleSearchHits = computed(() =>
  searchHits.value.filter((hit) => matchesMenuFilter(hit.modern)),
)

const menuTypeCounts = computed(() => {
  const source = globalSearch.value ? searchHits.value : scopedItems.value
  return {
    modern: source.filter((item) => item.modern).length,
    legacy: source.filter((item) => !item.modern).length,
  }
})

const hideDisabled = computed({
  get: () => settings.value.hideDisabled,
  set: (value: boolean) => {
    settings.value.hideDisabled = value
    void saveSettings(false)
  },
})

const addTitle = computed(() => {
  if (addDialog.kind === 'shell') return '新增 Shell 菜单项'
  if (addDialog.kind === 'shellex') return '新增 ShellEx 处理器'
  return '注册“打开方式”程序'
})

const detailFields = computed(() => {
  const item = selectedItem.value
  if (!item) return []
  return [
    { label: '注册表路径', value: item.regPath, mono: true },
    { label: '执行命令', value: item.command ?? '', mono: true },
    { label: '物理位置', value: item.physicalPaths.join('\n'), mono: true },
    { label: '来源', value: item.sourceText, mono: false },
    { label: 'CLSID', value: item.guid ?? '', mono: true },
    { label: '关联文件', value: item.filePath ?? '', mono: true },
    { label: '项名', value: item.keyName, mono: false },
  ].filter((field) => field.value.trim().length > 0)
})

const features = [
  '文件、文件夹、目录背景、桌面、磁盘、此电脑、回收站、库等常规场景',
  '文件类型、快捷方式、UWP、未知格式、感知类型、目录类型和菜单分析',
  '“新建”“发送到”“打开方式”和 Win+X 菜单管理',
  'Shell 项启用/禁用、重命名、修改命令和图标、删除',
  'ShellEx / ShellNew 通过重命名键实现启用与禁用',
  '区分 Windows 11 新版一级菜单与传统“显示更多选项”菜单',
  '打包应用菜单：识别 AMD Software 等 Appx/MSIX 右键菜单',
  '注册表备份：按当前场景或单个菜单项导出 .reg',
  '全局搜索：跨场景搜索名称、命令、注册表路径和来源',
  '显卡菜单自检：同时查看 HKCU / HKLM / 32 位 / 64 位注册表视图',
]

const tabColors: Record<TabId, string> = {
  general: '#4f6bed',
  type: '#2dd4bf',
  rules: '#f59e0b',
  about: '#a78bfa',
}

function groupTitle(sceneId: string): string {
  switch (sceneId) {
    case 'file':
      return '常用场景'
    case 'computer':
      return '系统位置'
    case 'new':
      return '快捷菜单'
    case 'lnkFile':
      return '文件类型'
    case 'dragDrop':
      return '工具'
    case 'settings':
      return '应用'
    default:
      return '其他'
  }
}

function categoryColor(value: TabId): string {
  return tabColors[value] ?? tabColors.general
}

function sceneTitle(id: string): string {
  return meta.value?.scenes.find((item) => item.id === id)?.title ?? id
}

function sceneTab(id: string): TabId {
  return meta.value?.scenes.find((item) => item.id === id)?.tab ?? 'general'
}

function scanOptions(): ScanOptions {
  return { ...options }
}

function showError(error: unknown) {
  ElMessage.error(error instanceof Error ? error.message : String(error))
}

function applyTheme() {
  document.documentElement.classList.toggle('dark', settings.value.dark)
}

async function loadIcons(list: { iconKey: string; iconHint: IconHint }[]) {
  const pending = list.filter(
    (item) => item.iconKey && !iconTried.has(item.iconKey),
  )
  if (pending.length === 0) return
  for (const item of pending) iconTried.add(item.iconKey)
  try {
    const resolved = await api.resolveIcons(pending.map((item) => item.iconHint))
    for (const icon of resolved) {
      if (icon.dataUrl) iconMap[icon.key] = icon.dataUrl
    }
  } catch {
    // Missing icons are non-fatal; the UI falls back to a document glyph.
  }
}

async function loadScene(selectUid?: string) {
  if (scene.value === 'settings' || scene.value === 'about') {
    scanSeq++
    loading.value = false
    items.value = []
    note.value = ''
    roots.value = []
    selectedUid.value = null
    return
  }
  const seq = ++scanSeq
  loading.value = true
  try {
    const result = await api.scanScene(scene.value, scanOptions())
    if (seq !== scanSeq) return
    items.value = result.items
    note.value = result.note
    roots.value = result.roots ?? []
    if (selectUid && result.items.some((item) => item.uid === selectUid)) {
      selectedUid.value = selectUid
    } else if (!result.items.some((item) => item.uid === selectedUid.value)) {
      selectedUid.value = null
    }
    void loadIcons(result.items)
  } catch (error) {
    if (seq === scanSeq) showError(error)
  } finally {
    if (seq === scanSeq) loading.value = false
  }
}

function applyCommandResult(result: CommandResult, selectUid?: string) {
  scanSeq++
  loading.value = false
  scene.value = result.scene
  tab.value = sceneTab(result.scene)
  items.value = result.items
  note.value = result.note
  roots.value = result.roots ?? []
  if (selectUid !== undefined) {
    selectedUid.value = selectUid
  } else if (!result.items.some((item) => item.uid === selectedUid.value)) {
    selectedUid.value = null
  }
  void loadIcons(result.items)
  if (result.message) ElMessage.success(result.message)
}

async function selectScene(id: string) {
  const target = meta.value?.scenes.find((item) => item.id === id)
  if (!target) return
  globalSearch.value = false
  search.value = ''
  menuFilter.value = 'all'
  tab.value = target.tab
  scene.value = target.id
  selectedUid.value = null
  await loadScene()
}

function onSceneMenuSelect(id: string) {
  void selectScene(id)
}

function onTabChange(value: string | number | boolean) {
  const next = value as TabId
  tab.value = next
  const first = meta.value?.scenes.find((item) => item.tab === next)
  if (first) void selectScene(first.id)
}

async function refreshScene() {
  try {
    const status = await api.getStatus()
    admin.value = status.admin
    if (meta.value) meta.value.hint = status.hint
  } catch {
    // Status refresh is best-effort.
  }
  if (globalSearch.value) {
    await runGlobalSearch(true)
    return
  }
  await loadScene(selectedUid.value ?? undefined)
}

function selectItem(item: ItemDto) {
  selectedUid.value = item.uid
}

async function toggleItem(item: ItemDto, enabled: boolean) {
  try {
    const result = await api.toggleItem(item.uid, enabled)
    applyCommandResult(result)
  } catch (error) {
    showError(error)
    await loadScene(selectedUid.value ?? undefined)
  }
}

function onSwitchChange(item: ItemDto, value: string | number | boolean) {
  void toggleItem(item, Boolean(value))
}

async function promptText(
  title: string,
  label: string,
  value: string,
  placeholder: string,
  textarea = false,
): Promise<string | null> {
  try {
    const result = (await ElMessageBox.prompt(label, title, {
      inputValue: value,
      inputPlaceholder: placeholder,
      inputType: textarea ? 'textarea' : 'text',
      confirmButtonText: '保存',
      cancelButtonText: '取消',
    })) as { value: string }
    return result.value
  } catch {
    return null
  }
}

async function renameItem(item: ItemDto) {
  const value = await promptText(
    '修改菜单文字',
    '新的显示文字',
    item.name,
    '留空会删除 MUIVerb / FriendlyAppName',
  )
  if (value === null) return
  try {
    applyCommandResult(await api.setName(item.uid, value), item.uid)
  } catch (error) {
    showError(error)
  }
}

async function editCommand(item: ItemDto) {
  const value = await promptText(
    '修改执行命令',
    '执行命令',
    item.command ?? '',
    '%1 代表被右键单击的文件',
    true,
  )
  if (value === null) return
  try {
    applyCommandResult(await api.setCommand(item.uid, value), item.uid)
  } catch (error) {
    showError(error)
  }
}

async function editIcon(item: ItemDto) {
  const value = await promptText(
    '修改图标',
    '图标位置',
    item.icon ?? '',
    '例如 C:\\Windows\\System32\\shell32.dll,3',
  )
  if (value === null) return
  try {
    applyCommandResult(await api.setIcon(item.uid, value), item.uid)
  } catch (error) {
    showError(error)
  }
}

async function deleteItem(item: ItemDto) {
  if (settings.value.confirmDelete) {
    try {
      await ElMessageBox.confirm(
        `确定要删除“${item.name}”吗？\n\n注册表/文件删除后无法通过本程序撤销。`,
        '确认删除',
        {
          type: 'warning',
          confirmButtonText: '删除',
          cancelButtonText: '取消',
        },
      )
    } catch {
      return
    }
  }
  try {
    applyCommandResult(await api.deleteItem(item.uid))
  } catch (error) {
    showError(error)
  }
}

async function openRegedit(item: ItemDto) {
  try {
    await api.openRegedit(item.uid)
  } catch (error) {
    showError(error)
  }
}

async function openFileLocation(item: ItemDto) {
  try {
    await api.openFileLocation(item.uid)
  } catch (error) {
    showError(error)
  }
}

async function copyText(value: string) {
  try {
    await navigator.clipboard.writeText(value)
    ElMessage.success('已复制')
  } catch {
    ElMessage.warning('复制失败')
  }
}

async function saveSettings(showToast: boolean) {
  try {
    await api.saveSettings(settings.value)
    if (showToast) ElMessage.success('设置已保存')
  } catch (error) {
    showError(error)
  }
}

async function setSetting(key: BoolSettingKey, value: boolean) {
  settings.value[key] = value
  if (key === 'dark') applyTheme()
  await saveSettings(false)
  if (key === 'alwaysOnTop') {
    try {
      await api.setAlwaysOnTop(value)
    } catch (error) {
      showError(error)
    }
  }
  if (
    key === 'mergeDesktopBackground' ||
    key === 'scan32Bit' ||
    key === 'hideSysStoreItems'
  ) {
    if (globalSearch.value) {
      await runGlobalSearch()
    } else {
      await loadScene(selectedUid.value ?? undefined)
    }
  }
}

function toggleTheme() {
  void setSetting('dark', !settings.value.dark)
}

async function doElevate() {
  try {
    await api.elevate()
    ElMessage.success('已请求管理员权限；接受 UAC 后请关闭当前窗口并使用新实例')
  } catch (error) {
    showError(error)
  }
}

async function openSendTo() {
  try {
    await api.openSendTo()
  } catch (error) {
    showError(error)
  }
}

async function openWinX() {
  try {
    await api.openWinX()
  } catch (error) {
    showError(error)
  }
}

async function openConfigDir() {
  try {
    await api.openConfigDir()
  } catch (error) {
    showError(error)
  }
}

async function backupRegistry(uid?: string) {
  backupLoading.value = true
  try {
    const result = await api.backupRegistry(uid ?? null)
    const failed = result.failed > 0 ? `，${result.failed} 项失败` : ''
    const detail =
      result.failed > 0
        ? `\n\n失败示例：\n${result.errors.slice(0, 3).join('\n')}`
        : ''
    try {
      await ElMessageBox.confirm(
        `已导出 ${result.exported} 项注册表${failed}。${detail}\n\n备份目录：${result.directory}`,
        '注册表备份完成',
        {
          type: result.failed > 0 ? 'warning' : 'success',
          confirmButtonText: '打开目录',
          cancelButtonText: '关闭',
        },
      )
      await api.openPath(result.directory)
    } catch {
      // User closed the dialog; the backup is already complete.
    }
  } catch (error) {
    showError(error)
  } finally {
    backupLoading.value = false
  }
}

async function openDesktopReg() {
  try {
    await api.openRegeditPath('HKEY_CLASSES_ROOT\\DesktopBackground')
  } catch (error) {
    showError(error)
  }
}

async function openCurrentReg() {
  const path =
    selectedItem.value?.physicalPaths[0] ??
    'HKEY_CLASSES_ROOT\\DesktopBackground'
  try {
    await api.openRegeditPath(path)
  } catch (error) {
    showError(error)
  }
}

async function restartExplorer() {
  if (settings.value.confirmDelete) {
    try {
      await ElMessageBox.confirm(
        '将结束 explorer.exe 并重新启动它。未保存的窗口状态可能丢失。',
        '重启资源管理器',
        {
          type: 'warning',
          confirmButtonText: '重启',
          cancelButtonText: '取消',
        },
      )
    } catch {
      return
    }
  }
  try {
    await api.restartExplorer()
    ElMessage.success('资源管理器已重启')
  } catch (error) {
    showError(error)
  }
}

async function openUrl(url: string) {
  try {
    await api.openUrl(url)
  } catch (error) {
    showError(error)
  }
}

let searchTimer: ReturnType<typeof setTimeout> | undefined

function onSearchInput() {
  if (!globalSearch.value) return
  clearTimeout(searchTimer)
  searchTimer = setTimeout(() => {
    void runGlobalSearch()
  }, 220)
}

async function runGlobalSearch(refresh = false) {
  const seq = ++searchSeq
  searching.value = true
  try {
    const result = await api.searchAll(search.value, refresh)
    if (seq !== searchSeq) return
    searchHits.value = result.hits
    indexCount.value = result.indexed
    void loadIcons(result.hits)
  } catch (error) {
    if (seq === searchSeq) showError(error)
  } finally {
    if (seq === searchSeq) searching.value = false
  }
}

function onGlobalToggle(value: string | number | boolean) {
  globalSearch.value = Boolean(value)
  if (globalSearch.value) {
    selectedUid.value = null
    void runGlobalSearch()
  } else {
    searchSeq++
    searching.value = false
    searchHits.value = []
  }
}

async function jumpToHit(hit: SearchHitDto) {
  globalSearch.value = false
  search.value = ''
  menuFilter.value = 'all'
  tab.value = sceneTab(hit.scene)
  scene.value = hit.scene
  selectedUid.value = null
  await loadScene(hit.uid)
}

async function jumpToTarget(item: ItemDto) {
  if (!item.jumpScene) return
  if (item.jumpExtension) options.customExtension = item.jumpExtension
  if (item.jumpPerceivedType) options.perceivedType = item.jumpPerceivedType
  await selectScene(item.jumpScene)
}

function openAddShell() {
  addDialog.visible = true
  addDialog.kind = 'shell'
  addDialog.scene = scene.value
  addDialog.key = ''
  addDialog.text = ''
  addDialog.command = ''
  addDialog.icon = ''
}

function openAddShellEx() {
  addDialog.visible = true
  addDialog.kind = 'shellex'
  addDialog.scene = scene.value
  addDialog.rootIndex = 0
  addDialog.guid = ''
}

function openAddOpenWith() {
  addDialog.visible = true
  addDialog.kind = 'openwith'
  addDialog.scene = scene.value
  addDialog.path = ''
  addDialog.name = ''
}

async function openAddNew() {
  const value = await promptText(
    '新增“新建”菜单项',
    '扩展名',
    '',
    '例如 .md',
  )
  if (value === null) return
  try {
    applyCommandResult(await api.addNew(value))
  } catch (error) {
    showError(error)
  }
}

async function submitAddDialog() {
  try {
    let result: CommandResult
    if (addDialog.kind === 'shell') {
      result = await api.addShell(
        addDialog.scene,
        addDialog.key,
        addDialog.text,
        addDialog.command,
        addDialog.icon,
      )
    } else if (addDialog.kind === 'shellex') {
      const root = roots.value[addDialog.rootIndex]
      if (!root) throw new Error('当前场景没有可用的 ShellEx 注册位置')
      result = await api.addShellEx(addDialog.scene, root.path, addDialog.guid)
    } else {
      result = await api.addOpenWith(addDialog.path, addDialog.name)
    }
    addDialog.visible = false
    applyCommandResult(result)
  } catch (error) {
    showError(error)
  }
}

function displayDetail(item: ItemDto): string {
  if (settings.value.showFilePath && item.subtitle) {
    return item.subtitle.replaceAll('\n', ' ')
  }
  return item.sourceText
}

onMounted(async () => {
  try {
    meta.value = await api.getMeta()
    admin.value = meta.value.admin
    settings.value = await api.getSettings()
    applyTheme()
    try {
      await api.setAlwaysOnTop(settings.value.alwaysOnTop)
    } catch {
      // The window command is optional for older WebView2 runtimes.
    }
    await loadScene()
  } catch (error) {
    showError(error)
  }
})
</script>

<template>
  <el-container class="app-shell">
    <el-header class="app-header" height="auto">
      <div class="header-row">
        <div class="brand">
          <div class="brand-logo">
            <el-icon :size="22"><MenuIcon /></el-icon>
          </div>
          <div>
            <div class="brand-title">上下文菜单管理器</div>
            <div class="brand-sub">CONTEXT MENU MANAGER · TAURI EDITION</div>
          </div>
        </div>

        <el-segmented
          v-model="tab"
          :options="tabOptions"
          class="tabs"
          size="large"
          @change="onTabChange"
        />

        <div class="header-actions">
          <el-tag :type="admin ? 'success' : 'warning'" effect="dark" round>
            {{ admin ? '管理员' : '普通权限' }}
          </el-tag>
          <el-button v-if="!admin" size="small" @click="doElevate">提权</el-button>
          <el-tooltip :content="settings.dark ? '切换到浅色主题' : '切换到深色主题'">
            <el-button circle text @click="toggleTheme">
              <el-icon :size="18">
                <Sunny v-if="settings.dark" />
                <Moon v-else />
              </el-icon>
            </el-button>
          </el-tooltip>
          <el-tooltip content="重新扫描当前场景">
            <el-button circle text @click="refreshScene">
              <el-icon :size="18"><Refresh /></el-icon>
            </el-button>
          </el-tooltip>
        </div>
      </div>

      <div class="search-row">
        <el-input
          v-model="search"
          class="search-input"
          size="large"
          clearable
          :prefix-icon="Search"
          placeholder="搜索名称、命令、注册表路径或来源"
          @input="onSearchInput"
          @clear="onSearchInput"
        />
        <el-switch
          v-model="globalSearch"
          active-text="全局搜索"
          @change="onGlobalToggle"
        />
        <el-switch v-model="hideDisabled" active-text="隐藏已禁用" />
        <el-tag v-if="globalSearch" effect="plain">索引 {{ indexCount }} 项</el-tag>
      </div>
    </el-header>

    <el-container class="app-body">
      <el-aside width="214px" class="side">
        <el-scrollbar>
          <el-menu
            :default-active="scene"
            class="scene-menu"
            @select="onSceneMenuSelect"
          >
            <el-menu-item-group
              v-for="(group, groupIndex) in sceneGroups"
              :key="groupIndex"
              :title="group.title"
            >
              <el-menu-item
                v-for="item in group.scenes"
                :key="item.id"
                :index="item.id"
              >
                <span
                  class="scene-dot"
                  :style="{ background: categoryColor(item.tab) }"
                ></span>
                <span>{{ item.title }}</span>
              </el-menu-item>
            </el-menu-item-group>
          </el-menu>
        </el-scrollbar>
      </el-aside>

      <el-main class="main-pane">
        <template v-if="globalSearch">
          <div class="page-head">
            <div>
              <h2>全局搜索</h2>
              <p>跨场景匹配名称、命令、注册表路径与来源</p>
            </div>
            <div class="head-actions">
              <el-tag effect="plain">{{ visibleSearchHits.length }} 个结果</el-tag>
              <el-button :loading="searching" @click="runGlobalSearch(true)">
                重建索引
              </el-button>
            </div>
          </div>

          <div v-if="meta?.windows11" class="menu-filter-row">
            <span class="filter-label">菜单类型</span>
            <el-radio-group v-model="menuFilter" size="small">
              <el-radio-button value="all">全部</el-radio-button>
              <el-radio-button value="modern">
                Win11 新版 ({{ menuTypeCounts.modern }})
              </el-radio-button>
              <el-radio-button value="legacy">
                传统 ({{ menuTypeCounts.legacy }})
              </el-radio-button>
            </el-radio-group>
            <span class="filter-hint">
              Win11 新版位于一级右键菜单；传统项在“显示更多选项”中
            </span>
          </div>

          <el-empty
            v-if="!search.trim()"
            description="输入关键字后，将在所有常用场景中搜索，包含已禁用项"
          />
          <el-empty
            v-else-if="!searching && visibleSearchHits.length === 0"
            :description="
              searchHits.length > 0
                ? '当前菜单类型筛选下没有结果'
                : '没有搜索结果'
            "
          >
            <el-button v-if="menuFilter !== 'all'" @click="menuFilter = 'all'">
              显示全部类型
            </el-button>
          </el-empty>
          <el-scrollbar v-else v-loading="searching" class="item-scroll">
            <div
              v-for="hit in visibleSearchHits"
              :key="`${hit.scene}:${hit.uid}`"
              class="item-row"
              :class="{ disabled: !hit.enabled, 'search-hit': true }"
              @click="jumpToHit(hit)"
            >
              <ItemIcon :src="iconMap[hit.iconKey]" :enabled="hit.enabled" />
              <div class="item-main">
                <div class="item-name" :class="{ graphic: hit.isGraphic }">
                  {{ hit.name }}
                </div>
                <div class="item-meta">
                  <el-tag size="small" effect="plain">{{ sceneTitle(hit.scene) }}</el-tag>
                  <el-tag
                    v-if="meta?.windows11"
                    size="small"
                    :type="hit.modern ? 'primary' : 'info'"
                    effect="plain"
                  >
                    {{ hit.modern ? 'Win11 新版' : '传统' }}
                  </el-tag>
                  <el-tag
                    v-if="!hit.enabled"
                    size="small"
                    type="danger"
                    effect="plain"
                  >
                    已禁用
                  </el-tag>
                  <el-tag
                    v-if="hit.isGraphic"
                    size="small"
                    type="warning"
                    effect="plain"
                  >
                    显卡
                  </el-tag>
                  <span class="item-path">{{ hit.source }}</span>
                  <span class="item-path">{{ hit.detail }}</span>
                </div>
              </div>
            </div>
          </el-scrollbar>
        </template>

        <template v-else-if="scene === 'settings'">
          <div class="page-head">
            <div>
              <h2>程序设置</h2>
              <p>配置保存在 {{ meta?.configDir }}\config.ini</p>
            </div>
            <div class="head-actions">
              <el-button type="primary" @click="saveSettings(true)">保存设置</el-button>
            </div>
          </div>

          <el-scrollbar class="item-scroll">
            <el-card class="detail-card" shadow="never">
              <template #header><span class="card-title">界面</span></template>
              <div
                v-for="setting in uiSettings"
                :key="setting.key"
                class="setting-row"
              >
                <div>
                  <div class="setting-title">{{ setting.title }}</div>
                  <div class="setting-desc">{{ setting.desc }}</div>
                </div>
                <el-switch
                  :model-value="settings[setting.key]"
                  @update:model-value="(value: string | number | boolean) => setSetting(setting.key, Boolean(value))"
                />
              </div>
            </el-card>

            <el-card class="detail-card" shadow="never">
              <template #header><span class="card-title">扫描范围</span></template>
              <div
                v-for="setting in scanSettings"
                :key="setting.key"
                class="setting-row"
              >
                <div>
                  <div class="setting-title">{{ setting.title }}</div>
                  <div class="setting-desc">{{ setting.desc }}</div>
                </div>
                <el-switch
                  :model-value="settings[setting.key]"
                  @update:model-value="(value: string | number | boolean) => setSetting(setting.key, Boolean(value))"
                />
              </div>
            </el-card>

            <el-card class="detail-card" shadow="never">
              <template #header><span class="card-title">操作与权限</span></template>
              <div class="setting-row">
                <div>
                  <div class="setting-title">删除前确认</div>
                  <div class="setting-desc">删除注册表项或文件前弹出确认对话框</div>
                </div>
                <el-switch
                  :model-value="settings.confirmDelete"
                  @update:model-value="(value: string | number | boolean) => setSetting('confirmDelete', Boolean(value))"
                />
              </div>
              <div class="action-line">
                <el-button @click="openConfigDir">打开配置目录</el-button>
                <el-button @click="restartExplorer">重启资源管理器</el-button>
                <el-button @click="openDesktopReg">打开桌面背景注册表</el-button>
              </div>
              <el-divider />
              <div class="action-line" style="margin-top: 0">
                <el-tag :type="admin ? 'success' : 'warning'" effect="plain">
                  {{ meta?.hint ?? (admin ? '管理员模式' : '普通权限') }}
                </el-tag>
                <el-button v-if="!admin" type="primary" @click="doElevate">
                  以管理员身份重启
                </el-button>
              </div>
            </el-card>

            <el-card class="detail-card" shadow="never">
              <template #header><span class="card-title">注册表视图</span></template>
              <div class="muted" style="font-size: 11.5px; line-height: 1.65">
                逻辑 HKCR 路径会展开为三个物理位置：<br />
                • HKCU\Software\Classes（当前用户，优先级最高）<br />
                • HKLM\SOFTWARE\Classes（64 位视图）<br />
                • HKLM\SOFTWARE\Classes（32 位视图，即 WOW6432Node）<br /><br />
                ShellEx 的启用/禁用通过在同级 -ContextMenuHandlers 与
                ContextMenuHandlers 之间移动键实现；ShellNew 同理使用 -ShellNew。
              </div>
            </el-card>
          </el-scrollbar>
        </template>

        <template v-else-if="scene === 'about'">
          <el-scrollbar class="item-scroll">
            <el-card class="detail-card" shadow="never">
              <div class="about-hero">
                <div class="about-logo">
                  <el-icon :size="26"><MenuIcon /></el-icon>
                </div>
                <div>
                  <div class="hero-title">上下文菜单管理器 RS</div>
                  <div class="hero-tags">
                    <el-tag size="small" effect="plain">v{{ meta?.version }}</el-tag>
                    <el-tag size="small" type="info" effect="plain">Tauri + Vue 3</el-tag>
                    <el-tag size="small" type="success" effect="plain">
                      Windows 10 / 11
                    </el-tag>
                  </div>
                </div>
              </div>
              <p class="muted" style="font-size: 12px; line-height: 1.65; margin: 14px 0">
                基于 BluePointLilac/ContextMenuManager 的功能与行为，使用 Rust + Tauri
                重新实现。保留场景划分与启用/禁用逻辑，并新增跨场景搜索、显卡菜单自检和现代
                Web 界面。
              </p>
              <div class="action-line" style="margin-top: 0">
                <el-button type="primary" @click="selectScene('driverCheck')">
                  打开显卡菜单自检
                </el-button>
                <el-button @click="selectScene('desktop')">检查桌面背景</el-button>
                <el-button
                  link
                  type="primary"
                  @click="openUrl('https://github.com/BluePointLilac/ContextMenuManager')"
                >
                  原项目 GitHub
                </el-button>
              </div>
            </el-card>

            <el-card class="detail-card" shadow="never">
              <template #header><span class="card-title">显卡右键菜单修复</span></template>
              <div class="muted" style="font-size: 12px; line-height: 1.65">
                桌面空白处右键菜单实际上由 DesktopBackground 和
                Directory\Background 两部分组成。显卡驱动经常只注册在后者，或只写入
                32 位注册表视图。本程序在桌面场景中同时扫描两个位置，并在“显卡菜单自检”中按
                物理位置列出 Shell 与 ShellEx 项（包括已禁用项），可以直接启用或定位。
              </div>
            </el-card>

            <el-card class="detail-card" shadow="never">
              <template #header><span class="card-title">功能</span></template>
              <el-row :gutter="18">
                <el-col
                  v-for="(feature, index) in features"
                  :key="feature"
                  :span="12"
                >
                  <div class="feature-item">
                    <span
                      class="feature-dot"
                      :style="{ background: index % 2 === 0 ? '#4f6bed' : '#2dd4bf' }"
                    ></span>
                    <span>{{ feature }}</span>
                  </div>
                </el-col>
              </el-row>
            </el-card>

            <el-card class="detail-card" shadow="never">
              <template #header><span class="card-title">原项目</span></template>
              <el-link
                type="primary"
                @click="openUrl('https://github.com/BluePointLilac/ContextMenuManager')"
              >
                BluePointLilac/ContextMenuManager
              </el-link>
              <div class="muted" style="font-size: 11px; margin-top: 6px">
                原项目使用 C# / WinForms；本仓库已迁移为 Rust + Tauri + Vue 3，原 C# 代码已移除。
              </div>
            </el-card>
          </el-scrollbar>
        </template>

        <template v-else>
          <div class="page-head">
            <div>
              <h2>{{ currentScene?.title }}</h2>
              <p>{{ currentScene?.desc }}</p>
            </div>
            <div class="head-actions">
              <el-tag effect="plain">{{ filteredItems.length }} 项</el-tag>
              <el-switch
                v-if="scene === 'driverCheck'"
                v-model="graphicsOnly"
                active-text="仅显卡项"
              />
              <el-button type="primary" :icon="Refresh" :loading="loading" @click="refreshScene">
                重新扫描
              </el-button>
            </div>
          </div>

          <el-alert
            v-if="note"
            class="note-alert"
            :title="note"
            type="info"
            :closable="false"
            show-icon
          />

          <div v-if="meta?.windows11" class="menu-filter-row">
            <span class="filter-label">菜单类型</span>
            <el-radio-group v-model="menuFilter" size="small">
              <el-radio-button value="all">全部</el-radio-button>
              <el-radio-button value="modern">
                Win11 新版 ({{ menuTypeCounts.modern }})
              </el-radio-button>
              <el-radio-button value="legacy">
                传统 ({{ menuTypeCounts.legacy }})
              </el-radio-button>
            </el-radio-group>
            <span class="filter-hint">
              Win11 新版位于一级右键菜单；传统项在“显示更多选项”中
            </span>
          </div>

          <div class="scene-actions">
            <el-button
              v-if="scene === 'new'"
              type="primary"
              @click="openAddNew"
            >
              新增文件类型…
            </el-button>
            <el-button
              v-if="scene === 'openWith'"
              type="primary"
              @click="openAddOpenWith"
            >
              注册程序…
            </el-button>
            <el-button v-if="scene === 'sendTo'" @click="openSendTo">
              打开发送到文件夹
            </el-button>
            <el-button v-if="scene === 'winX'" @click="openWinX">
              打开 WinX 文件夹
            </el-button>
            <el-button v-if="canAddShell" type="primary" @click="openAddShell">
              新增 Shell 菜单项…
            </el-button>
            <el-button v-if="canAddShellEx" @click="openAddShellEx">
              新增 ShellEx 处理器…
            </el-button>
            <el-button @click="openCurrentReg">打开注册表编辑器</el-button>
            <el-button :loading="backupLoading" @click="backupRegistry()">
              备份注册表
            </el-button>
          </div>

          <el-card v-if="hasControls" class="control-card" shadow="never">
            <el-form v-if="scene === 'customExtension'" inline>
              <el-form-item label="扩展名">
                <el-input
                  v-model="options.customExtension"
                  style="width: 160px"
                  placeholder="例如 .txt"
                  @keyup.enter="loadScene()"
                />
              </el-form-item>
              <el-form-item>
                <el-button type="primary" @click="loadScene()">应用</el-button>
              </el-form-item>
              <div class="muted" style="font-size: 10.5px; align-self: center">
                同时扫描 UserChoice 关联 ProgId 与 SystemFileAssociations
              </div>
            </el-form>

            <el-form v-else-if="scene === 'perceivedType'" inline>
              <el-form-item label="感知类型">
                <el-select
                  v-model="options.perceivedType"
                  style="width: 180px"
                  @change="loadScene()"
                >
                  <el-option
                    v-for="value in ['Text', 'Image', 'Video', 'Audio', 'Document', 'Compressed']"
                    :key="value"
                    :label="value"
                    :value="value"
                  />
                </el-select>
              </el-form-item>
            </el-form>

            <el-form v-else-if="scene === 'directoryType'" inline>
              <el-form-item label="目录类型">
                <el-select
                  v-model="options.directoryType"
                  style="width: 180px"
                  @change="loadScene()"
                >
                  <el-option
                    v-for="value in ['Document', 'Image', 'Video', 'Audio', 'Compressed']"
                    :key="value"
                    :label="value"
                    :value="value"
                  />
                </el-select>
              </el-form-item>
            </el-form>

            <el-form v-else-if="scene === 'customRegPath'" inline>
              <el-form-item label="注册表路径">
                <el-input
                  v-model="options.customRegPath"
                  style="width: 340px"
                  placeholder="HKCR\Directory\Background"
                  @keyup.enter="loadScene()"
                />
              </el-form-item>
              <el-form-item>
                <el-button type="primary" @click="loadScene()">浏览</el-button>
              </el-form-item>
            </el-form>

            <el-form v-else-if="scene === 'menuAnalysis'" inline>
              <el-form-item label="文件或目录">
                <el-input
                  v-model="options.analysisPath"
                  style="width: 340px"
                  placeholder="粘贴一个文件或文件夹路径"
                  @keyup.enter="loadScene()"
                />
              </el-form-item>
              <el-form-item>
                <el-button type="primary" @click="loadScene()">分析</el-button>
              </el-form-item>
            </el-form>
          </el-card>

          <el-empty
            v-if="!loading && filteredItems.length === 0"
            description="没有匹配的菜单项"
          >
            <el-button v-if="search" @click="search = ''">清除搜索</el-button>
            <el-button v-if="settings.hideDisabled" @click="hideDisabled = false">
              显示已禁用项
            </el-button>
            <el-button v-if="menuFilter !== 'all'" @click="menuFilter = 'all'">
              显示全部类型
            </el-button>
          </el-empty>

          <el-scrollbar v-else v-loading="loading" class="item-scroll">
            <div
              v-for="item in filteredItems"
              :key="item.uid"
              class="item-row"
              :class="{ selected: selectedUid === item.uid, disabled: !item.enabled }"
              @click="selectItem(item)"
            >
              <ItemIcon :src="iconMap[item.iconKey]" :enabled="item.enabled" />
              <div class="item-main">
                <div class="item-name" :class="{ graphic: item.isGraphic }">
                  {{ item.name }}
                </div>
                <div class="item-meta">
                  <el-tag
                    v-if="meta?.windows11"
                    size="small"
                    :type="item.modern ? 'primary' : 'info'"
                    effect="plain"
                  >
                    {{ item.modern ? 'Win11 新版' : '传统' }}
                  </el-tag>
                  <el-tag
                    v-if="!item.enabled && !item.isGroup"
                    size="small"
                    type="danger"
                    effect="plain"
                  >
                    已禁用
                  </el-tag>
                  <el-tag
                    v-if="item.isGraphic"
                    size="small"
                    type="warning"
                    effect="plain"
                  >
                    显卡
                  </el-tag>
                  <el-tag
                    v-if="item.kind === 'ShellEx'"
                    size="small"
                    effect="plain"
                  >
                    ShellEx
                  </el-tag>
                  <el-tag
                    v-if="item.kind === 'Packaged'"
                    size="small"
                    type="success"
                    effect="plain"
                  >
                    打包应用
                  </el-tag>
                  <el-tag
                    v-if="item.hasSubmenu"
                    size="small"
                    type="info"
                    effect="plain"
                  >
                    子菜单
                  </el-tag>
                  <span class="item-path">{{ displayDetail(item) }}</span>
                </div>
              </div>
              <div class="item-action" @click.stop>
                <el-switch
                  v-if="item.canToggle && !item.isGroup"
                  :model-value="item.enabled"
                  @change="(value: string | number | boolean) => onSwitchChange(item, value)"
                />
                <el-tag v-else-if="item.isGroup" size="small" type="info" effect="plain">
                  分组
                </el-tag>
                <el-tag v-else size="small" type="success" effect="plain">只读</el-tag>
              </div>
            </div>
          </el-scrollbar>
        </template>
      </el-main>

      <el-aside v-if="showDetails" width="392px" class="detail-pane">
        <el-scrollbar>
          <div class="detail-head">
            详细信息
            <span>SELECTED ITEM</span>
          </div>

          <template v-if="selectedItem">
            <el-card class="detail-card hero-card" shadow="never">
              <div class="hero-line">
                <ItemIcon :src="iconMap[selectedItem.iconKey]" :size="40" />
                <div>
                  <div
                    class="hero-title"
                    :class="{ graphic: selectedItem.isGraphic }"
                  >
                    {{ selectedItem.name }}
                  </div>
                  <div class="hero-tags">
                    <el-tag size="small" effect="plain">
                      {{ selectedItem.kindLabel }}
                    </el-tag>
                    <el-tag
                      v-if="meta?.windows11"
                      size="small"
                      :type="selectedItem.modern ? 'primary' : 'info'"
                      effect="plain"
                    >
                      {{ selectedItem.modern ? 'Win11 新版菜单' : '传统菜单' }}
                    </el-tag>
                    <el-tag
                      size="small"
                      :type="selectedItem.enabled ? 'success' : 'danger'"
                      effect="plain"
                    >
                      {{ selectedItem.enabled ? '已启用' : '已禁用' }}
                    </el-tag>
                    <el-tag
                      v-if="selectedItem.isGraphic"
                      size="small"
                      type="warning"
                      effect="plain"
                    >
                      显卡相关
                    </el-tag>
                    <el-tag
                      v-if="selectedItem.protected"
                      size="small"
                      type="danger"
                      effect="plain"
                    >
                      受保护
                    </el-tag>
                    <el-tag
                      v-if="selectedItem.kind === 'Packaged'"
                      size="small"
                      type="success"
                      effect="plain"
                    >
                      打包应用
                    </el-tag>
                  </div>
                </div>
              </div>

              <el-alert
                v-if="selectedItem.note"
                :title="selectedItem.note"
                type="warning"
                :closable="false"
                show-icon
                style="margin-top: 10px"
              />

              <div class="action-line">
                <el-button
                  v-if="selectedItem.canToggle && !selectedItem.isGroup"
                  type="primary"
                  @click="toggleItem(selectedItem, !selectedItem.enabled)"
                >
                  {{ selectedItem.enabled ? '禁用此菜单项' : '启用此菜单项' }}
                </el-button>
                <el-button
                  v-if="selectedItem.jumpScene"
                  type="primary"
                  @click="jumpToTarget(selectedItem)"
                >
                  打开对应场景
                </el-button>
                <el-button
                  v-if="
                    selectedItem.canEdit &&
                    (selectedItem.kind === 'Shell' || selectedItem.kind === 'OpenWith')
                  "
                  @click="renameItem(selectedItem)"
                >
                  重命名
                </el-button>
                <el-button
                  v-if="selectedItem.kind === 'Shell'"
                  @click="editCommand(selectedItem)"
                >
                  修改命令
                </el-button>
                <el-button
                  v-if="selectedItem.kind === 'Shell'"
                  @click="editIcon(selectedItem)"
                >
                  修改图标
                </el-button>
                <el-button
                  v-if="selectedItem.physicalPaths.length > 0"
                  @click="openRegedit(selectedItem)"
                >
                  打开注册表
                </el-button>
                <el-button
                  v-if="selectedItem.physicalPaths.length > 0"
                  :loading="backupLoading"
                  @click="backupRegistry(selectedItem.uid)"
                >
                  导出注册表
                </el-button>
                <el-button
                  v-if="selectedItem.filePath"
                  @click="openFileLocation(selectedItem)"
                >
                  打开文件位置
                </el-button>
                <el-button
                  v-if="selectedItem.canDelete"
                  type="danger"
                  plain
                  @click="deleteItem(selectedItem)"
                >
                  删除
                </el-button>
              </div>
            </el-card>

            <el-card class="detail-card" shadow="never">
              <template #header><span class="card-title">基本信息</span></template>
              <div v-for="field in detailFields" :key="field.label" class="field">
                <div class="field-label">
                  {{ field.label }}
                  <el-button link size="small" :icon="CopyDocument" @click="copyText(field.value)">
                    复制
                  </el-button>
                </div>
                <div class="field-value" :class="{ mono: field.mono }">
                  {{ field.value }}
                </div>
              </div>
              <div v-if="selectedItem.rules.length > 0" class="field">
                <div class="field-label">策略值</div>
                <div
                  v-for="rule in selectedItem.rules"
                  :key="rule"
                  class="field-value mono"
                >
                  {{ rule }}
                </div>
              </div>
            </el-card>
          </template>

          <el-empty
            v-else
            description="未选择菜单项"
            :image-size="72"
          >
            <span class="muted" style="font-size: 11.5px">
              在左侧列表中点击一个项目，查看来源、命令与可执行操作。
            </span>
          </el-empty>
        </el-scrollbar>
      </el-aside>
    </el-container>

    <el-dialog
      v-model="addDialog.visible"
      :title="addTitle"
      width="520px"
      destroy-on-close
    >
      <el-form label-position="top">
        <template v-if="addDialog.kind === 'shell'">
          <el-form-item label="项名（注册表键名）">
            <el-input v-model="addDialog.key" placeholder="例如 MyMenu" />
          </el-form-item>
          <el-form-item label="显示文字">
            <el-input v-model="addDialog.text" placeholder="例如 用记事本打开" />
          </el-form-item>
          <el-form-item label="执行命令">
            <el-input
              v-model="addDialog.command"
              type="textarea"
              :rows="3"
              placeholder="%1 代表文件路径"
            />
          </el-form-item>
          <el-form-item label="图标（可选）">
            <el-input v-model="addDialog.icon" placeholder="例如 shell32.dll,3" />
          </el-form-item>
        </template>

        <template v-else-if="addDialog.kind === 'shellex'">
          <el-form-item label="注册位置">
            <el-select v-model="addDialog.rootIndex" style="width: 100%">
              <el-option
                v-for="(root, index) in roots"
                :key="`${root.path}:${index}`"
                :label="`${root.label} (${root.path})`"
                :value="index"
              />
            </el-select>
          </el-form-item>
          <el-form-item label="处理器 GUID">
            <el-input
              v-model="addDialog.guid"
              placeholder="{00000000-0000-0000-0000-000000000000}"
            />
          </el-form-item>
          <el-alert
            title="GUID 对应的 CLSID 必须已经在本机注册，否则资源管理器会忽略该处理器。"
            type="info"
            :closable="false"
            show-icon
          />
        </template>

        <template v-else>
          <el-form-item label="程序路径">
            <el-input v-model="addDialog.path" placeholder="C:\Windows\notepad.exe" />
          </el-form-item>
          <el-form-item label="显示名称（可选）">
            <el-input v-model="addDialog.name" placeholder="记事本" />
          </el-form-item>
          <el-alert
            title="请填写完整路径。注册后还需要在 Windows 设置中把文件类型关联到该程序。"
            type="info"
            :closable="false"
            show-icon
          />
        </template>
      </el-form>

      <template #footer>
        <el-button @click="addDialog.visible = false">取消</el-button>
        <el-button type="primary" @click="submitAddDialog">确定</el-button>
      </template>
    </el-dialog>
  </el-container>
</template>

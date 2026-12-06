<script setup lang="ts">
import { computed, onMounted, reactive, ref } from 'vue'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { ElMessage, ElMessageBox } from 'element-plus'
import { api } from './api'
import AboutView from './components/AboutView.vue'
import AddItemDialog from './components/AddItemDialog.vue'
import AppHeader from './components/AppHeader.vue'
import DetailsPanel from './components/DetailsPanel.vue'
import GlobalSearchView from './components/GlobalSearchView.vue'
import SceneView from './components/SceneView.vue'
import SettingsView from './components/SettingsView.vue'
import SidebarNav from './components/SidebarNav.vue'
import type {
  AddDialogState,
  CommandResult,
  IconHint,
  ItemDto,
  MetaDto,
  RootDto,
  ScanOptions,
  SearchHitDto,
  Settings,
  TabId,
} from './types'

type BoolSettingKey = Exclude<keyof Settings, never>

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

const addDialog = reactive<AddDialogState>({
  visible: false,
  kind: 'shell',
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

const currentScene = computed(() => meta.value?.scenes.find((s) => s.id === scene.value))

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
  const dark = settings.value.dark
  document.documentElement.classList.toggle('dark', dark)
  document.documentElement.classList.toggle('light', !dark)
  try {
    localStorage.setItem('cmm-theme', dark ? 'dark' : 'light')
  } catch {
    // Storage can be unavailable in restricted environments; the in-memory
    // theme still applies for this session.
  }
}

async function revealWindow() {
  try {
    const win = getCurrentWindow()
    await win.show()
    await win.setFocus()
  } catch {
    // Running outside Tauri (for example `pnpm dev` in a browser) has no
    // native window to reveal.
  }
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

onMounted(async () => {
  try {
    meta.value = await api.getMeta()
    admin.value = meta.value.admin
    settings.value = await api.getSettings()
    applyTheme()
    await revealWindow()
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
  <el-container class="app-shell is-vertical">
    <AppHeader
      v-model:tab="tab"
      v-model:search="search"
      v-model:global-search="globalSearch"
      v-model:hide-disabled="hideDisabled"
      :tabs="meta?.tabs ?? []"
      :admin="admin"
      :dark="settings.dark"
      :index-count="indexCount"
      @tab-change="onTabChange"
      @refresh="refreshScene"
      @elevate="doElevate"
      @toggle-theme="toggleTheme"
      @search-input="onSearchInput"
      @global-toggle="onGlobalToggle"
    />

    <el-container class="app-body">
      <SidebarNav
        :scenes="meta?.scenes ?? []"
        :active-scene="scene"
        @select="(sceneId) => void selectScene(sceneId)"
      />

      <el-main class="main-pane">
        <GlobalSearchView
          v-if="globalSearch"
          v-model="menuFilter"
          :search="search"
          :hits="visibleSearchHits"
          :total-hits="searchHits.length"
          :searching="searching"
          :windows11="meta?.windows11 ?? false"
          :counts="menuTypeCounts"
          :scenes="meta?.scenes ?? []"
          :icon-map="iconMap"
          @jump="jumpToHit"
          @rebuild="runGlobalSearch(true)"
        />

        <SettingsView
          v-else-if="scene === 'settings'"
          :settings="settings"
          :meta="meta"
          :admin="admin"
          @setting-change="setSetting"
          @save="saveSettings(true)"
          @open-config="openConfigDir"
          @restart="restartExplorer"
          @open-desktop-reg="openDesktopReg"
          @elevate="doElevate"
        />

        <AboutView
          v-else-if="scene === 'about'"
          :meta="meta"
          @open-driver-check="selectScene('driverCheck')"
          @open-desktop="selectScene('desktop')"
          @open-url="openUrl"
        />

        <SceneView
          v-else
          v-model:filter="menuFilter"
          v-model:graphics-only="graphicsOnly"
          :scene="scene"
          :title="currentScene?.title ?? ''"
          :desc="currentScene?.desc ?? ''"
          :items="filteredItems"
          :windows11="meta?.windows11 ?? false"
          :counts="menuTypeCounts"
          :note="note"
          :loading="loading"
          :search="search"
          :hide-disabled="settings.hideDisabled"
          :show-file-path="settings.showFilePath"
          :icon-map="iconMap"
          :selected-uid="selectedUid"
          :can-add-shell="canAddShell"
          :can-add-shell-ex="canAddShellEx"
          :has-controls="hasControls"
          :backup-loading="backupLoading"
          :options="options"
          @refresh="refreshScene"
          @select="selectItem"
          @toggle="toggleItem"
          @add-new="openAddNew"
          @add-open-with="openAddOpenWith"
          @open-send-to="openSendTo"
          @open-winx="openWinX"
          @add-shell="openAddShell"
          @add-shellex="openAddShellEx"
          @open-reg="openCurrentReg"
          @backup="backupRegistry()"
          @reload="loadScene()"
          @clear-search="search = ''"
          @show-disabled="hideDisabled = false"
        />
      </el-main>

      <DetailsPanel
        v-if="showDetails"
        :item="selectedItem"
        :windows11="meta?.windows11 ?? false"
        :icon-map="iconMap"
        :backup-loading="backupLoading"
        @toggle="(item) => toggleItem(item, !item.enabled)"
        @rename="renameItem"
        @command="editCommand"
        @icon="editIcon"
        @regedit="openRegedit"
        @file-location="openFileLocation"
        @export="(item) => backupRegistry(item.uid)"
        @delete="deleteItem"
        @jump="jumpToTarget"
      />
    </el-container>

    <AddItemDialog
      v-model:visible="addDialog.visible"
      :dialog="addDialog"
      :roots="roots"
      @submit="submitAddDialog"
    />
  </el-container>
</template>

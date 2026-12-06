<script setup lang="ts">
import { Refresh } from '@element-plus/icons-vue'
import ItemList from './ItemList.vue'
import MenuFilterBar from './MenuFilterBar.vue'
import SceneActionBar from './SceneActionBar.vue'
import type { ItemDto, ScanOptions } from '../types'
import type { MenuTypeCounts } from '../utils/scenes'

defineProps<{
  scene: string
  title: string
  desc: string
  items: ItemDto[]
  windows11: boolean
  counts: MenuTypeCounts
  note: string
  loading: boolean
  search: string
  hideDisabled: boolean
  showFilePath: boolean
  iconMap: Record<string, string>
  selectedUid: string | null
  canAddShell: boolean
  canAddShellEx: boolean
  hasControls: boolean
  backupLoading: boolean
  options: ScanOptions
}>()

const filter = defineModel<'all' | 'modern' | 'legacy'>('filter', { required: true })
const graphicsOnly = defineModel<boolean>('graphicsOnly', { required: true })

const emit = defineEmits<{
  (event: 'refresh'): void
  (event: 'select', item: ItemDto): void
  (event: 'toggle', item: ItemDto, enabled: boolean): void
  (event: 'add-new'): void
  (event: 'add-open-with'): void
  (event: 'open-send-to'): void
  (event: 'open-winx'): void
  (event: 'add-shell'): void
  (event: 'add-shellex'): void
  (event: 'open-reg'): void
  (event: 'backup'): void
  (event: 'reload'): void
  (event: 'clear-search'): void
  (event: 'show-disabled'): void
}>()
</script>

<template>
  <div class="page-head">
    <div>
      <h2>{{ title }}</h2>
      <p>{{ desc }}</p>
    </div>
    <div class="head-actions">
      <el-tag effect="plain">{{ items.length }} 项</el-tag>
      <el-switch
        v-if="scene === 'driverCheck'"
        v-model="graphicsOnly"
        active-text="仅显卡项"
      />
      <el-button type="primary" :icon="Refresh" :loading="loading" @click="emit('refresh')">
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

  <MenuFilterBar v-model="filter" :windows11="windows11" :counts="counts" />

  <SceneActionBar
    :scene="scene"
    :can-add-shell="canAddShell"
    :can-add-shell-ex="canAddShellEx"
    :backup-loading="backupLoading"
    @add-new="emit('add-new')"
    @add-open-with="emit('add-open-with')"
    @open-send-to="emit('open-send-to')"
    @open-winx="emit('open-winx')"
    @add-shell="emit('add-shell')"
    @add-shellex="emit('add-shellex')"
    @open-reg="emit('open-reg')"
    @backup="emit('backup')"
  />

  <el-card v-if="hasControls" class="control-card" shadow="never">
    <el-form v-if="scene === 'customExtension'" inline>
      <el-form-item label="扩展名">
        <el-input
          v-model="options.customExtension"
          style="width: 160px"
          placeholder="例如 .txt"
          @keyup.enter="emit('reload')"
        />
      </el-form-item>
      <el-form-item>
        <el-button type="primary" @click="emit('reload')">应用</el-button>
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
          @change="emit('reload')"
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
          @change="emit('reload')"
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
          @keyup.enter="emit('reload')"
        />
      </el-form-item>
      <el-form-item>
        <el-button type="primary" @click="emit('reload')">浏览</el-button>
      </el-form-item>
    </el-form>

    <el-form v-else-if="scene === 'menuAnalysis'" inline>
      <el-form-item label="文件或目录">
        <el-input
          v-model="options.analysisPath"
          style="width: 340px"
          placeholder="粘贴一个文件或文件夹路径"
          @keyup.enter="emit('reload')"
        />
      </el-form-item>
      <el-form-item>
        <el-button type="primary" @click="emit('reload')">分析</el-button>
      </el-form-item>
    </el-form>
  </el-card>

  <el-empty
    v-if="!loading && items.length === 0"
    description="没有匹配的菜单项"
  >
    <el-button v-if="search" @click="emit('clear-search')">清除搜索</el-button>
    <el-button v-if="hideDisabled" @click="emit('show-disabled')">
      显示已禁用项
    </el-button>
    <el-button v-if="filter !== 'all'" @click="filter = 'all'">显示全部类型</el-button>
  </el-empty>

  <ItemList
    v-else
    :items="items"
    :selected-uid="selectedUid"
    :show-file-path="showFilePath"
    :windows11="windows11"
    :icon-map="iconMap"
    :loading="loading"
    @select="emit('select', $event)"
    @toggle="(item, enabled) => emit('toggle', item, enabled)"
  />
</template>

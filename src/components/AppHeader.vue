<script setup lang="ts">
import { computed } from 'vue'
import {
  Menu as MenuIcon,
  Moon,
  Refresh,
  Search,
  Sunny,
} from '@element-plus/icons-vue'
import type { TabDto, TabId } from '../types'

const props = defineProps<{
  tabs: TabDto[]
  admin: boolean
  dark: boolean
  indexCount: number
}>()

const tab = defineModel<TabId>('tab', { required: true })
const search = defineModel<string>('search', { required: true })
const globalSearch = defineModel<boolean>('globalSearch', { required: true })
const hideDisabled = defineModel<boolean>('hideDisabled', { required: true })

const emit = defineEmits<{
  (event: 'tab-change', value: string | number | boolean): void
  (event: 'refresh'): void
  (event: 'elevate'): void
  (event: 'toggle-theme'): void
  (event: 'search-input'): void
  (event: 'global-toggle', value: string | number | boolean): void
}>()

const tabOptions = computed(() =>
  props.tabs.map((item) => ({ label: item.title, value: item.id })),
)
</script>

<template>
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
        @change="emit('tab-change', $event)"
      />

      <div class="header-actions">
        <el-tag :type="admin ? 'success' : 'warning'" effect="dark" round>
          {{ admin ? '管理员' : '普通权限' }}
        </el-tag>
        <el-button v-if="!admin" size="small" @click="emit('elevate')">提权</el-button>
        <el-tooltip :content="dark ? '切换到浅色主题' : '切换到深色主题'">
          <el-button circle text @click="emit('toggle-theme')">
            <el-icon :size="18">
              <Sunny v-if="dark" />
              <Moon v-else />
            </el-icon>
          </el-button>
        </el-tooltip>
        <el-tooltip content="重新扫描当前场景">
          <el-button circle text @click="emit('refresh')">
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
        @input="emit('search-input')"
        @clear="emit('search-input')"
      />
      <el-switch
        v-model="globalSearch"
        active-text="全局搜索"
        @change="emit('global-toggle', $event)"
      />
      <el-switch v-model="hideDisabled" active-text="隐藏已禁用" />
      <el-tag v-if="globalSearch" effect="plain">索引 {{ indexCount }} 项</el-tag>
    </div>
  </el-header>
</template>

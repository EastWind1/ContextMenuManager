<script setup lang="ts">
import type { MetaDto, Settings } from '../types'

type BoolKey = keyof Settings

defineProps<{
  settings: Settings
  meta: MetaDto | null
  admin: boolean
}>()

const emit = defineEmits<{
  (event: 'setting-change', key: BoolKey, value: boolean): void
  (event: 'save'): void
  (event: 'open-config'): void
  (event: 'restart'): void
  (event: 'open-desktop-reg'): void
  (event: 'elevate'): void
}>()

const uiSettings: { key: BoolKey; title: string; desc: string }[] = [
  { key: 'dark', title: '深色主题', desc: '在深色与浅色配色之间切换' },
  { key: 'alwaysOnTop', title: '窗口置顶', desc: '让管理器始终显示在其他窗口之上' },
  { key: 'showFilePath', title: '显示命令与路径', desc: '在列表第二行显示命令或文件路径' },
  { key: 'hideDisabled', title: '默认隐藏已禁用项', desc: '只显示当前启用的菜单项' },
]

const scanSettings: { key: BoolKey; title: string; desc: string }[] = [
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
</script>

<template>
  <div class="page-head">
    <div>
      <h2>程序设置</h2>
      <p>配置保存在 {{ meta?.configDir }}\config.ini</p>
    </div>
    <div class="head-actions">
      <el-button type="primary" @click="emit('save')">保存设置</el-button>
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
          @update:model-value="
            (value: string | number | boolean) =>
              emit('setting-change', setting.key, Boolean(value))
          "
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
          @update:model-value="
            (value: string | number | boolean) =>
              emit('setting-change', setting.key, Boolean(value))
          "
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
          @update:model-value="
            (value: string | number | boolean) =>
              emit('setting-change', 'confirmDelete', Boolean(value))
          "
        />
      </div>
      <div class="action-line">
        <el-button @click="emit('open-config')">打开配置目录</el-button>
        <el-button @click="emit('restart')">重启资源管理器</el-button>
        <el-button @click="emit('open-desktop-reg')">打开桌面背景注册表</el-button>
      </div>
      <el-divider />
      <div class="action-line" style="margin-top: 0">
        <el-tag :type="admin ? 'success' : 'warning'" effect="plain">
          {{ meta?.hint ?? (admin ? '管理员模式' : '普通权限') }}
        </el-tag>
        <el-button v-if="!admin" type="primary" @click="emit('elevate')">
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

<script setup lang="ts">
import { Menu as MenuIcon } from '@element-plus/icons-vue'
import type { MetaDto } from '../types'

defineProps<{
  meta: MetaDto | null
}>()

const emit = defineEmits<{
  (event: 'open-driver-check'): void
  (event: 'open-desktop'): void
  (event: 'open-url', url: string): void
}>()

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
</script>

<template>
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
        <el-button type="primary" @click="emit('open-driver-check')">
          打开显卡菜单自检
        </el-button>
        <el-button @click="emit('open-desktop')">检查桌面背景</el-button>
        <el-button
          link
          type="primary"
          @click="emit('open-url', 'https://github.com/BluePointLilac/ContextMenuManager')"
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
        @click="emit('open-url', 'https://github.com/BluePointLilac/ContextMenuManager')"
      >
        BluePointLilac/ContextMenuManager
      </el-link>
      <div class="muted" style="font-size: 11px; margin-top: 6px">
        原项目使用 C# / WinForms；本仓库已迁移为 Rust + Tauri + Vue 3，原 C# 代码已移除。
      </div>
    </el-card>
  </el-scrollbar>
</template>

<script setup lang="ts">
import type { MenuTypeCounts } from '../utils/scenes'

defineProps<{
  windows11: boolean
  counts: MenuTypeCounts
}>()

const filter = defineModel<'all' | 'modern' | 'legacy'>({ required: true })
</script>

<template>
  <div v-if="windows11" class="menu-filter-row">
    <span class="filter-label">菜单类型</span>
    <el-radio-group v-model="filter" size="small">
      <el-radio-button value="all">全部</el-radio-button>
      <el-radio-button value="modern">
        Win11 新版 ({{ counts.modern }})
      </el-radio-button>
      <el-radio-button value="legacy">
        传统 ({{ counts.legacy }})
      </el-radio-button>
    </el-radio-group>
    <span class="filter-hint">
      Win11 新版位于一级右键菜单；传统项在“显示更多选项”中
    </span>
  </div>
</template>

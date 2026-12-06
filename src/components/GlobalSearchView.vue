<script setup lang="ts">
import ItemIcon from './ItemIcon.vue'
import MenuFilterBar from './MenuFilterBar.vue'
import type { SceneDto, SearchHitDto } from '../types'
import type { MenuTypeCounts } from '../utils/scenes'
import { sceneTitle } from '../utils/scenes'

const props = defineProps<{
  search: string
  hits: SearchHitDto[]
  totalHits: number
  searching: boolean
  windows11: boolean
  counts: MenuTypeCounts
  scenes: SceneDto[]
  iconMap: Record<string, string>
}>()

const filter = defineModel<'all' | 'modern' | 'legacy'>({ required: true })

const emit = defineEmits<{
  (event: 'jump', hit: SearchHitDto): void
  (event: 'rebuild'): void
}>()
</script>

<template>
  <div class="page-head">
    <div>
      <h2>全局搜索</h2>
      <p>跨场景匹配名称、命令、注册表路径与来源</p>
    </div>
    <div class="head-actions">
      <el-tag effect="plain">{{ props.hits.length }} 个结果</el-tag>
      <el-button :loading="searching" @click="emit('rebuild')">
        重建索引
      </el-button>
    </div>
  </div>

  <MenuFilterBar
    v-model="filter"
    :windows11="windows11"
    :counts="counts"
  />

  <el-empty
    v-if="!search.trim()"
    description="输入关键字后，将在所有常用场景中搜索，包含已禁用项"
  />
  <el-empty
    v-else-if="!searching && hits.length === 0"
    :description="
      totalHits > 0 ? '当前菜单类型筛选下没有结果' : '没有搜索结果'
    "
  >
    <el-button v-if="filter !== 'all'" @click="filter = 'all'">
      显示全部类型
    </el-button>
  </el-empty>
  <el-scrollbar v-else v-loading="searching" class="item-scroll">
    <div
      v-for="hit in hits"
      :key="`${hit.scene}:${hit.uid}`"
      class="item-row search-hit"
      :class="{ disabled: !hit.enabled }"
      @click="emit('jump', hit)"
    >
      <ItemIcon :src="iconMap[hit.iconKey]" :enabled="hit.enabled" />
      <div class="item-main">
        <div class="item-name" :class="{ graphic: hit.isGraphic }">
          {{ hit.name }}
        </div>
        <div class="item-meta">
          <el-tag size="small" effect="plain">
            {{ sceneTitle(scenes, hit.scene) }}
          </el-tag>
          <el-tag
            v-if="windows11"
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

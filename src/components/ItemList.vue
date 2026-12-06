<script setup lang="ts">
import ItemIcon from './ItemIcon.vue'
import type { ItemDto } from '../types'
import { displayDetail } from '../utils/scenes'

defineProps<{
  items: ItemDto[]
  selectedUid: string | null
  showFilePath: boolean
  windows11: boolean
  iconMap: Record<string, string>
  loading: boolean
}>()

const emit = defineEmits<{
  (event: 'select', item: ItemDto): void
  (event: 'toggle', item: ItemDto, enabled: boolean): void
}>()

function toggle(item: ItemDto, value: string | number | boolean) {
  emit('toggle', item, Boolean(value))
}
</script>

<template>
  <el-scrollbar v-loading="loading" class="item-scroll">
    <div
      v-for="item in items"
      :key="item.uid"
      class="item-row"
      :class="{ selected: selectedUid === item.uid, disabled: !item.enabled }"
      @click="emit('select', item)"
    >
      <ItemIcon :src="iconMap[item.iconKey]" :enabled="item.enabled" />
      <div class="item-main">
        <div class="item-name" :class="{ graphic: item.isGraphic }">
          {{ item.name }}
        </div>
        <div class="item-meta">
          <el-tag
            v-if="windows11"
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
          <span class="item-path">{{ displayDetail(item, showFilePath) }}</span>
        </div>
      </div>
      <div class="item-action" @click.stop>
        <el-switch
          v-if="item.canToggle && !item.isGroup"
          :model-value="item.enabled"
          @change="toggle(item, $event)"
        />
        <el-tag v-else-if="item.isGroup" size="small" type="info" effect="plain">
          分组
        </el-tag>
        <el-tag v-else size="small" type="success" effect="plain">只读</el-tag>
      </div>
    </div>
  </el-scrollbar>
</template>

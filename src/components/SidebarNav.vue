<script setup lang="ts">
import { computed } from 'vue'
import type { SceneDto } from '../types'
import { categoryColor, groupTitle } from '../utils/scenes'

const props = defineProps<{
  scenes: SceneDto[]
  activeScene: string
}>()

const emit = defineEmits<{
  (event: 'select', sceneId: string): void
}>()

interface SceneGroup {
  title: string
  scenes: SceneDto[]
}

const groups = computed<SceneGroup[]>(() => {
  const result: SceneGroup[] = []
  let current: SceneGroup | null = null
  for (const scene of props.scenes) {
    if (!current || scene.groupStart) {
      current = { title: groupTitle(scene.id), scenes: [] }
      result.push(current)
    }
    current.scenes.push(scene)
  }
  return result
})
</script>

<template>
  <el-aside width="214px" class="side">
    <el-scrollbar>
      <el-menu
        :default-active="activeScene"
        class="scene-menu"
        @select="emit('select', $event)"
      >
        <el-menu-item-group
          v-for="(group, groupIndex) in groups"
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
</template>

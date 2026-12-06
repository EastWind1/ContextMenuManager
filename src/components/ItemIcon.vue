<script setup lang="ts">
import { Document } from '@element-plus/icons-vue'

withDefaults(
  defineProps<{
    src?: string | null
    enabled?: boolean
    size?: number
  }>(),
  {
    src: null,
    enabled: true,
    size: 28,
  },
)
</script>

<template>
  <div
    class="item-icon"
    :class="{ disabled: enabled === false }"
    :style="{ width: `${size}px`, height: `${size}px` }"
  >
    <img v-if="src" :src="src" alt="" />
    <el-icon v-else :size="Math.round(size * 0.72)">
      <Document />
    </el-icon>
  </div>
</template>

<style scoped>
.item-icon {
  flex: 0 0 auto;
  display: grid;
  place-items: center;
}

.item-icon img {
  width: 100%;
  height: 100%;
  object-fit: contain;
}

.item-icon.disabled {
  opacity: 0.45;
  filter: grayscale(1);
}

.item-icon :deep(.el-icon) {
  color: var(--el-text-color-placeholder);
}
</style>

<script setup lang="ts">
import { computed } from 'vue'
import { CopyDocument } from '@element-plus/icons-vue'
import { ElMessage } from 'element-plus'
import ItemIcon from './ItemIcon.vue'
import type { ItemDto } from '../types'

const props = defineProps<{
  item: ItemDto | null
  windows11: boolean
  iconMap: Record<string, string>
  backupLoading: boolean
}>()

const emit = defineEmits<{
  (event: 'toggle', item: ItemDto): void
  (event: 'rename', item: ItemDto): void
  (event: 'command', item: ItemDto): void
  (event: 'icon', item: ItemDto): void
  (event: 'regedit', item: ItemDto): void
  (event: 'file-location', item: ItemDto): void
  (event: 'export', item: ItemDto): void
  (event: 'delete', item: ItemDto): void
  (event: 'jump', item: ItemDto): void
}>()

const detailFields = computed(() => {
  const item = props.item
  if (!item) return []
  return [
    { label: '注册表路径', value: item.regPath, mono: true },
    { label: '执行命令', value: item.command ?? '', mono: true },
    { label: '物理位置', value: item.physicalPaths.join('\n'), mono: true },
    { label: '来源', value: item.sourceText, mono: false },
    { label: 'CLSID', value: item.guid ?? '', mono: true },
    { label: '关联文件', value: item.filePath ?? '', mono: true },
    { label: '项名', value: item.keyName, mono: false },
  ].filter((field) => field.value.trim().length > 0)
})

async function copyText(value: string) {
  try {
    await navigator.clipboard.writeText(value)
    ElMessage.success('已复制')
  } catch {
    ElMessage.warning('复制失败')
  }
}
</script>

<template>
  <el-aside width="392px" class="detail-pane">
    <el-scrollbar>
      <div class="detail-head">
        详细信息
        <span>SELECTED ITEM</span>
      </div>

      <template v-if="item">
        <el-card class="detail-card hero-card" shadow="never">
          <div class="hero-line">
            <ItemIcon :src="iconMap[item.iconKey]" :size="40" />
            <div>
              <div class="hero-title" :class="{ graphic: item.isGraphic }">
                {{ item.name }}
              </div>
              <div class="hero-tags">
                <el-tag size="small" effect="plain">
                  {{ item.kindLabel }}
                </el-tag>
                <el-tag
                  v-if="windows11"
                  size="small"
                  :type="item.modern ? 'primary' : 'info'"
                  effect="plain"
                >
                  {{ item.modern ? 'Win11 新版菜单' : '传统菜单' }}
                </el-tag>
                <el-tag
                  size="small"
                  :type="item.enabled ? 'success' : 'danger'"
                  effect="plain"
                >
                  {{ item.enabled ? '已启用' : '已禁用' }}
                </el-tag>
                <el-tag
                  v-if="item.isGraphic"
                  size="small"
                  type="warning"
                  effect="plain"
                >
                  显卡相关
                </el-tag>
                <el-tag
                  v-if="item.protected"
                  size="small"
                  type="danger"
                  effect="plain"
                >
                  受保护
                </el-tag>
                <el-tag
                  v-if="item.kind === 'Packaged'"
                  size="small"
                  type="success"
                  effect="plain"
                >
                  打包应用
                </el-tag>
              </div>
            </div>
          </div>

          <el-alert
            v-if="item.note"
            :title="item.note"
            type="warning"
            :closable="false"
            show-icon
            style="margin-top: 10px"
          />

          <div class="action-line">
            <el-button
              v-if="item.canToggle && !item.isGroup"
              type="primary"
              @click="emit('toggle', item)"
            >
              {{ item.enabled ? '禁用此菜单项' : '启用此菜单项' }}
            </el-button>
            <el-button
              v-if="item.jumpScene"
              type="primary"
              @click="emit('jump', item)"
            >
              打开对应场景
            </el-button>
            <el-button
              v-if="
                item.canEdit &&
                (item.kind === 'Shell' || item.kind === 'OpenWith')
              "
              @click="emit('rename', item)"
            >
              重命名
            </el-button>
            <el-button
              v-if="item.kind === 'Shell'"
              @click="emit('command', item)"
            >
              修改命令
            </el-button>
            <el-button
              v-if="item.kind === 'Shell'"
              @click="emit('icon', item)"
            >
              修改图标
            </el-button>
            <el-button
              v-if="item.physicalPaths.length > 0"
              @click="emit('regedit', item)"
            >
              打开注册表
            </el-button>
            <el-button
              v-if="item.physicalPaths.length > 0"
              :loading="backupLoading"
              @click="emit('export', item)"
            >
              导出注册表
            </el-button>
            <el-button
              v-if="item.filePath"
              @click="emit('file-location', item)"
            >
              打开文件位置
            </el-button>
            <el-button
              v-if="item.canDelete"
              type="danger"
              plain
              @click="emit('delete', item)"
            >
              删除
            </el-button>
          </div>
        </el-card>

        <el-card class="detail-card" shadow="never">
          <template #header><span class="card-title">基本信息</span></template>
          <div v-for="field in detailFields" :key="field.label" class="field">
            <div class="field-label">
              {{ field.label }}
              <el-button
                link
                size="small"
                :icon="CopyDocument"
                @click="copyText(field.value)"
              >
                复制
              </el-button>
            </div>
            <div class="field-value" :class="{ mono: field.mono }">
              {{ field.value }}
            </div>
          </div>
          <div v-if="item.rules.length > 0" class="field">
            <div class="field-label">策略值</div>
            <div
              v-for="rule in item.rules"
              :key="rule"
              class="field-value mono"
            >
              {{ rule }}
            </div>
          </div>
        </el-card>
      </template>

      <el-empty v-else description="未选择菜单项" :image-size="72">
        <span class="muted" style="font-size: 11.5px">
          在左侧列表中点击一个项目，查看来源、命令与可执行操作。
        </span>
      </el-empty>
    </el-scrollbar>
  </el-aside>
</template>

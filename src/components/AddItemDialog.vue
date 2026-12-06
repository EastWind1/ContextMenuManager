<script setup lang="ts">
import { computed } from 'vue'
import type { AddDialogState, RootDto } from '../types'

const visible = defineModel<boolean>('visible', { required: true })
const props = defineProps<{
  dialog: AddDialogState
  roots: RootDto[]
}>()

const emit = defineEmits<{
  (event: 'submit'): void
}>()

const title = computed(() => {
  if (props.dialog.kind === 'shell') return '新增 Shell 菜单项'
  if (props.dialog.kind === 'shellex') return '新增 ShellEx 处理器'
  return '注册“打开方式”程序'
})
</script>

<template>
  <el-dialog v-model="visible" :title="title" width="520px" destroy-on-close>
    <el-form label-position="top">
      <template v-if="dialog.kind === 'shell'">
        <el-form-item label="项名（注册表键名）">
          <el-input v-model="dialog.key" placeholder="例如 MyMenu" />
        </el-form-item>
        <el-form-item label="显示文字">
          <el-input v-model="dialog.text" placeholder="例如 用记事本打开" />
        </el-form-item>
        <el-form-item label="执行命令">
          <el-input
            v-model="dialog.command"
            type="textarea"
            :rows="3"
            placeholder="%1 代表文件路径"
          />
        </el-form-item>
        <el-form-item label="图标（可选）">
          <el-input v-model="dialog.icon" placeholder="例如 shell32.dll,3" />
        </el-form-item>
      </template>

      <template v-else-if="dialog.kind === 'shellex'">
        <el-form-item label="注册位置">
          <el-select v-model="dialog.rootIndex" style="width: 100%">
            <el-option
              v-for="(root, index) in roots"
              :key="`${root.path}:${index}`"
              :label="`${root.label} (${root.path})`"
              :value="index"
            />
          </el-select>
        </el-form-item>
        <el-form-item label="处理器 GUID">
          <el-input
            v-model="dialog.guid"
            placeholder="{00000000-0000-0000-0000-000000000000}"
          />
        </el-form-item>
        <el-alert
          title="GUID 对应的 CLSID 必须已经在本机注册，否则资源管理器会忽略该处理器。"
          type="info"
          :closable="false"
          show-icon
        />
      </template>

      <template v-else>
        <el-form-item label="程序路径">
          <el-input v-model="dialog.path" placeholder="C:\Windows\notepad.exe" />
        </el-form-item>
        <el-form-item label="显示名称（可选）">
          <el-input v-model="dialog.name" placeholder="记事本" />
        </el-form-item>
        <el-alert
          title="请填写完整路径。注册后还需要在 Windows 设置中把文件类型关联到该程序。"
          type="info"
          :closable="false"
          show-icon
        />
      </template>
    </el-form>

    <template #footer>
      <el-button @click="visible = false">取消</el-button>
      <el-button type="primary" @click="emit('submit')">确定</el-button>
    </template>
  </el-dialog>
</template>

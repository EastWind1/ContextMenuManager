<script setup lang="ts">
defineProps<{
  scene: string
  canAddShell: boolean
  canAddShellEx: boolean
  backupLoading: boolean
}>()

const emit = defineEmits<{
  (event: 'add-new'): void
  (event: 'add-open-with'): void
  (event: 'open-send-to'): void
  (event: 'open-winx'): void
  (event: 'add-shell'): void
  (event: 'add-shellex'): void
  (event: 'open-reg'): void
  (event: 'backup'): void
}>()
</script>

<template>
  <div class="scene-actions">
    <el-button v-if="scene === 'new'" type="primary" @click="emit('add-new')">
      新增文件类型…
    </el-button>
    <el-button
      v-if="scene === 'openWith'"
      type="primary"
      @click="emit('add-open-with')"
    >
      注册程序…
    </el-button>
    <el-button v-if="scene === 'sendTo'" @click="emit('open-send-to')">
      打开发送到文件夹
    </el-button>
    <el-button v-if="scene === 'winX'" @click="emit('open-winx')">
      打开 WinX 文件夹
    </el-button>
    <el-button v-if="canAddShell" type="primary" @click="emit('add-shell')">
      新增 Shell 菜单项…
    </el-button>
    <el-button v-if="canAddShellEx" @click="emit('add-shellex')">
      新增 ShellEx 处理器…
    </el-button>
    <el-button @click="emit('open-reg')">打开注册表编辑器</el-button>
    <el-button :loading="backupLoading" @click="emit('backup')">
      备份注册表
    </el-button>
  </div>
</template>

<script setup lang="ts">
/**
 * 发送/取消按钮：生成中变取消。
 */
import { Promotion, CircleClose } from "@element-plus/icons-vue";

defineProps<{
  generating: boolean;
  disabled: boolean;
}>();

const emit = defineEmits<{
  (e: "send"): void;
  (e: "cancel"): void;
}>();
</script>

<template>
  <el-tooltip v-if="generating" content="取消生成" placement="top" :show-after="300">
    <el-button type="danger" circle size="large" @click="emit('cancel')">
      <el-icon :size="18"><CircleClose /></el-icon>
    </el-button>
  </el-tooltip>
  <el-tooltip v-else content="发送（Ctrl+Enter）" placement="top" :show-after="300">
    <el-button
      type="primary"
      circle
      size="large"
      :disabled="disabled"
      @click="emit('send')"
    >
      <el-icon :size="18"><Promotion /></el-icon>
    </el-button>
  </el-tooltip>
</template>

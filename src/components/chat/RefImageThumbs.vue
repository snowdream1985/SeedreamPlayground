<script setup lang="ts">
/**
 * 参考图缩略图组：记录卡片内展示 + 输入区复用。
 * 文件缺失时显示占位并允许移除（仅 removable 模式）。
 */
import { convertFileSrc } from "@tauri-apps/api/core";
import { CircleClose, Picture } from "@element-plus/icons-vue";

const props = withDefaults(
  defineProps<{
    paths: string[];
    removable?: boolean;
    size?: number;
  }>(),
  { removable: false, size: 40 }
);

const emit = defineEmits<{ (e: "remove", path: string): void }>();

function src(path: string): string {
  return convertFileSrc(path);
}

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

function onError(e: Event): void {
  const el = e.target as HTMLImageElement;
  el.style.display = "none";
}
</script>

<template>
  <div class="flex flex-wrap gap-1.5">
    <div
      v-for="p in props.paths"
      :key="p"
      class="relative rounded-md overflow-hidden border border-gray-200 bg-gray-100 group shrink-0"
      :style="{ width: props.size + 'px', height: props.size + 'px' }"
      :title="fileName(p)"
    >
      <img
        :src="src(p)"
        class="w-full h-full object-cover"
        loading="lazy"
        @error="onError"
      />
      <div class="absolute inset-0 hidden items-center justify-center text-gray-300 -z-10">
        <el-icon :size="16"><Picture /></el-icon>
      </div>
      <button
        v-if="props.removable"
        class="absolute -top-1 -right-1 text-gray-500 hover:text-red-500 bg-white rounded-full opacity-0 group-hover:opacity-100 transition-opacity"
        @click.stop="emit('remove', p)"
      >
        <el-icon :size="14"><CircleClose /></el-icon>
      </button>
    </div>
  </div>
</template>

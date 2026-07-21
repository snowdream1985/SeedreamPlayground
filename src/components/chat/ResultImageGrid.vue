/**
 * 结果图横排栅格：含单图悬浮操作组（添加为参考图/下载/删除/收藏）、流式占位、失败态。
 */
<script setup lang="ts">
import { computed } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  Star,
  StarFilled,
  Download,
  Picture,
  Plus,
  Warning,
} from "@element-plus/icons-vue";
import type { GenerationRecord, ResultImage } from "@/types/models";

const props = defineProps<{
  record: GenerationRecord;
  generating?: boolean;
}>();

const emit = defineEmits<{
  (e: "preview", image: ResultImage): void;
  (e: "favorite", image: ResultImage): void;
  (e: "download", image: ResultImage): void;
  (e: "addRef", image: ResultImage): void;
}>();

const images = computed(() => props.record.results);

function src(img: ResultImage): string | null {
  if (img.localPath) return convertFileSrc(img.localPath);
  return null;
}

/** 竖图等高横排：用 aspect-ratio 保持各自比例 */
function aspectStyle(img: ResultImage): Record<string, string> {
  if (img.width && img.height) {
    return { aspectRatio: `${img.width} / ${img.height}` };
  }
  return { aspectRatio: "1 / 1" };
}
</script>

<template>
  <div class="flex gap-2 overflow-x-auto py-1">
    <div
      v-for="img in images"
      :key="img.id"
      class="relative h-48 rounded-lg overflow-hidden border border-gray-200 bg-gray-100 group shrink-0"
      :style="aspectStyle(img)"
    >
      <!-- 成功图 -->
      <template v-if="img.status === 'ok' && src(img)">
        <img
          :src="src(img)!"
          class="w-full h-full object-cover cursor-zoom-in"
          loading="lazy"
          @click="emit('preview', img)"
        />
        <!-- 悬浮操作组 -->
        <div
          class="absolute top-1.5 left-1.5 flex gap-1 opacity-0 group-hover:opacity-100 transition-opacity"
        >
          <el-tooltip content="添加为参考图" placement="bottom" :show-after="300">
            <button class="op-btn" @click.stop="emit('addRef', img)">
              <el-icon :size="13"><Plus /></el-icon>
            </button>
          </el-tooltip>
          <el-tooltip content="重新下载到本地" placement="bottom" :show-after="300">
            <button class="op-btn" @click.stop="emit('download', img)">
              <el-icon :size="13"><Download /></el-icon>
            </button>
          </el-tooltip>
        </div>
        <button
          class="absolute top-1.5 right-1.5 op-btn opacity-0 group-hover:opacity-100 transition-opacity"
          :class="{ '!opacity-100 text-amber-400': img.favorite }"
          @click.stop="emit('favorite', img)"
        >
          <el-icon :size="13">
            <StarFilled v-if="img.favorite" />
            <Star v-else />
          </el-icon>
        </button>
      </template>

      <!-- 下载中 / 等待 -->
      <template v-else-if="img.status === 'downloading' || img.status === 'pending'">
        <div class="w-full h-full flex flex-col items-center justify-center text-gray-400 gap-2">
          <el-icon class="is-loading" :size="20"><Picture /></el-icon>
          <span class="text-xs">{{ img.status === "downloading" ? "落盘保存中…" : "排队生成中…" }}</span>
        </div>
      </template>

      <!-- 失败 -->
      <template v-else>
        <div class="w-full h-full flex flex-col items-center justify-center text-red-400 gap-1.5 px-2">
          <el-icon :size="20"><Warning /></el-icon>
          <span class="text-xs text-center leading-tight line-clamp-3">{{ img.error || "生成失败" }}</span>
        </div>
      </template>
    </div>

    <!-- 流式追加占位（生成中且可能还有更多图）
    <div
      v-if="generating"
      class="relative h-48 w-32 rounded-lg border border-dashed border-gray-300 bg-gray-50 flex flex-col items-center justify-center text-gray-400 gap-2 shrink-0"
    >
      <el-icon class="is-loading" :size="18"><Picture /></el-icon>
      <span class="text-xs">生成中…</span>
    </div>
    -->
  </div>
</template>

<style scoped>
.op-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border-radius: 6px;
  background: rgba(255, 255, 255, 0.92);
  color: #4b5563;
  box-shadow: 0 1px 2px rgba(0, 0, 0, 0.15);
  transition: color 0.15s;
}
.op-btn:hover {
  color: #3b63f6;
}
</style>

<script setup lang="ts">
/**
 * 参考图缩略图组：按图片真实比例显示完整内容、可点击全屏预览、可移除。
 * 文件缺失时显示占位并允许移除（仅 removable 模式）。
 */
import { ref } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import { Close, Picture } from "@element-plus/icons-vue";

const props = withDefaults(
  defineProps<{
    paths: string[];
    removable?: boolean;
    /** 可拖拽排序 */
    sortable?: boolean;
    /** 缩略图高度（宽度按图片真实比例自适应） */
    size?: number;
  }>(),
  { removable: false, sortable: false, size: 40 }
);

const emit = defineEmits<{
  (e: "remove", path: string): void;
  (e: "reorder", paths: string[]): void;
}>();

/** 全屏预览的参考图路径 */
const previewPath = ref<string | null>(null);

/** 各图片真实宽高比（加载后获取） */
const ratios = ref<Record<string, number>>({});

function src(path: string): string {
  return convertFileSrc(path);
}

function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}

function onLoad(e: Event, path: string): void {
  const el = e.target as HTMLImageElement;
  if (el.naturalWidth && el.naturalHeight) {
    ratios.value[path] = el.naturalWidth / el.naturalHeight;
  }
}

function onError(e: Event): void {
  const el = e.target as HTMLImageElement;
  el.style.display = "none";
}

/** 高度固定，宽度按真实比例自适应；超宽图限制宽度上限（2倍高），超出居中裁剪 */
function thumbStyle(path: string): Record<string, string> {
  const h = props.size;
  const r = ratios.value[path] ?? 1;
  const w = Math.max(24, Math.min(Math.round(h * r), h * 2));
  return { width: w + "px", height: h + "px" };
}

// ===== 拖拽排序 =====
const dragIndex = ref<number | null>(null);
const dropIndex = ref<number | null>(null);
/** 刚完成拖拽时抑制 click 预览 */
let justDragged = false;

function onDragStart(e: DragEvent, i: number): void {
  dragIndex.value = i;
  justDragged = false;
  if (e.dataTransfer) {
    e.dataTransfer.effectAllowed = "move";
    // 某些浏览器必须 setData 才允许拖拽
    e.dataTransfer.setData("text/plain", String(i));
  }
}

function onDragOver(e: DragEvent, i: number): void {
  if (dragIndex.value === null) return;
  e.preventDefault();
  if (e.dataTransfer) e.dataTransfer.dropEffect = "move";
  dropIndex.value = i;
}

function onDrop(e: DragEvent, i: number): void {
  e.preventDefault();
  if (dragIndex.value === null || dragIndex.value === i) {
    dragIndex.value = null;
    dropIndex.value = null;
    return;
  }
  const arr = [...props.paths];
  const [moved] = arr.splice(dragIndex.value, 1);
  arr.splice(i, 0, moved);
  emit("reorder", arr);
  dragIndex.value = null;
  dropIndex.value = null;
  justDragged = true;
  setTimeout(() => (justDragged = false), 100);
}

function onDragEnd(): void {
  dragIndex.value = null;
  dropIndex.value = null;
}

function onThumbClick(path: string): void {
  if (justDragged) return;
  previewPath.value = path;
}
</script>

<template>
  <div class="flex flex-wrap gap-1.5">
    <div
      v-for="(p, i) in props.paths"
      :key="p"
      class="relative rounded-md overflow-hidden border bg-gray-100 group shrink-0 transition-shadow"
      :class="[
        sortable ? 'cursor-grab' : 'cursor-zoom-in',
        dragIndex === i ? 'opacity-40' : '',
        dropIndex === i && dragIndex !== null && dragIndex !== i
          ? 'border-brand-500 ring-2 ring-brand-300'
          : 'border-gray-200',
      ]"
      :style="thumbStyle(p)"
      :title="fileName(p)"
      :draggable="sortable"
      @click="onThumbClick(p)"
      @dragstart="onDragStart($event, i)"
      @dragover="onDragOver($event, i)"
      @drop="onDrop($event, i)"
      @dragend="onDragEnd"
    >
      <img
        :src="src(p)"
        class="w-full h-full object-cover pointer-events-none"
        loading="lazy"
        draggable="false"
        @load="onLoad($event, p)"
        @error="onError"
      />
      <div class="absolute inset-0 hidden items-center justify-center text-gray-300 -z-10">
        <el-icon :size="16"><Picture /></el-icon>
      </div>
      <!-- 删除按钮：容器内部右上角，放大尺寸 -->
      <button
        v-if="props.removable"
        class="del-btn absolute top-1 right-1 opacity-0 group-hover:opacity-100 transition-opacity"
        title="移除参考图"
        @click.stop="emit('remove', p)"
      >
        <el-icon :size="13"><Close /></el-icon>
      </button>
    </div>

    <!-- 全屏预览 -->
    <Teleport to="body">
      <div
        v-if="previewPath"
        class="fixed inset-0 z-[9999] bg-black/85 flex items-center justify-center cursor-zoom-out"
        @click="previewPath = null"
      >
        <img
          :src="src(previewPath)"
          class="max-w-[92vw] max-h-[92vh] object-contain rounded shadow-2xl cursor-default"
          :title="fileName(previewPath)"
          @click.stop
        />
        <button
          class="absolute top-4 right-4 w-9 h-9 rounded-full bg-white/15 hover:bg-white/25 text-white flex items-center justify-center transition-colors"
          title="关闭"
          @click="previewPath = null"
        >
          <el-icon :size="18"><Close /></el-icon>
        </button>
      </div>
    </Teleport>
  </div>
</template>

<style scoped>
.del-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 22px;
  height: 22px;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.95);
  color: #4b5563;
  box-shadow: 0 1px 3px rgba(0, 0, 0, 0.3);
  transition: color 0.15s, background 0.15s;
}
.del-btn:hover {
  color: #ef4444;
  background: #ffffff;
}
</style>

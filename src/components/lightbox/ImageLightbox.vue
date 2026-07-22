<script setup lang="ts">
/**
 * 灯箱全屏预览：左右切换（按钮 + 键盘 ←→）、ESC 关闭、收藏、下载、删除、添加为参考图。
 */
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { convertFileSrc } from "@tauri-apps/api/core";
import { ElMessage, ElMessageBox } from "element-plus";
import {
  ArrowLeft,
  ArrowRight,
  Close,
  Star,
  StarFilled,
  Download,
  Delete,
  Plus,
} from "@element-plus/icons-vue";
import { useUiStore } from "@/stores/ui";
import { useRecordsStore } from "@/stores/records";
import * as tauri from "@/services/tauri";

const ui = useUiStore();
const records = useRecordsStore();

const record = computed(() =>
  records.records.find((r) => r.id === ui.lightbox?.recordId)
);
const image = computed(() =>
  record.value?.results.find((i) => i.id === ui.lightbox?.imageId)
);

/** 可浏览图片（仅 ok 状态） */
const viewables = computed(() =>
  (record.value?.results ?? []).filter((i) => i.status === "ok" && i.localPath)
);
const currentIndex = computed(() =>
  viewables.value.findIndex((i) => i.id === ui.lightbox?.imageId)
);

const src = computed(() =>
  image.value?.localPath ? convertFileSrc(image.value.localPath) : null
);

// ===== 缩放 / 拖拽 =====
const scale = ref(1);
const tx = ref(0);
const ty = ref(0);
let dragging = false;
let lastX = 0;
let lastY = 0;
let moved = false;

function resetZoom(): void {
  scale.value = 1;
  tx.value = 0;
  ty.value = 0;
}

function onWheel(e: WheelEvent): void {
  const delta = e.deltaY > 0 ? -0.2 : 0.2;
  scale.value = Math.min(5, Math.max(0.3, scale.value + delta));
}

function onImgMouseDown(e: MouseEvent): void {
  dragging = true;
  moved = false;
  lastX = e.clientX;
  lastY = e.clientY;
}

function onWindowMouseMove(e: MouseEvent): void {
  if (!dragging) return;
  const dx = e.clientX - lastX;
  const dy = e.clientY - lastY;
  if (Math.abs(dx) + Math.abs(dy) > 3) moved = true;
  tx.value += dx;
  ty.value += dy;
  lastX = e.clientX;
  lastY = e.clientY;
}

function onWindowMouseUp(): void {
  dragging = false;
}

/** 拖拽后抑制 click 触发的关闭 */
function onImgClick(e: MouseEvent): void {
  if (moved) {
    e.stopPropagation();
    moved = false;
  }
}

// 切换图片时重置缩放
watch(
  () => ui.lightbox?.imageId,
  () => resetZoom()
);

onMounted(() => {
  window.addEventListener("mousemove", onWindowMouseMove);
  window.addEventListener("mouseup", onWindowMouseUp);
});
onBeforeUnmount(() => {
  window.removeEventListener("mousemove", onWindowMouseMove);
  window.removeEventListener("mouseup", onWindowMouseUp);
});

function close(): void {
  ui.closeLightbox();
}

function step(delta: number): void {
  const list = viewables.value;
  if (!record.value || list.length === 0) return;
  const next = (currentIndex.value + delta + list.length) % list.length;
  ui.openLightbox(record.value.id, list[next].id);
}

function onKeydown(e: KeyboardEvent): void {
  if (e.key === "Escape") close();
  else if (e.key === "ArrowLeft") step(-1);
  else if (e.key === "ArrowRight") step(1);
}

onMounted(() => window.addEventListener("keydown", onKeydown));
onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));

async function onFavorite(): Promise<void> {
  if (!record.value || !image.value) return;
  try {
    await records.toggleFavoriteImage(record.value.id, image.value.id);
  } catch (e) {
    ElMessage.error(`收藏失败：${String(e)}`);
  }
}

async function onDownload(): Promise<void> {
  if (!record.value || !image.value) return;
  try {
    const path = await tauri.downloadImage(record.value.id, image.value.id);
    image.value.localPath = path;
    ElMessage.success("已重新保存到本地目录");
  } catch (e) {
    ElMessage.error(`下载失败：${String(e)}`);
  }
}

function onAddRef(): void {
  if (!image.value?.localPath) return;
  const max = ui.caps.maxRefImages;
  if (ui.draftRefImages.length >= max) {
    ElMessage.warning(`当前模型最多支持 ${max} 张参考图`);
    return;
  }
  if (!ui.draftRefImages.includes(image.value.localPath)) {
    ui.draftRefImages.push(image.value.localPath);
    // 记录来源会话：全部记录视图下发送时归入该会话而非新建
    if (record.value) ui.refSourceSessionId = records.sessionIdOf(record.value);
    ElMessage.success("已添加为参考图");
  }
  close();
}

async function onDelete(): Promise<void> {
  if (!record.value) return;
  try {
    await ElMessageBox.confirm(
      "删除后仅移除该条记录，不会删除已保存到本地的图片文件。",
      "删除记录",
      { confirmButtonText: "删除", cancelButtonText: "取消", type: "warning", center: true }
    );
  } catch {
    return;
  }
  try {
    await records.remove(record.value.id);
    close();
    ElMessage.success("记录已删除");
  } catch (e) {
    ElMessage.error(`删除失败：${String(e)}`);
  }
}
</script>

<template>
  <Teleport to="body">
    <div
      v-if="ui.lightbox && image"
      class="fixed inset-0 z-[2000] bg-black/85 flex items-center justify-center"
      @click.self="close"
    >
      <!-- 关闭 -->
      <button class="absolute top-4 right-4 lb-btn" @click="close">
        <el-icon :size="20"><Close /></el-icon>
      </button>

      <!-- 左右切换 -->
      <button
        v-if="viewables.length > 1"
        class="absolute left-4 top-1/2 -translate-y-1/2 lb-btn"
        @click="step(-1)"
      >
        <el-icon :size="24"><ArrowLeft /></el-icon>
      </button>
      <button
        v-if="viewables.length > 1"
        class="absolute right-4 top-1/2 -translate-y-1/2 lb-btn"
        @click="step(1)"
      >
        <el-icon :size="24"><ArrowRight /></el-icon>
      </button>

      <!-- 图片（滚轮缩放、拖拽平移、双击切换 1x/2x） -->
      <img
        v-if="src"
        :src="src"
        class="max-w-[86vw] max-h-[82vh] object-contain rounded-md shadow-2xl select-none"
        :class="scale === 1 ? 'cursor-zoom-in' : 'cursor-grab'"
        :style="{ transform: `translate(${tx}px, ${ty}px) scale(${scale})` }"
        :alt="record?.prompt ?? ''"
        draggable="false"
        @wheel.prevent="onWheel"
        @mousedown.prevent="onImgMouseDown"
        @click="onImgClick"
        @dblclick.stop="scale === 1 ? (scale = 2) : resetZoom()"
      />

      <!-- 缩放指示 -->
      <div
        v-if="scale !== 1"
        class="absolute top-4 left-1/2 -translate-x-1/2 px-2.5 py-1 rounded-full bg-black/60 text-xs text-gray-200 select-none cursor-pointer"
        title="点击重置缩放"
        @click="resetZoom"
      >
        {{ Math.round(scale * 100) }}%
      </div>

      <!-- 底部工具条 -->
      <div
        class="absolute bottom-5 left-1/2 -translate-x-1/2 flex items-center gap-2 px-4 py-2 rounded-full bg-black/60 backdrop-blur"
      >
        <span v-if="viewables.length > 1" class="text-xs text-gray-300 mr-1">
          {{ currentIndex + 1 }} / {{ viewables.length }}
        </span>
        <button class="lb-tool" title="添加为参考图" @click="onAddRef">
          <el-icon :size="16"><Plus /></el-icon>
        </button>
        <button class="lb-tool" title="重新下载" @click="onDownload">
          <el-icon :size="16"><Download /></el-icon>
        </button>
        <button
          class="lb-tool"
          :class="{ 'text-amber-400': image.favorite }"
          title="收藏"
          @click="onFavorite"
        >
          <el-icon :size="16">
            <StarFilled v-if="image.favorite" />
            <Star v-else />
          </el-icon>
        </button>
        <button class="lb-tool hover:!text-red-400" title="删除记录" @click="onDelete">
          <el-icon :size="16"><Delete /></el-icon>
        </button>
      </div>
    </div>
  </Teleport>
</template>

<style scoped>
.lb-btn {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 40px;
  height: 40px;
  border-radius: 999px;
  color: #e5e7eb;
  background: rgba(255, 255, 255, 0.08);
  transition: background 0.15s;
  z-index: 10;
}
.lb-btn:hover {
  background: rgba(255, 255, 255, 0.2);
}
.lb-tool {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 34px;
  height: 34px;
  border-radius: 999px;
  color: #e5e7eb;
  transition: background 0.15s;
}
.lb-tool:hover {
  background: rgba(255, 255, 255, 0.15);
}
</style>

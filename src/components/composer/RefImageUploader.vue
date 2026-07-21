<script setup lang="ts">
/**
 * 参考图选择/拖拽上传、张数与大小校验、单张移除。
 * 仅存本地绝对路径，不复制文件。
 * 文件拖入通过 Tauri onDragDropEvent 提供真实路径（dragDropEnabled=false）。
 */
import { onBeforeUnmount, onMounted, ref } from "vue";
import { ElMessage } from "element-plus";
import { Picture } from "@element-plus/icons-vue";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { REF_IMAGE_EXTENSIONS } from "@/constants/models";
import { useUiStore } from "@/stores/ui";
import { pickRefImages } from "@/services/tauri";
import { canAddRefImages } from "@/services/validation";
import RefImageThumbs from "@/components/chat/RefImageThumbs.vue";

const ui = useUiStore();

async function onPick(): Promise<void> {
  try {
    const paths = await pickRefImages();
    if (!paths.length) return;
    addPaths(paths);
  } catch (e) {
    ElMessage.error(`选择图片失败：${String(e)}`);
  }
}

function addPaths(paths: string[]): void {
  // 格式校验
  const ok = paths.filter((p) => {
    const ext = p.split(".").pop()?.toLowerCase() ?? "";
    return REF_IMAGE_EXTENSIONS.includes(ext);
  });
  if (ok.length < paths.length) {
    ElMessage.warning("部分文件格式不支持，已忽略（支持 jpeg/png/webp/bmp/tiff/gif/heic/heif）");
  }
  if (!ok.length) return;

  // 张数校验
  const check = canAddRefImages(ui.currentModel, ui.draftRefImages.length, ok.length);
  if (!check.valid) {
    ElMessage.warning(check.message);
    return;
  }

  const merged = [...ui.draftRefImages];
  for (const p of ok) {
    if (!merged.includes(p)) merged.push(p);
  }
  ui.draftRefImages = merged;
}

function onRemove(path: string): void {
  ui.draftRefImages = ui.draftRefImages.filter((p) => p !== path);
}

/** 文件拖入（Tauri 拖放事件，payload.paths 为真实绝对路径） */
let unlistenDrop: (() => void) | null = null;
const dragHover = ref(false);

onMounted(async () => {
  unlistenDrop = await getCurrentWebview().onDragDropEvent((event) => {
    const p = event.payload;
    if (p.type === "over") {
      dragHover.value = true;
    } else if (p.type === "leave") {
      dragHover.value = false;
    } else if (p.type === "drop") {
      dragHover.value = false;
      addPaths(p.paths);
    }
  });
});

onBeforeUnmount(() => {
  unlistenDrop?.();
});
</script>

<template>
  <div class="flex items-end gap-2" :class="{ 'drag-hover': dragHover }">
    <el-tooltip content="添加参考图（可多选/可拖入）" placement="top" :show-after="300">
      <button class="add-btn" title="添加参考图" @click="onPick">
        <el-icon :size="28"><Picture /></el-icon>
      </button>
    </el-tooltip>
    <RefImageThumbs
      v-if="ui.draftRefImages.length"
      :paths="ui.draftRefImages"
      removable
      sortable
      :size="96"
      @remove="onRemove"
      @reorder="(paths) => (ui.draftRefImages = paths)"
    />
  </div>
</template>

<style scoped>
.add-btn {
  width: 96px;
  height: 96px;
  border-radius: 8px;
  border: 1.5px dashed #d1d5db;
  background: #f9fafb;
  color: #9ca3af;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  transition: border-color 0.15s, color 0.15s, background 0.15s;
}
.add-btn:hover {
  border-color: #0ea5e9;
  color: #0ea5e9;
  background: #f0f9ff;
}
.drag-hover .add-btn {
  border-color: #0ea5e9;
  color: #0ea5e9;
  background: #e0f2fe;
}
</style>

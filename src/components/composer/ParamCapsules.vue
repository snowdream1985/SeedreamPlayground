<script setup lang="ts">
/**
 * 参数胶囊条：「生成组图▾」「2K|9:16▾」「2张▾」三胶囊 + 各自浮层。
 * 与 ParamsDrawer 共享 ui.draft。
 */
import { computed } from "vue";
import { ArrowDown } from "@element-plus/icons-vue";
import { ASPECT_RATIO_LABELS } from "@/constants/models";
import {
  SEQUENTIAL_MODE_LABELS,
  SEQUENTIAL_MODE_DESC,
  SEQUENTIAL_GUIDE_URL,
} from "@/constants/prompts";
import { mapTierRatioToSize } from "@/utils/size";
import { openUrl } from "@/services/tauri";
import { useUiStore } from "@/stores/ui";
import AspectRatioGrid from "@/components/params/AspectRatioGrid.vue";
import SizeInputs from "@/components/params/SizeInputs.vue";
import PromptTemplates from "./PromptTemplates.vue";
import type { AspectRatio, SequentialMode, SizeTier } from "@/types/models";

const ui = useUiStore();
const draft = computed(() => ui.draft);
const caps = computed(() => ui.caps);

// ===== 胶囊 1：组图 =====
const seqLabel = computed(() =>
  draft.value.sequentialMode === "off"
    ? "生成组图"
    : SEQUENTIAL_MODE_LABELS[draft.value.sequentialMode]
);
const sequentialModes: SequentialMode[] = ["off", "auto", "storybook", "comic"];

function pickSequential(m: SequentialMode): void {
  draft.value.sequentialMode = m;
}

// ===== 胶囊 2：尺寸 =====
const sizeLabel = computed(() => {
  const d = draft.value;
  const ratio = ASPECT_RATIO_LABELS[d.aspectRatio];
  if (d.explicitSize) return `${d.explicitSize.width}×${d.explicitSize.height}`;
  return `${d.sizeTier} | ${ratio}`;
});

function onTierChange(t: SizeTier): void {
  draft.value.sizeTier = t;
  syncSize();
}
function onRatioChange(r: AspectRatio): void {
  draft.value.aspectRatio = r;
  syncSize();
}
function syncSize(): void {
  if (draft.value.aspectRatio === "auto") {
    draft.value.explicitSize = null;
    return;
  }
  const mapped = mapTierRatioToSize(draft.value.sizeTier, draft.value.aspectRatio);
  if (mapped) draft.value.explicitSize = { width: mapped.width, height: mapped.height };
}

// ===== 胶囊 3：张数 =====
const showCount = computed(
  () => caps.value.supportsSequential && draft.value.sequentialMode !== "off"
);
const maxImagesMax = computed(() => Math.max(1, 15 - ui.draftRefImages.length));
</script>

<template>
  <div class="flex items-center gap-2">
    <!-- 组图胶囊 -->
    <el-popover v-if="caps.supportsSequential" placement="top-start" trigger="click" width="280">
      <template #reference>
        <button class="capsule" :class="{ 'capsule-active': draft.sequentialMode !== 'off' }">
          {{ seqLabel }}
          <el-icon :size="12"><ArrowDown /></el-icon>
        </button>
      </template>
      <div class="flex flex-col">
        <div class="flex items-center justify-between mb-2">
          <span class="text-sm font-medium text-gray-700">生成组图</span>
          <button
            class="text-xs text-brand-500 hover:underline"
            @click="openUrl(SEQUENTIAL_GUIDE_URL)"
          >
            📖 接入指南
          </button>
        </div>
        <button
          v-for="m in sequentialModes"
          :key="m"
          class="flex flex-col items-start px-3 py-2 rounded-lg text-left hover:bg-gray-50 transition-colors"
          :class="{ 'bg-brand-50': draft.sequentialMode === m }"
          @click="pickSequential(m)"
        >
          <span class="text-sm text-gray-800">{{ SEQUENTIAL_MODE_LABELS[m] }}</span>
          <span class="text-xs text-gray-400">{{ SEQUENTIAL_MODE_DESC[m] }}</span>
        </button>
      </div>
    </el-popover>

    <!-- 尺寸胶囊 -->
    <el-popover placement="top-start" trigger="click" width="300">
      <template #reference>
        <button class="capsule">
          {{ sizeLabel }}
          <el-icon :size="12"><ArrowDown /></el-icon>
        </button>
      </template>
      <div class="flex flex-col gap-4">
        <div>
          <div class="pop-title">分辨率</div>
          <el-segmented
            :model-value="draft.sizeTier"
            :options="caps.sizeTiers"
            block
            @update:model-value="onTierChange($event as SizeTier)"
          />
        </div>
        <div>
          <div class="pop-title">图片比例</div>
          <AspectRatioGrid
            :model-value="draft.aspectRatio"
            @update:model-value="onRatioChange"
          />
        </div>
        <div>
          <div class="pop-title">图片尺寸</div>
          <SizeInputs
            v-model="draft.explicitSize"
            :model="ui.currentModel"
            :aspect-ratio="draft.aspectRatio"
          />
        </div>
      </div>
    </el-popover>

    <!-- 张数胶囊 -->
    <el-popover v-if="showCount" placement="top-start" trigger="click" width="260">
      <template #reference>
        <button class="capsule">
          {{ draft.maxImages }} 张
          <el-icon :size="12"><ArrowDown /></el-icon>
        </button>
      </template>
      <div>
        <div class="pop-title">生成张数</div>
        <div class="flex items-center gap-3">
          <el-slider v-model="draft.maxImages" :min="1" :max="maxImagesMax" class="flex-1" />
          <el-input-number
            v-model="draft.maxImages"
            :min="1"
            :max="maxImagesMax"
            size="small"
            class="w-20"
          />
        </div>
        <p class="mt-2 text-xs text-gray-400">
          参考图 {{ ui.draftRefImages.length }} 张 + 生成 {{ draft.maxImages }} 张 ≤ 15
        </p>
      </div>
    </el-popover>

    <!-- 提示词模板（暂时隐藏） -->
    <PromptTemplates v-if="false" />
  </div>
</template>

<style scoped>
.capsule {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  padding: 4px 10px;
  font-size: 12px;
  color: #4b5563;
  background: #f3f4f6;
  border: 1px solid transparent;
  border-radius: 999px;
  transition: all 0.15s;
}
.capsule:hover {
  background: #e5e7eb;
}
.capsule-active {
  color: #3b63f6;
  background: #eef4ff;
  border-color: #bfd3fe;
}
.pop-title {
  font-size: 12px;
  font-weight: 600;
  color: #1f2329;
  margin-bottom: 6px;
}
</style>

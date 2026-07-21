<script setup lang="ts">
/**
 * 右侧参数抽屉：组图分段、分辨率、比例宫格、W/H 输入、张数滑块、联网开关、格式分段。
 * 直接读写 ui.draft，与输入区胶囊条共享同一份草稿。
 */
import { computed } from "vue";
import { SEQUENTIAL_MODE_LABELS } from "@/constants/prompts";
import { mapTierRatioToSize } from "@/utils/size";
import { useUiStore } from "@/stores/ui";
import AspectRatioGrid from "./AspectRatioGrid.vue";
import SizeInputs from "./SizeInputs.vue";
import type { AspectRatio, SequentialMode, SizeTier } from "@/types/models";

const ui = useUiStore();

const caps = computed(() => ui.caps);
const draft = computed(() => ui.draft);

const sequentialOptions: SequentialMode[] = ["off", "auto", "storybook", "comic"];

const isSequential = computed(() => draft.value.sequentialMode !== "off");

// ===== 比例 → 尺寸联动 =====
function onRatioChange(r: AspectRatio): void {
  draft.value.aspectRatio = r;
  syncSizeFromTierRatio();
}

function onTierChange(t: SizeTier): void {
  draft.value.sizeTier = t;
  syncSizeFromTierRatio();
}

/** 比例非 auto 时，按映射表联动出显式 W×H（供 UI 展示与校验）；auto 时回到档位模式 */
function syncSizeFromTierRatio(): void {
  if (draft.value.aspectRatio === "auto") {
    draft.value.explicitSize = null;
    return;
  }
  const mapped = mapTierRatioToSize(draft.value.sizeTier, draft.value.aspectRatio);
  if (mapped) {
    draft.value.explicitSize = { width: mapped.width, height: mapped.height };
  }
}

const maxImagesMax = computed(() =>
  Math.min(15, 15 - ui.draftRefImages.length)
);
</script>

<template>
  <el-drawer
    v-model="ui.drawerOpen"
    title="模型参数"
    direction="rtl"
    size="340px"
  >
    <div class="flex flex-col gap-6 px-1 pb-6">
      <!-- 生成组图（仅 lite） -->
      <section v-if="caps.supportsSequential">
        <h3 class="section-title">生成组图</h3>
        <div class="grid grid-cols-2 gap-1.5">
          <button
            v-for="m in sequentialOptions"
            :key="m"
            class="px-3 py-2 rounded-lg border text-sm transition-colors text-center"
            :class="
              draft.sequentialMode === m
                ? 'border-brand-500 bg-brand-50 text-brand-600 font-medium'
                : 'border-gray-200 text-gray-600 hover:border-gray-300'
            "
            @click="draft.sequentialMode = m"
          >
            {{ SEQUENTIAL_MODE_LABELS[m] }}
          </button>
        </div>
      </section>

      <!-- 分辨率 -->
      <section>
        <h3 class="section-title">分辨率</h3>
        <el-segmented
          :model-value="draft.sizeTier"
          :options="caps.sizeTiers"
          block
          @update:model-value="onTierChange($event as SizeTier)"
        />
      </section>

      <!-- 图片比例 -->
      <section>
        <h3 class="section-title">图片比例</h3>
        <AspectRatioGrid
          :model-value="draft.aspectRatio"
          @update:model-value="onRatioChange"
        />
      </section>

      <!-- 图片尺寸 -->
      <section>
        <h3 class="section-title">
          图片尺寸
          <span v-if="draft.aspectRatio === 'auto'" class="text-xs font-normal text-gray-400 ml-1">
            （比例选「智能」时按 {{ draft.sizeTier }} 档位生成）
          </span>
        </h3>
        <SizeInputs
          v-model="draft.explicitSize"
          :model="ui.currentModel"
          :aspect-ratio="draft.aspectRatio"
        />
      </section>

      <!-- 生成张数（仅 lite 组图） -->
      <section v-if="caps.supportsSequential && isSequential">
        <h3 class="section-title">
          生成张数
          <span class="text-xs font-normal text-gray-400 ml-1">
            （参考图 {{ ui.draftRefImages.length }} 张 + 生成 {{ draft.maxImages }} 张 ≤ 15）
          </span>
        </h3>
        <div class="flex items-center gap-3">
          <el-slider
            v-model="draft.maxImages"
            :min="1"
            :max="Math.max(1, maxImagesMax)"
            class="flex-1"
          />
          <el-input-number
            v-model="draft.maxImages"
            :min="1"
            :max="Math.max(1, maxImagesMax)"
            size="small"
            class="w-20"
          />
        </div>
      </section>

      <!-- 联网搜索（仅 lite） -->
      <section v-if="caps.supportsWebSearch" class="flex items-center justify-between">
        <div>
          <h3 class="section-title !mb-0">联网搜索</h3>
          <p class="text-xs text-gray-400 mt-0.5">提升内容时效性，会增加一定时延</p>
        </div>
        <el-switch v-model="draft.webSearch" />
      </section>

      <!-- 流式输出（仅 lite） -->
      <section v-if="caps.supportsStream" class="flex items-center justify-between">
        <div>
          <h3 class="section-title !mb-0">流式输出</h3>
          <p class="text-xs text-gray-400 mt-0.5">边生成边查看，逐张渲染结果图</p>
        </div>
        <el-switch v-model="draft.stream" />
      </section>

      <!-- 图片格式 -->
      <section>
        <h3 class="section-title">图片格式</h3>
        <el-segmented
          v-model="draft.outputFormat"
          :options="[
            { value: 'jpeg', label: 'JPEG' },
            { value: 'png', label: 'PNG' },
          ]"
          block
        />
      </section>
    </div>
  </el-drawer>
</template>

<style scoped>
.section-title {
  font-size: 13px;
  font-weight: 600;
  color: #1f2329;
  margin-bottom: 8px;
}
</style>

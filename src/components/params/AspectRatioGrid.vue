<script setup lang="ts">
/**
 * 3×3 比例宫格：智能/1:1/3:4/4:3/16:9/9:16/2:3/3:2/21:9。
 */
import { computed } from "vue";
import { ASPECT_RATIOS, ASPECT_RATIO_LABELS } from "@/constants/models";
import type { AspectRatio } from "@/types/models";

const props = defineProps<{ modelValue: AspectRatio }>();
const emit = defineEmits<{ (e: "update:modelValue", v: AspectRatio): void }>();

const current = computed(() => props.modelValue);

/** 宫格内小矩形示意（按真实比例缩放到 24×24 盒子内） */
function boxStyle(ratio: AspectRatio): Record<string, string> {
  if (ratio === "auto") return {};
  const [w, h] = ratio.split(":").map(Number);
  const r = w / h;
  let bw = 24;
  let bh = 24;
  if (r >= 1) bh = Math.max(6, Math.round(24 / r));
  else bw = Math.max(6, Math.round(24 * r));
  return { width: bw + "px", height: bh + "px" };
}
</script>

<template>
  <div class="grid grid-cols-3 gap-1.5">
    <button
      v-for="r in ASPECT_RATIOS"
      :key="r"
      class="flex flex-col items-center justify-center gap-1 h-14 rounded-lg border text-xs transition-colors"
      :class="
        current === r
          ? 'border-brand-500 bg-brand-50 text-brand-600'
          : 'border-gray-200 text-gray-500 hover:border-gray-300'
      "
      @click="emit('update:modelValue', r)"
    >
      <span
        v-if="r !== 'auto'"
        class="block rounded-[3px] border-2 border-current"
        :style="boxStyle(r)"
      ></span>
      <span v-else class="text-base leading-none">✨</span>
      <span>{{ ASPECT_RATIO_LABELS[r] }}</span>
    </button>
  </div>
</template>

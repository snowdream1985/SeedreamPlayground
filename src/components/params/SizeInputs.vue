<script setup lang="ts">
/**
 * W/H 输入 + 联动锁定 + 即时校验错误提示。
 * 启用显式尺寸（非 auto）后，W/H 任一修改按比例联动另一侧。
 */
import { computed, ref, watch } from "vue";
import { Lock, Unlock } from "@element-plus/icons-vue";
import { validateExplicitSize } from "@/utils/size";
import type { ExplicitSize, ModelId } from "@/types/models";

const props = defineProps<{
  modelValue: ExplicitSize | null;
  model: ModelId;
  /** 当前比例（auto 时无锁定基准） */
  aspectRatio: string;
}>();
const emit = defineEmits<{ (e: "update:modelValue", v: ExplicitSize | null): void }>();

const linked = ref(true);

const width = computed({
  get: () => props.modelValue?.width ?? 0,
  set: (w: number) => update("w", w),
});
const height = computed({
  get: () => props.modelValue?.height ?? 0,
  set: (h: number) => update("h", h),
});

const baseRatio = computed<number | null>(() => {
  if (props.aspectRatio !== "auto") {
    const [w, h] = props.aspectRatio.split(":").map(Number);
    if (w > 0 && h > 0) return w / h;
  }
  if (props.modelValue && props.modelValue.height > 0) {
    return props.modelValue.width / props.modelValue.height;
  }
  return null;
});

function update(changed: "w" | "h", val: number): void {
  if (!props.modelValue) return;
  let { width: w, height: h } = props.modelValue;
  if (changed === "w") {
    w = Math.round(val);
    if (linked.value && baseRatio.value && w > 0) {
      h = Math.max(1, Math.round(w / baseRatio.value));
    }
  } else {
    h = Math.round(val);
    if (linked.value && baseRatio.value && h > 0) {
      w = Math.max(1, Math.round(h * baseRatio.value));
    }
  }
  emit("update:modelValue", { width: w, height: h });
}

const error = computed(() => {
  if (!props.modelValue) return "";
  const v = validateExplicitSize(props.model, props.modelValue.width, props.modelValue.height);
  return v.valid ? "" : v.message;
});

watch(error, (e) => emitValidity(e));
function emitValidity(_e: string): void {
  // 供父组件感知校验态（通过 error 插槽/计算即可，这里保持简单）
}
</script>

<template>
  <div>
    <div class="flex items-center gap-2">
      <el-input-number
        v-model="width"
        :min="1"
        :max="8192"
        :step="16"
        :disabled="!modelValue"
        controls-position="right"
        class="flex-1"
        placeholder="宽"
      />
      <button
        class="text-gray-400 hover:text-brand-500 disabled:opacity-40"
        :disabled="!modelValue"
        :title="linked ? '解除宽高联动' : '锁定宽高联动'"
        @click="linked = !linked"
      >
        <el-icon :size="16">
          <Lock v-if="linked" />
          <Unlock v-else />
        </el-icon>
      </button>
      <el-input-number
        v-model="height"
        :min="1"
        :max="8192"
        :step="16"
        :disabled="!modelValue"
        controls-position="right"
        class="flex-1"
        placeholder="高"
      />
    </div>
    <p v-if="modelValue && error" class="mt-1.5 text-xs text-red-500 leading-tight">{{ error }}</p>
    <p v-else-if="modelValue" class="mt-1.5 text-xs text-gray-400">
      总像素 {{ (modelValue.width * modelValue.height).toLocaleString() }}
    </p>
  </div>
</template>

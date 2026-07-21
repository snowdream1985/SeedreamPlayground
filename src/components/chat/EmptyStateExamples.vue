<script setup lang="ts">
/**
 * P2-1 空态示例宫格：可折叠、点击回填提示词与参数（示例图用 CSS 渐变占位）。
 */
import { ref } from "vue";
import { ArrowUp, ArrowDown, Sunny } from "@element-plus/icons-vue";
import { EXAMPLES, PROMPT_GUIDE_URL, type ExampleItem } from "@/constants/prompts";
import { LS_EXAMPLES_COLLAPSED } from "@/constants/storage";
import { openUrl } from "@/services/tauri";

const emit = defineEmits<{ (e: "pick", example: ExampleItem): void }>();

const collapsed = ref(localStorage.getItem(LS_EXAMPLES_COLLAPSED) === "1");

function toggle(): void {
  collapsed.value = !collapsed.value;
  localStorage.setItem(LS_EXAMPLES_COLLAPSED, collapsed.value ? "1" : "0");
}

function onPick(ex: ExampleItem): void {
  emit("pick", ex);
}
</script>

<template>
  <div class="w-full max-w-4xl mx-auto">
    <div class="flex items-center gap-2 text-sm text-gray-500 select-none">
      <button class="flex items-center gap-1 hover:text-gray-700" @click="toggle">
        试试以下示例
        <el-icon :size="14">
          <ArrowUp v-if="!collapsed" />
          <ArrowDown v-else />
        </el-icon>
      </button>
      <div class="flex-1"></div>
      <button
        class="flex items-center gap-1 text-brand-500 hover:text-brand-600"
        @click="openUrl(PROMPT_GUIDE_URL)"
      >
        <el-icon :size="14"><Sunny /></el-icon>
        提示词指南
      </button>
    </div>

    <div v-show="!collapsed" class="mt-3 grid grid-cols-3 xl:grid-cols-6 gap-3">
      <button
        v-for="ex in EXAMPLES"
        :key="ex.id"
        class="group text-left rounded-xl overflow-hidden border border-gray-200 bg-white hover:border-brand-400 hover:shadow-md transition-all"
        @click="onPick(ex)"
      >
        <div class="h-24 w-full" :style="{ background: ex.gradient }"></div>
        <div class="p-2">
          <div class="text-xs font-medium text-gray-700">{{ ex.title }}</div>
          <div class="mt-0.5 text-xs text-gray-400 line-clamp-2 leading-tight">{{ ex.prompt }}</div>
        </div>
      </button>
    </div>
  </div>
</template>

<script setup lang="ts">
/**
 * 提示词模板库：保存常用提示词，一键回填到输入区。localStorage 持久化。
 */
import { ref } from "vue";
import { ElMessage } from "element-plus";
import { Collection, Delete } from "@element-plus/icons-vue";
import { LS_PROMPT_TEMPLATES } from "@/constants/storage";
import { useUiStore } from "@/stores/ui";

interface PromptTemplate {
  id: string;
  text: string;
  createdAt: number;
}

const ui = useUiStore();

const templates = ref<PromptTemplate[]>(load());

function load(): PromptTemplate[] {
  try {
    return JSON.parse(localStorage.getItem(LS_PROMPT_TEMPLATES) ?? "[]");
  } catch {
    return [];
  }
}

function persist(): void {
  localStorage.setItem(LS_PROMPT_TEMPLATES, JSON.stringify(templates.value));
}

/** 保存当前输入区提示词为模板 */
function saveCurrent(): void {
  const text = ui.draft.prompt.trim();
  if (!text) {
    ElMessage.warning("输入区没有可保存的提示词");
    return;
  }
  if (templates.value.some((t) => t.text === text)) {
    ElMessage.info("该提示词已存在");
    return;
  }
  templates.value.unshift({
    id: crypto.randomUUID(),
    text,
    createdAt: Date.now(),
  });
  persist();
  ElMessage.success("已保存为模板");
}

function apply(t: PromptTemplate): void {
  ui.draft.prompt = t.text;
  popoverVisible.value = false;
  ElMessage.success("模板已填入输入区");
}

function remove(t: PromptTemplate): void {
  templates.value = templates.value.filter((x) => x.id !== t.id);
  persist();
}

const popoverVisible = ref(false);
</script>

<template>
  <el-popover v-model:visible="popoverVisible" placement="top" :width="360" trigger="click">
    <template #reference>
      <button
        class="flex items-center gap-1 px-2.5 py-1 rounded-full border border-gray-200 text-xs text-gray-500 hover:border-brand-400 hover:text-brand-500 transition-colors"
        title="提示词模板"
      >
        <el-icon :size="13"><Collection /></el-icon>
        模板
      </button>
    </template>

    <div class="flex flex-col gap-2">
      <div class="flex items-center justify-between">
        <span class="text-sm font-medium">提示词模板</span>
        <el-button size="small" text type="primary" @click="saveCurrent">
          保存当前提示词
        </el-button>
      </div>

      <div v-if="templates.length === 0" class="py-6 text-center text-xs text-gray-400">
        暂无模板，点击"保存当前提示词"创建
      </div>

      <div v-else class="max-h-64 overflow-y-auto flex flex-col gap-1">
        <div
          v-for="t in templates"
          :key="t.id"
          class="group flex items-start gap-2 px-2 py-1.5 rounded hover:bg-gray-50 cursor-pointer"
          @click="apply(t)"
        >
          <div class="flex-1 text-xs text-gray-700 line-clamp-2 leading-5">{{ t.text }}</div>
          <button
            class="opacity-0 group-hover:opacity-100 text-gray-400 hover:text-red-500 transition-opacity shrink-0 mt-0.5"
            title="删除模板"
            @click.stop="remove(t)"
          >
            <el-icon :size="13"><Delete /></el-icon>
          </button>
        </div>
      </div>
    </div>
  </el-popover>
</template>

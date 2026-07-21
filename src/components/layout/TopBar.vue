<script setup lang="ts">
/**
 * 顶栏：Logo、模型切换、模型参数按钮、收藏过滤、模型/日期筛选、设置入口。
 */
import { computed } from "vue";
import { Setting, Sunny, Moon } from "@element-plus/icons-vue";
import { MODEL_CAPS } from "@/constants/models";
import { useRecordsStore } from "@/stores/records";
import { useUiStore } from "@/stores/ui";
import type { ModelId } from "@/types/models";

const ui = useUiStore();
const records = useRecordsStore();

const modelOptions = computed(() =>
  Object.values(MODEL_CAPS).map((c) => ({ value: c.id, label: c.label }))
);

function onModelChange(val: ModelId): void {
  ui.switchModel(val);
}

function onFilterChange(): void {
  void records.refresh();
}

const dateRangeValue = computed({
  get: () => records.dateRangeFilter,
  set: (v: [string, string] | null) => {
    records.dateRangeFilter = v;
    onFilterChange();
  },
});
</script>

<template>
  <header class="flex items-center gap-3 px-4 h-14 bg-white border-b border-gray-200 shrink-0">
    <!-- Logo -->
    <div class="flex items-center gap-2 font-semibold text-base text-gray-800 select-none">
      模型选择
    </div>

    <!-- 模型切换 -->
    <el-select
      :model-value="ui.currentModel"
      class="w-80 ml-2"
      size="default"
      @change="onModelChange"
    >
      <el-option
        v-for="opt in modelOptions"
        :key="opt.value"
        :value="opt.value"
        :label="opt.label"
      />
    </el-select>

    <!-- 模型参数 -->
    <el-button @click="ui.openDrawer()">
      <el-icon class="mr-1"><Setting /></el-icon>
      模型参数
    </el-button>

    <div class="flex-1"></div>

    <!-- 仅看收藏 -->
    <el-checkbox
      v-model="records.onlyFavorites"
      label="仅看收藏"
      @change="onFilterChange"
    />

    <!-- 模型筛选 -->
    <el-select
      v-model="records.modelFilter"
      class="w-72"
      placeholder="模型筛选-全部"
      clearable
      @change="onFilterChange"
    >
      <el-option
        v-for="opt in modelOptions"
        :key="opt.value"
        :value="opt.value"
        :label="opt.label"
      />
    </el-select>

    <!-- 日期范围筛选 -->
    <el-date-picker
      v-model="dateRangeValue"
      type="daterange"
      range-separator="至"
      start-placeholder="开始日期"
      end-placeholder="结束日期"
      value-format="YYYY-MM-DD"
      format="YYYY年MM月DD日"
      class="w-64"
      clearable
    />

    <!-- 深色模式切换 -->
    <el-button
      circle
      :title="ui.darkMode ? '切换为浅色模式' : '切换为深色模式'"
      @click="ui.toggleDark()"
    >
      <el-icon>
        <Sunny v-if="ui.darkMode" />
        <Moon v-else />
      </el-icon>
    </el-button>

    <!-- 设置入口 -->
    <el-button circle title="设置" @click="ui.openSettings()">
      <el-icon><Setting /></el-icon>
    </el-button>
  </header>
</template>

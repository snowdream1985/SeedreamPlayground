<script setup lang="ts">
/**
 * 左侧会话侧边栏：会话列表、新建、编辑标题、删除、选中过滤。
 */
import { computed, ref, watch } from "vue";
import { ElMessage, ElMessageBox } from "element-plus";
import { Plus, Edit, Delete, ChatDotRound } from "@element-plus/icons-vue";
import { useRecordsStore } from "@/stores/records";
import { formatTime } from "@/utils/format";
import type { GenerationRecord } from "@/types/models";

const records = useRecordsStore();

const props = defineProps<{
  /** 外部控制的选中会话 ID（null = 全部） */
  selected?: string | null;
}>();

const emit = defineEmits<{
  (e: "select", sessionId: string | null): void;
  (e: "new"): void;
}>();

/** 当前选中的会话 ID（null = 全部），与外部 prop 同步 */
const selectedId = ref<string | null>(props.selected ?? null);
watch(
  () => props.selected,
  (v) => {
    selectedId.value = v ?? null;
  }
);

/** 正在编辑的会话 ID */
const editingId = ref<string | null>(null);
const editingTitle = ref("");

const sessionList = computed(() => records.sessions);

function onSelect(id: string | null): void {
  selectedId.value = id;
  emit("select", id);
}

/** 会话中某条记录的状态指示（优先显示生成中） */
function sessionStatus(rec: GenerationRecord): string {
  const list = records.filterBySession(records.sessionIdOf(rec));
  if (list.some((r) => r.status === "generating")) return "generating";
  return rec.status;
}

function startEdit(rec: GenerationRecord): void {
  editingId.value = records.sessionIdOf(rec);
  editingTitle.value = rec.title || rec.prompt.slice(0, 20);
}

async function confirmEdit(rec: GenerationRecord): Promise<void> {
  const title = editingTitle.value.trim();
  if (!title) {
    ElMessage.warning("标题不能为空");
    return;
  }
  try {
    await records.renameSession(records.sessionIdOf(rec), title);
    ElMessage.success("标题已更新");
  } catch (e) {
    ElMessage.error(`重命名失败：${String(e)}`);
  } finally {
    editingId.value = null;
    editingTitle.value = "";
  }
}

function cancelEdit(): void {
  editingId.value = null;
  editingTitle.value = "";
}

async function onDelete(rec: GenerationRecord): Promise<void> {
  const sid = records.sessionIdOf(rec);
  const count = records.filterBySession(sid).length;
  try {
    await ElMessageBox.confirm(
      `确定删除会话「${rec.title || rec.prompt.slice(0, 20)}」吗？共 ${count} 条生成记录将被删除，已保存的图片不受影响。`,
      "删除会话",
      { confirmButtonText: "删除", cancelButtonText: "取消", type: "warning", center: true }
    );
  } catch {
    return;
  }
  try {
    await records.removeSession(sid);
    if (selectedId.value === sid) {
      onSelect(null);
    }
    ElMessage.success("会话已删除");
  } catch (e) {
    ElMessage.error(`删除失败：${String(e)}`);
  }
}

function onNewSession(): void {
  onSelect(null);
  emit("new");
}
</script>

<template>
  <aside class="w-64 shrink-0 bg-white border-r border-gray-200 flex flex-col h-full">
    <!-- 头部 -->
    <div class="flex items-center justify-between px-3 py-3 border-b border-gray-100">
      <span class="text-sm font-medium text-gray-700">会话列表</span>
      <el-button size="small" text @click="onNewSession">
        <el-icon><Plus /></el-icon>
      </el-button>
    </div>

    <!-- 全部记录 -->
    <div
      class="flex items-center gap-2 px-3 py-2.5 cursor-pointer hover:bg-gray-50 transition-colors"
      :class="{ 'bg-brand-50 text-brand-600': selectedId === null }"
      @click="onSelect(null)"
    >
      <el-icon :size="16"><ChatDotRound /></el-icon>
      <span class="text-sm flex-1">全部记录</span>
      <span class="text-xs text-gray-400">{{ records.records.length }}</span>
    </div>

    <!-- 会话列表 -->
    <div class="flex-1 overflow-y-auto">
      <div
        v-for="rec in sessionList"
        :key="records.sessionIdOf(rec)"
        class="group flex items-center gap-2 px-3 py-2.5 cursor-pointer hover:bg-gray-50 transition-colors"
        :class="{ 'bg-brand-50': selectedId === records.sessionIdOf(rec) }"
        @click="onSelect(records.sessionIdOf(rec))"
      >
        <!-- 状态指示点 -->
        <div
          class="w-2 h-2 rounded-full shrink-0"
          :class="{
            'bg-emerald-400': sessionStatus(rec) === 'done',
            'bg-amber-400': sessionStatus(rec) === 'partial_failed',
            'bg-red-400': sessionStatus(rec) === 'failed',
            'bg-gray-300': sessionStatus(rec) === 'cancelled',
            'bg-brand-400 animate-pulse': sessionStatus(rec) === 'generating',
          }"
        />

        <!-- 标题 / 编辑态 -->
        <div class="flex-1 min-w-0">
          <template v-if="editingId === records.sessionIdOf(rec)">
            <el-input
              v-model="editingTitle"
              size="small"
              autofocus
              @keyup.enter="confirmEdit(rec)"
              @keyup.esc="cancelEdit"
              @blur="confirmEdit(rec)"
            />
          </template>
          <template v-else>
            <div class="text-sm truncate" :class="{ 'text-brand-600 font-medium': selectedId === records.sessionIdOf(rec) }">
              {{ rec.title || rec.prompt.slice(0, 20) }}
            </div>
            <div class="text-xs text-gray-400 mt-0.5">{{ formatTime(rec.createdAt) }}</div>
          </template>
        </div>

        <!-- 操作按钮（hover 显示） -->
        <div
          v-if="editingId !== records.sessionIdOf(rec)"
          class="flex gap-0.5 opacity-0 group-hover:opacity-100 transition-opacity shrink-0"
        >
          <el-button size="small" text @click.stop="startEdit(rec)">
            <el-icon :size="13"><Edit /></el-icon>
          </el-button>
          <el-button size="small" text @click.stop="onDelete(rec)">
            <el-icon :size="13"><Delete /></el-icon>
          </el-button>
        </div>
      </div>

      <!-- 空态 -->
      <div v-if="sessionList.length === 0" class="px-3 py-8 text-center text-xs text-gray-400">
        暂无会话记录
      </div>
    </div>
  </aside>
</template>

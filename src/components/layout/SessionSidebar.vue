<script setup lang="ts">
/**
 * 左侧会话侧边栏：会话列表（后端聚合，含记录数）、新建、编辑标题、删除、导出、选中过滤。
 */
import { computed, ref, watch } from "vue";
import { ElMessage, ElMessageBox } from "element-plus";
import { Plus, Edit, Delete, ChatDotRound, FolderOpened, MoreFilled } from "@element-plus/icons-vue";
import { useRecordsStore } from "@/stores/records";
import { formatTime } from "@/utils/format";
import * as tauri from "@/services/tauri";
import type { SessionSummary } from "@/types/models";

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

const sessionList = computed(() => records.summaries);

function onSelect(id: string | null): void {
  selectedId.value = id;
  emit("select", id);
}

function displayTitle(s: SessionSummary): string {
  return s.title || s.prompt.slice(0, 20);
}

/** 当前打开操作菜单的会话 ID（菜单展开时保持"⋯"按钮可见） */
const openMenuId = ref<string | null>(null);

/** 操作菜单命令分发 */
function onCommand(cmd: string, s: SessionSummary): void {
  if (cmd === "export") void onExport(s);
  else if (cmd === "rename") startEdit(s);
  else if (cmd === "delete") void onDelete(s);
}

/** 会话状态指示（生成中优先） */
function statusOf(s: SessionSummary): string {
  return s.hasGenerating ? "generating" : s.lastStatus;
}

function startEdit(s: SessionSummary): void {
  editingId.value = s.sessionId;
  editingTitle.value = displayTitle(s);
}

async function confirmEdit(s: SessionSummary): Promise<void> {
  const title = editingTitle.value.trim();
  if (!title) {
    ElMessage.warning("标题不能为空");
    return;
  }
  try {
    await records.renameSession(s.sessionId, title);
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

async function onDelete(s: SessionSummary): Promise<void> {
  try {
    await ElMessageBox.confirm(
      `确定删除会话「${displayTitle(s)}」吗？共 ${s.count} 条生成记录将被删除，已保存的图片不受影响。`,
      "删除会话",
      { confirmButtonText: "删除", cancelButtonText: "取消", type: "warning", center: true }
    );
  } catch {
    return;
  }
  try {
    await records.removeSession(s.sessionId);
    if (selectedId.value === s.sessionId) {
      onSelect(null);
    }
    ElMessage.success("会话已删除");
  } catch (e) {
    ElMessage.error(`删除失败：${String(e)}`);
  }
}

/** 导出会话全部图片到选定目录 */
async function onExport(s: SessionSummary): Promise<void> {
  const dir = await tauri.pickDirectory();
  if (!dir) return;
  try {
    const count = await tauri.exportSessionImages(s.sessionId, dir);
    if (count > 0) ElMessage.success(`已导出 ${count} 张图片`);
    else ElMessage.warning("该会话没有可导出的图片");
  } catch (e) {
    ElMessage.error(`导出失败：${String(e)}`);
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
        v-for="s in sessionList"
        :key="s.sessionId"
        class="group flex items-center gap-2 px-3 py-2.5 cursor-pointer hover:bg-gray-50 transition-colors"
        :class="{ 'bg-brand-50': selectedId === s.sessionId }"
        @click="onSelect(s.sessionId)"
      >
        <!-- 状态指示点 -->
        <div
          class="w-2 h-2 rounded-full shrink-0"
          :class="{
            'bg-emerald-400': statusOf(s) === 'done',
            'bg-amber-400': statusOf(s) === 'partial_failed',
            'bg-red-400': statusOf(s) === 'failed',
            'bg-gray-300': statusOf(s) === 'cancelled',
            'bg-brand-400 animate-pulse': statusOf(s) === 'generating',
          }"
        />

        <!-- 标题 / 编辑态 -->
        <div class="flex-1 min-w-0">
          <template v-if="editingId === s.sessionId">
            <el-input
              v-model="editingTitle"
              size="small"
              autofocus
              @keyup.enter="confirmEdit(s)"
              @keyup.esc="cancelEdit"
              @blur="confirmEdit(s)"
            />
          </template>
          <template v-else>
            <div class="text-sm truncate" :class="{ 'text-brand-600 font-medium': selectedId === s.sessionId }">
              {{ displayTitle(s) }}
            </div>
            <div class="text-xs text-gray-400 mt-0.5">
              {{ formatTime(s.latestAt) }} · {{ s.count }} 条
            </div>
          </template>
        </div>

        <!-- 操作菜单（hover 显示"⋯"按钮，点击展开下拉） -->
        <div
          v-if="editingId !== s.sessionId"
          class="shrink-0 transition-opacity"
          :class="openMenuId === s.sessionId ? 'opacity-100' : 'opacity-0 group-hover:opacity-100'"
          @click.stop
        >
          <el-dropdown
            trigger="click"
            placement="bottom-end"
            @command="(cmd: string) => onCommand(cmd, s)"
            @visible-change="(v: boolean) => (openMenuId = v ? s.sessionId : null)"
          >
            <el-button size="small" text title="更多操作">
              <el-icon :size="15"><MoreFilled /></el-icon>
            </el-button>
            <template #dropdown>
              <el-dropdown-menu>
                <el-dropdown-item command="export" :icon="FolderOpened">导出图片</el-dropdown-item>
                <el-dropdown-item command="rename" :icon="Edit">重命名</el-dropdown-item>
                <el-dropdown-item command="delete">
                  <span class="flex items-center gap-1.5 text-red-500">
                    <el-icon :size="14"><Delete /></el-icon>删除会话
                  </span>
                </el-dropdown-item>
              </el-dropdown-menu>
            </template>
          </el-dropdown>
        </div>
      </div>

      <!-- 空态 -->
      <div v-if="sessionList.length === 0" class="px-3 py-8 text-center text-xs text-gray-400">
        暂无会话记录
      </div>
    </div>
  </aside>
</template>

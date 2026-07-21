<script setup lang="ts">
/**
 * 对话列表容器：滚动加载（触底加载更多）、空态示例宫格。
 */
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRecordsStore } from "@/stores/records";
import RecordCard from "./RecordCard.vue";
import EmptyStateExamples from "./EmptyStateExamples.vue";
import type { GenerationRecord, ResultImage } from "@/types/models";
import type { ExampleItem } from "@/constants/prompts";

const emit = defineEmits<{
  (e: "preview", record: GenerationRecord, image: ResultImage): void;
  (e: "regenerate", record: GenerationRecord): void;
  (e: "pickExample", example: ExampleItem): void;
}>();

const props = defineProps<{
  /** 当前选中的会话 ID，null 表示显示全部 */
  sessionId?: string | null;
  /** 是否为新建会话模式（显示空白创作界面） */
  newSession?: boolean;
}>();

const records = useRecordsStore();

const listRef = ref<HTMLElement | null>(null);

/** 根据会话过滤后的记录（会话模式按时间正序，旧在上新在下，类似聊天） */
const displayRecords = computed(() => {
  if (props.sessionId === undefined || props.sessionId === null) {
    return records.visibleRecords;
  }
  return [...records.filterBySession(props.sessionId)].sort(
    (a, b) => a.createdAt - b.createdAt
  );
});

/** 滚动到底部（会话模式：进入会话/新记录/状态变化时） */
function scrollToBottom(): void {
  void nextTick(() => {
    const el = listRef.value;
    if (el) el.scrollTop = el.scrollHeight;
  });
}

watch(
  () => [props.sessionId, displayRecords.value.length],
  () => {
    if (props.sessionId) scrollToBottom();
  },
  { immediate: true }
);

/** 新建会话模式下始终显示空态 */
const isEmpty = computed(
  () => props.newSession || (!records.loading && displayRecords.value.length === 0)
);

function onScroll(): void {
  const el = listRef.value;
  if (!el) return;
  // 触底 200px 内触发加载
  if (el.scrollTop + el.clientHeight >= el.scrollHeight - 200) {
    void records.loadMore();
  }
}

onMounted(() => {
  listRef.value?.addEventListener("scroll", onScroll, { passive: true });
});
onBeforeUnmount(() => {
  listRef.value?.removeEventListener("scroll", onScroll);
});
</script>

<template>
  <div ref="listRef" class="flex-1 overflow-y-auto px-4 py-4">
    <!-- 空态：标题 + 示例宫格 -->
    <div v-if="isEmpty" class="min-h-full flex flex-col items-center justify-center gap-8 py-10">
      <h1 class="text-2xl font-semibold text-gray-700">体验图片生成，让创意摇动</h1>
      <EmptyStateExamples @pick="emit('pickExample', $event)" />
    </div>

    <!-- 记录列表 -->
    <div v-else class="max-w-4xl mx-auto flex flex-col gap-4">
      <RecordCard
        v-for="rec in displayRecords"
        :key="rec.id"
        :record="rec"
        @preview="emit('preview', rec, $event)"
        @regenerate="emit('regenerate', $event)"
      />

      <div v-if="records.loading" class="py-3 text-center text-xs text-gray-400">
        加载中…
      </div>
      <div v-else-if="!records.hasMore" class="py-3 text-center text-xs text-gray-300 select-none">
        —— 没有更多记录了 ——
      </div>
    </div>
  </div>
</template>

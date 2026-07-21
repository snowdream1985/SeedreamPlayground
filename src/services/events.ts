/**
 * Tauri 事件监听封装 —— 统一订阅 generation / settings 事件。
 * 注意：Tauri 事件按 requestId 过滤在前端 handlers 内完成（事件为全局广播）。
 */
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  EVT_GENERATION_CANCELLED,
  EVT_GENERATION_COMPLETED,
  EVT_GENERATION_FAILED,
  EVT_GENERATION_IMAGE_FAILED,
  EVT_GENERATION_IMAGE_READY,
  EVT_GENERATION_PROGRESS,
  EVT_GENERATION_STARTED,
  EVT_SETTINGS_CHANGED,
} from "@/constants/storage";
import type {
  GenerationCancelledPayload,
  GenerationCompletedPayload,
  GenerationFailedPayload,
  GenerationProgressPayload,
  ImageFailedPayload,
  ImageReadyPayload,
  GenerationStartedPayload,
  SettingsChangedPayload,
} from "@/types/events";

export interface GenerationEventHandlers {
  onStarted?: (p: GenerationStartedPayload) => void;
  onProgress?: (p: GenerationProgressPayload) => void;
  onImageReady?: (p: ImageReadyPayload) => void;
  onImageFailed?: (p: ImageFailedPayload) => void;
  onCompleted?: (p: GenerationCompletedPayload) => void;
  onFailed?: (p: GenerationFailedPayload) => void;
  onCancelled?: (p: GenerationCancelledPayload) => void;
}

/**
 * 订阅全部 generation 事件（全局）。返回注销函数。
 * 调用方（records store）持有该函数，在 app 卸载时调用。
 */
export async function subscribeGenerationEvents(
  handlers: GenerationEventHandlers
): Promise<UnlistenFn> {
  const unlistens: UnlistenFn[] = [];

  if (handlers.onStarted) {
    unlistens.push(
      await listen<GenerationStartedPayload>(EVT_GENERATION_STARTED, (e) =>
        handlers.onStarted!(e.payload)
      )
    );
  }
  if (handlers.onProgress) {
    unlistens.push(
      await listen<GenerationProgressPayload>(EVT_GENERATION_PROGRESS, (e) =>
        handlers.onProgress!(e.payload)
      )
    );
  }
  if (handlers.onImageReady) {
    unlistens.push(
      await listen<ImageReadyPayload>(EVT_GENERATION_IMAGE_READY, (e) =>
        handlers.onImageReady!(e.payload)
      )
    );
  }
  if (handlers.onImageFailed) {
    unlistens.push(
      await listen<ImageFailedPayload>(EVT_GENERATION_IMAGE_FAILED, (e) =>
        handlers.onImageFailed!(e.payload)
      )
    );
  }
  if (handlers.onCompleted) {
    unlistens.push(
      await listen<GenerationCompletedPayload>(EVT_GENERATION_COMPLETED, (e) =>
        handlers.onCompleted!(e.payload)
      )
    );
  }
  if (handlers.onFailed) {
    unlistens.push(
      await listen<GenerationFailedPayload>(EVT_GENERATION_FAILED, (e) =>
        handlers.onFailed!(e.payload)
      )
    );
  }
  if (handlers.onCancelled) {
    unlistens.push(
      await listen<GenerationCancelledPayload>(EVT_GENERATION_CANCELLED, (e) =>
        handlers.onCancelled!(e.payload)
      )
    );
  }

  return () => {
    for (const u of unlistens) u();
  };
}

/** 订阅设置变更广播 */
export async function subscribeSettingsChanged(
  handler: (p: SettingsChangedPayload) => void
): Promise<UnlistenFn> {
  return listen<SettingsChangedPayload>(EVT_SETTINGS_CHANGED, (e) => handler(e.payload));
}

/**
 * 设置 Store：API Key 标记、保存目录、默认流式/格式。
 */
import { defineStore } from "pinia";
import { computed, ref } from "vue";
import * as tauri from "@/services/tauri";
import type { AppSettings, SaveSettingsInput } from "@/types/models";

export const useSettingsStore = defineStore("settings", () => {
  const settings = ref<AppSettings>({
    hasApiKey: false,
    saveDir: null,
    defaultStream: true,
    defaultFormat: "jpeg",
  });
  const loaded = ref(false);

  const hasApiKey = computed(() => settings.value.hasApiKey);
  const saveDir = computed(() => settings.value.saveDir);
  /** 是否已完成初始配置（Key + 目录） */
  const isConfigured = computed(
    () => settings.value.hasApiKey && !!settings.value.saveDir
  );

  async function load(): Promise<void> {
    settings.value = await tauri.getSettings();
    loaded.value = true;
  }

  async function save(input: SaveSettingsInput): Promise<void> {
    settings.value = await tauri.saveSettings(input);
  }

  async function validateKey(apiKey: string): Promise<boolean> {
    return tauri.validateApiKey(apiKey);
  }

  async function chooseSaveDir(): Promise<string | null> {
    const dir = await tauri.pickDirectory();
    return dir;
  }

  /** 应用 settings://changed 广播 */
  function applyChanged(s: AppSettings): void {
    settings.value = s;
  }

  return {
    settings,
    loaded,
    hasApiKey,
    saveDir,
    isConfigured,
    load,
    save,
    validateKey,
    chooseSaveDir,
    applyChanged,
  };
});

<script setup lang="ts">
/**
 * 设置页：API Key（密码框 + 显示切换 + 校验按钮）、保存目录、默认流式、默认格式。
 */
import { onMounted, ref } from "vue";
import { ElMessage } from "element-plus";
import { ArrowLeft, FolderOpened, View, Hide } from "@element-plus/icons-vue";
import { useSettingsStore } from "@/stores/settings";
import { useUiStore } from "@/stores/ui";
import * as tauri from "@/services/tauri";
import {
  DEFAULT_API_ENDPOINT,
  DEFAULT_MODEL_LITE,
  DEFAULT_MODEL_PRO,
  type OutputFormat,
} from "@/types/models";

const settings = useSettingsStore();
const ui = useUiStore();

const apiKey = ref("");
const saveDir = ref<string | null>(null);
const defaultStream = ref(true);
const defaultFormat = ref<OutputFormat>("jpeg");
const apiEndpoint = ref(DEFAULT_API_ENDPOINT);
const modelPro = ref(DEFAULT_MODEL_PRO);
const modelLite = ref(DEFAULT_MODEL_LITE);

const showKey = ref(false);
const validating = ref(false);
const saving = ref(false);
const keyValid = ref<boolean | null>(null);

onMounted(async () => {
  if (!settings.loaded) await settings.load();
  saveDir.value = settings.settings.saveDir;
  defaultStream.value = settings.settings.defaultStream;
  defaultFormat.value = settings.settings.defaultFormat;
  apiEndpoint.value = settings.settings.apiEndpoint || DEFAULT_API_ENDPOINT;
  modelPro.value = settings.settings.modelPro || DEFAULT_MODEL_PRO;
  modelLite.value = settings.settings.modelLite || DEFAULT_MODEL_LITE;
  apiKey.value = "";
  keyValid.value = null;
});

async function onValidate(): Promise<void> {
  const key = apiKey.value.trim();
  if (!key) {
    ElMessage.warning("请先输入 API Key");
    return;
  }
  validating.value = true;
  keyValid.value = null;
  try {
    const ok = await settings.validateKey(key, apiEndpoint.value.trim() || undefined);
    keyValid.value = ok;
    if (ok) ElMessage.success("API Key 校验通过");
    else ElMessage.error("API Key 无效或已过期（鉴权失败）");
  } catch (e) {
    keyValid.value = null;
    ElMessage.warning(`校验请求失败：${String(e)}`);
  } finally {
    validating.value = false;
  }
}

async function onPickDir(): Promise<void> {
  try {
    const dir = await settings.chooseSaveDir();
    if (dir) saveDir.value = dir;
  } catch (e) {
    ElMessage.error(`选择目录失败：${String(e)}`);
  }
}

async function onOpenDir(): Promise<void> {
  if (!saveDir.value) return;
  try {
    await tauri.openPath(saveDir.value);
  } catch (e) {
    ElMessage.error(`打开目录失败：${String(e)}`);
  }
}

async function onSave(): Promise<void> {
  saving.value = true;
  try {
    await settings.save({
      apiKey: apiKey.value.trim() || null,
      saveDir: saveDir.value,
      defaultStream: defaultStream.value,
      defaultFormat: defaultFormat.value,
      apiEndpoint: apiEndpoint.value.trim() || DEFAULT_API_ENDPOINT,
      modelPro: modelPro.value.trim() || DEFAULT_MODEL_PRO,
      modelLite: modelLite.value.trim() || DEFAULT_MODEL_LITE,
    });
    apiKey.value = "";
    keyValid.value = null;
    ElMessage.success("设置已保存");
    ui.openMain();
  } catch (e) {
    ElMessage.error(`保存失败：${String(e)}`);
  } finally {
    saving.value = false;
  }
}
</script>

<template>
  <div class="flex-1 overflow-y-auto bg-gray-50">
    <div class="max-w-2xl mx-auto py-8 px-6">
      <!-- 头部 -->
      <div class="flex items-center gap-3 mb-6">
        <el-button circle @click="ui.openMain()">
          <el-icon><ArrowLeft /></el-icon>
        </el-button>
        <h1 class="text-lg font-semibold text-gray-800">设置</h1>
      </div>

      <div class="bg-white rounded-xl border border-gray-200 p-6 flex flex-col gap-7">
        <!-- API Key -->
        <section>
          <h2 class="set-title">火山方舟 API Key</h2>
          <p class="set-desc">
            密钥仅保存在本地应用数据目录，不会上传到任何服务器。
            <span v-if="settings.hasApiKey" class="text-emerald-600">（当前已配置）</span>
          </p>
          <div class="flex gap-2">
            <el-input
              v-model="apiKey"
              :type="showKey ? 'text' : 'password'"
              placeholder="输入新的 API Key（留空则不修改）"
              class="flex-1"
            >
              <template #suffix>
                <button class="text-gray-400 hover:text-gray-600" @click="showKey = !showKey">
                  <el-icon :size="15">
                    <View v-if="!showKey" />
                    <Hide v-else />
                  </el-icon>
                </button>
              </template>
            </el-input>
            <el-button :loading="validating" @click="onValidate">校验</el-button>
          </div>
          <p v-if="keyValid === true" class="mt-1.5 text-xs text-emerald-600">✓ 校验通过</p>
          <p v-else-if="keyValid === false" class="mt-1.5 text-xs text-red-500">✗ 校验失败</p>
        </section>

        <!-- API 地址 -->
        <section>
          <h2 class="set-title">API 地址</h2>
          <p class="set-desc">图片生成接口地址，默认为火山方舟（北京）正式地址。</p>
          <el-input
            v-model="apiEndpoint"
            :placeholder="DEFAULT_API_ENDPOINT"
            class="w-full"
          />
        </section>

        <!-- 模型名 -->
        <section>
          <h2 class="set-title">模型 ID</h2>
          <p class="set-desc">实际请求使用的模型 ID，留空则回退默认值。</p>
          <div class="flex flex-col gap-2.5">
            <div>
              <label class="model-label">pro 模型</label>
              <el-input v-model="modelPro" :placeholder="DEFAULT_MODEL_PRO" />
            </div>
            <div>
              <label class="model-label">lite 模型</label>
              <el-input v-model="modelLite" :placeholder="DEFAULT_MODEL_LITE" />
            </div>
          </div>
        </section>

        <!-- 保存目录 -->
        <section>
          <h2 class="set-title">图片保存目录</h2>
          <p class="set-desc">生成的图片将自动下载到该目录下的 YYYYMMDD 子目录中。</p>
          <div class="flex gap-2">
            <el-input
              :model-value="saveDir ?? ''"
              readonly
              placeholder="尚未选择"
              class="flex-1"
            />
            <el-button @click="onPickDir">
              <el-icon class="mr-1"><FolderOpened /></el-icon>浏览
            </el-button>
            <el-button :disabled="!saveDir" @click="onOpenDir">打开目录</el-button>
          </div>
        </section>

        <!-- 默认流式 -->
        <section class="flex items-center justify-between">
          <div>
            <h2 class="set-title !mb-0">默认开启流式输出（lite）</h2>
            <p class="set-desc !mb-0">新会话的流式开关默认值，生成时可单独调整</p>
          </div>
          <el-switch v-model="defaultStream" />
        </section>

        <!-- 默认格式 -->
        <section>
          <h2 class="set-title">默认图片格式</h2>
          <el-segmented
            v-model="defaultFormat"
            :options="[
              { value: 'jpeg', label: 'JPEG' },
              { value: 'png', label: 'PNG' },
            ]"
          />
        </section>

        <!-- 保存 -->
        <div class="flex justify-end gap-2 pt-2 border-t border-gray-100">
          <el-button @click="ui.openMain()">取消</el-button>
          <el-button type="primary" :loading="saving" @click="onSave">保存设置</el-button>
        </div>
      </div>
    </div>
  </div>
</template>

<style scoped>
.set-title {
  font-size: 14px;
  font-weight: 600;
  color: #1f2329;
  margin-bottom: 6px;
}
.set-desc {
  font-size: 12px;
  color: #9ca3af;
  margin-bottom: 8px;
}
.model-label {
  display: block;
  font-size: 12px;
  color: #6b7280;
  margin-bottom: 4px;
}
</style>

<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { computed, onMounted, ref } from "vue";
import CheckboxField from "../components/CheckboxField.vue";
import LogTail from "../components/LogTail.vue";
import { formatSize, LOG_LINE_OPTIONS } from "../logs";
import type { LogFile } from "../types/valet";

const files = ref<LogFile[]>([]);
const selected = ref<string | null>(null);
const lines = ref(200);
const follow = ref(true);
const tailSize = ref<number | null>(null);
const error = ref<string | null>(null);

const options = computed(() => files.value.filter((f) => f.size > 0 || f.name === "nginx-error.log" || f.name === selected.value));

async function loadFiles(): Promise<void> {
  try {
    files.value = await invoke<LogFile[]>("get_logs");
    selected.value ??= files.value[0]?.name ?? null;
  } catch (e) {
    error.value = String(e);
  }
}

onMounted(loadFiles);
</script>

<template>
  <div class="flex h-full flex-col gap-3">
    <div class="flex flex-wrap items-center gap-3">
      <select
        v-model="selected"
        class="select min-w-64 font-mono text-[13px]"
        aria-label="Log file"
        @focus="loadFiles"
      >
        <option v-for="file in options" :key="file.name" :value="file.name">{{ file.name }} ({{ formatSize(file.size) }})</option>
      </select>
      <select v-model.number="lines" class="select text-sm" aria-label="Lines">
        <option v-for="n in LOG_LINE_OPTIONS" :key="n" :value="n">last {{ n }} lines</option>
      </select>
      <CheckboxField v-model="follow" class="text-sm text-zinc-600 dark:text-zinc-400">Follow</CheckboxField>
      <span v-if="tailSize !== null" class="ml-auto text-xs text-zinc-500">{{ formatSize(tailSize) }}</span>
    </div>

    <p v-if="error" class="font-mono text-xs text-red-600 dark:text-red-400">{{ error }}</p>

    <LogTail
      :name="selected"
      :lines="lines"
      :follow="follow"
      empty-text="No logs in ~/.config/valet/Log"
      @loaded="tailSize = $event.size"
    />
  </div>
</template>

<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import type { LogTail } from "../types/valet";

/** Tail of a log in ~/.config/valet/Log, read again every 2 s while following. */
const props = withDefaults(
  defineProps<{
    /** File name in ~/.config/valet/Log; null when there is nothing to show. */
    name: string | null;
    lines?: number;
    follow?: boolean;
    /** Shown when `name` is null. */
    emptyText?: string;
  }>(),
  { lines: 200, follow: true, emptyText: "No log selected" },
);
const emit = defineEmits<{ loaded: [tail: LogTail] }>();

const tail = ref<LogTail | null>(null);
const error = ref<string | null>(null);
const output = ref<HTMLElement | null>(null);
let timer: ReturnType<typeof setInterval> | null = null;
let reading = false;

async function read(): Promise<void> {
  if (!props.name || reading) return;
  reading = true;
  const el = output.value;
  const atBottom = !el || el.scrollHeight - el.scrollTop - el.clientHeight < 24;
  try {
    tail.value = await invoke<LogTail>("read_log", { name: props.name, lines: props.lines });
    error.value = null;
    emit("loaded", tail.value);
    if (atBottom) {
      await nextTick();
      output.value?.scrollTo({ top: output.value.scrollHeight });
    }
  } catch (e) {
    error.value = String(e);
  } finally {
    reading = false;
  }
}

watch(
  () => [props.name, props.lines],
  () => void read(),
);
watch(
  () => props.follow,
  (on) => {
    if (timer) clearInterval(timer);
    timer = on ? setInterval(() => document.visibilityState === "visible" && void read(), 2000) : null;
  },
  { immediate: true },
);

onMounted(() => void read());
/** Lets the parent read again right away, e.g. after clearing the log. */
defineExpose({ reload: read });
onUnmounted(() => timer && clearInterval(timer));
</script>

<template>
  <div class="flex min-h-0 flex-1 flex-col gap-3">
    <p v-if="error" class="font-mono text-xs text-red-600 dark:text-red-400">{{ error }}</p>
    <pre
      ref="output"
      class="min-h-80 flex-1 overflow-auto rounded-lg border border-zinc-200 bg-white p-3 font-mono text-xs leading-relaxed whitespace-pre-wrap dark:border-zinc-800 dark:bg-zinc-900"
    ><template v-if="tail?.truncated"><span class="text-zinc-400">… earlier lines omitted&#10;</span></template>{{ tail?.lines.join("\n") || (name ? "(empty)" : emptyText) }}</pre>
  </div>
</template>

<script setup lang="ts">
import { nextTick, onBeforeUnmount, ref, useId, watch } from "vue";

const props = defineProps<{
  open: boolean;
  title: string;
  /** Shown under the title in monospace: a path, a domain. */
  subtitle?: string | null;
  submitLabel: string;
  submitDisabled?: boolean;
}>();
const emit = defineEmits<{ close: []; submit: [] }>();

const panel = ref<HTMLFormElement | null>(null);
const titleId = useId();

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "Escape") emit("close");
}

watch(
  () => props.open,
  async (open) => {
    window.removeEventListener("keydown", onKeydown);
    if (!open) return;

    window.addEventListener("keydown", onKeydown);
    await nextTick();
    (panel.value?.querySelector<HTMLElement>("[data-autofocus]") ?? panel.value)?.focus();
  },
  { immediate: true },
);

onBeforeUnmount(() => window.removeEventListener("keydown", onKeydown));
</script>

<template>
  <Teleport to="body">
    <div
      v-if="open"
      class="fixed inset-0 z-50 flex items-center justify-center bg-black/40 p-4"
      @click.self="emit('close')"
    >
      <form
        ref="panel"
        role="dialog"
        aria-modal="true"
        :aria-labelledby="titleId"
        tabindex="-1"
        class="flex max-h-full w-full max-w-md flex-col rounded-lg border border-zinc-200 bg-white p-5 shadow-xl outline-none dark:border-zinc-700 dark:bg-zinc-900"
        @submit.prevent="emit('submit')"
      >
        <h2 :id="titleId" class="text-base font-semibold">{{ title }}</h2>
        <p v-if="subtitle" class="mt-1 truncate font-mono text-xs text-zinc-500" :title="subtitle">{{ subtitle }}</p>

        <div class="mt-4 flex min-h-0 flex-col">
          <slot />
        </div>

        <div class="mt-5 flex justify-end gap-2">
          <button
            type="button"
            class="rounded-md border border-zinc-300 px-3 py-1.5 text-sm hover:bg-zinc-50 dark:border-zinc-700 dark:hover:bg-zinc-800"
            @click="emit('close')"
          >
            Cancel
          </button>
          <button
            type="submit"
            class="rounded-md bg-zinc-900 px-3 py-1.5 text-sm font-medium text-white hover:bg-zinc-700 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
            :disabled="submitDisabled"
          >
            {{ submitLabel }}
          </button>
        </div>
      </form>
    </div>
  </Teleport>
</template>

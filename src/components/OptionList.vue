<script lang="ts">
export interface Option {
  value: string;
  label: string;
  description?: string;
  badges?: string[];
  /** Render the label in monospace (versions, identifiers). */
  mono?: boolean;
}
</script>

<script setup lang="ts">
import { computed, nextTick, onMounted, ref, useId } from "vue";

const props = defineProps<{
  options: Option[];
  /** Adds a filter above the list, worth it once the list scrolls. */
  searchable?: boolean;
  searchPlaceholder?: string;
}>();
const selected = defineModel<string>({ required: true });

const name = useId();
const list = ref<HTMLElement | null>(null);
const query = ref("");

const visible = computed(() => {
  const terms = query.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!terms.length) return props.options;

  return props.options.filter((option) => {
    const haystack = [option.label, option.description, ...(option.badges ?? [])].filter(Boolean).join(" ").toLowerCase();
    return terms.every((term) => haystack.includes(term));
  });
});

onMounted(async () => {
  await nextTick();
  list.value?.querySelector("input:checked")?.closest("label")?.scrollIntoView({ block: "nearest" });
});
</script>

<template>
  <div class="flex min-h-0 flex-col gap-2">
    <input
      v-if="searchable"
      v-model="query"
      type="search"
      :placeholder="searchPlaceholder ?? 'Filter…'"
      class="rounded-md border border-zinc-300 bg-transparent px-3 py-1.5 text-sm outline-none placeholder:text-zinc-400 focus:border-zinc-500 dark:border-zinc-700"
      autocomplete="off"
      spellcheck="false"
      data-autofocus
    />

    <div
      ref="list"
      role="radiogroup"
      class="max-h-72 min-h-0 divide-y divide-zinc-100 overflow-y-auto rounded-md border border-zinc-200 dark:divide-zinc-800 dark:border-zinc-700"
    >
      <label
        v-for="option in visible"
        :key="option.value"
        class="flex cursor-pointer items-center gap-3 px-3 py-2 hover:bg-zinc-50 has-checked:bg-zinc-100 has-focus-visible:outline-2 has-focus-visible:-outline-offset-2 has-focus-visible:outline-zinc-400 dark:hover:bg-zinc-800/60 dark:has-checked:bg-zinc-800"
      >
        <input v-model="selected" type="radio" class="peer sr-only" :name="name" :value="option.value" />
        <span
          class="flex size-4 shrink-0 items-center justify-center rounded-full border border-zinc-400 after:size-2 after:rounded-full peer-checked:border-zinc-900 peer-checked:after:bg-zinc-900 dark:border-zinc-500 dark:peer-checked:border-zinc-100 dark:peer-checked:after:bg-zinc-100"
        />
        <span class="min-w-0 flex-1">
          <span class="block truncate text-sm" :class="{ 'font-mono text-[13px]': option.mono }">{{ option.label }}</span>
          <span v-if="option.description" class="block truncate text-xs text-zinc-500">{{ option.description }}</span>
        </span>
        <span
          v-for="badge in option.badges"
          :key="badge"
          class="rounded bg-zinc-100 px-1.5 py-0.5 text-xs text-zinc-600 ring-1 ring-zinc-200 ring-inset dark:bg-zinc-800 dark:text-zinc-300 dark:ring-zinc-700"
        >
          {{ badge }}
        </span>
      </label>
      <p v-if="!visible.length" class="px-3 py-4 text-center text-sm text-zinc-500">Nothing matches.</p>
    </div>
  </div>
</template>

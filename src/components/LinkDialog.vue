<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import { useActionsStore } from "../stores/actions";
import ModalDialog from "./ModalDialog.vue";

const props = defineProps<{ path: string | null; domain: string }>();
const emit = defineEmits<{ close: [] }>();

const actions = useActionsStore();
const name = ref("");
const input = ref<HTMLInputElement | null>(null);

// Same rule the backend enforces.
const valid = computed(() => /^[A-Za-z0-9][A-Za-z0-9._-]{0,252}$/.test(name.value));

watch(
  () => props.path,
  async (path) => {
    if (!path) return;
    name.value = (path.split("/").filter(Boolean).pop() ?? "").replace(/[^A-Za-z0-9._-]/g, "-");
    await nextTick();
    input.value?.select();
  },
  { immediate: true },
);

async function submit(): Promise<void> {
  if (!props.path || !valid.value) return;
  emit("close");
  await actions.run({ kind: "link", path: props.path, name: name.value }, { label: `Linking ${name.value}` });
}
</script>

<template>
  <ModalDialog
    :open="!!path"
    title="Link folder"
    :subtitle="path"
    submit-label="Link"
    :submit-disabled="!valid"
    @close="emit('close')"
    @submit="submit"
  >
    <label class="block text-xs text-zinc-500" for="link-name">Site name</label>
    <div class="mt-1 flex items-center rounded-md border border-zinc-300 focus-within:border-zinc-500 dark:border-zinc-700">
      <input
        id="link-name"
        ref="input"
        v-model.trim="name"
        class="min-w-0 flex-1 bg-transparent px-3 py-1.5 font-mono text-sm outline-none"
        autocomplete="off"
        spellcheck="false"
        data-autofocus
      />
      <span class="pr-3 font-mono text-sm text-zinc-400">.{{ domain }}</span>
    </div>
    <p v-if="name && !valid" class="mt-1 text-xs text-red-600 dark:text-red-400">
      Letters, numbers, dots, dashes and underscores only.
    </p>
  </ModalDialog>
</template>

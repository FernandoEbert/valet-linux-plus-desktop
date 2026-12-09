<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useActionsStore } from "../stores/actions";
import type { Site } from "../types/valet";
import ModalDialog from "./ModalDialog.vue";
import OptionList, { type Option } from "./OptionList.vue";

const props = defineProps<{ site: Site | null; phpVersions: string[]; globalPhp: string | null }>();
const emit = defineEmits<{ close: [] }>();

/** Option value for "not isolated". */
const GLOBAL = "";

const actions = useActionsStore();
const selected = ref(GLOBAL);
const current = computed(() => props.site?.isolated_php ?? GLOBAL);

watch(
  () => props.site?.name,
  () => (selected.value = current.value),
  { immediate: true },
);

const options = computed<Option[]>(() => {
  const fallback = props.site?.phprc_php ? `.valetphprc (PHP ${props.site.phprc_php})` : `PHP ${props.globalPhp ?? "?"}`;
  // An isolated version that is no longer in /usr/bin still has to show up as the current one.
  const versions = new Set(props.phpVersions);
  if (props.site?.isolated_php) versions.add(props.site.isolated_php);

  return [
    { value: GLOBAL, label: "Not isolated", description: `Uses ${fallback}` },
    ...[...versions]
      .sort((a, b) => a.localeCompare(b, undefined, { numeric: true }))
      .map((php) => ({
        value: php,
        label: `PHP ${php}`,
        mono: true,
        badges: [php === props.site?.isolated_php && "current", php === props.globalPhp && "global"].filter(
          (badge): badge is string => !!badge,
        ),
      })),
  ];
});

async function submit(): Promise<void> {
  const site = props.site;
  const php = selected.value;
  if (!site || php === current.value) return;

  emit("close");
  await (php === GLOBAL
    ? actions.run({ kind: "unisolate", site: site.name }, { label: `Unisolating ${site.name}` })
    : actions.run({ kind: "isolate", site: site.name, php }, { label: `Isolating ${site.name} to PHP ${php}` }));
}
</script>

<template>
  <ModalDialog
    :open="!!site"
    title="Isolate PHP"
    :subtitle="site?.domain"
    submit-label="Apply"
    :submit-disabled="selected === current"
    @close="emit('close')"
    @submit="submit"
  >
    <OptionList v-if="site" :key="site.name" v-model="selected" :options="options" />
  </ModalDialog>
</template>

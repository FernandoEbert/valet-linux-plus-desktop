<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { driverName } from "../drivers";
import { useActionsStore } from "../stores/actions";
import type { Driver, Site } from "../types/valet";
import ModalDialog from "./ModalDialog.vue";
import OptionList, { type Option } from "./OptionList.vue";

const props = defineProps<{ site: Site | null; drivers: Driver[] }>();
const emit = defineEmits<{ close: [] }>();

/** Option value for "no pinned driver". */
const AUTOMATIC = "";
/** From this many options on, the list scrolls and a filter helps. */
const SEARCH_FROM = 8;

const actions = useActionsStore();
const selected = ref(AUTOMATIC);

/** The pin only counts while its driver exists: the CLI ignores it otherwise. */
const pinned = computed(() => {
  const id = props.site?.pinned_driver;
  return id && props.drivers.some((driver) => driver.id === id) ? id : AUTOMATIC;
});

watch(
  () => props.site?.name,
  () => (selected.value = pinned.value),
  { immediate: true },
);

const options = computed<Option[]>(() => {
  const inUse = props.site?.driver ?? null;
  // While a driver is pinned, the CLI no longer tells which one the detection would pick.
  const detected = pinned.value === AUTOMATIC ? driverName(inUse, props.drivers) : null;

  return [
    {
      value: AUTOMATIC,
      label: "Automatic",
      description: detected ? `Detected: ${detected}` : "Valet detects the driver on every request",
    },
    ...props.drivers.map((driver) => ({
      value: driver.id,
      label: driver.name,
      badges: [
        driver.custom && "custom",
        driver.id === inUse && (pinned.value === AUTOMATIC ? "detected" : "pinned"),
      ].filter((badge): badge is string => !!badge),
    })),
  ];
});

async function submit(): Promise<void> {
  const site = props.site;
  const driver = selected.value;
  if (!site || driver === pinned.value) return;

  emit("close");
  await actions.run(
    { kind: "driver", site: site.name, driver: driver === AUTOMATIC ? null : driver },
    {
      label:
        driver === AUTOMATIC
          ? `Detecting the driver of ${site.name} automatically`
          : `Pinning ${site.name} to the ${driverName(driver, props.drivers)} driver`,
    },
  );
}
</script>

<template>
  <ModalDialog
    :open="!!site"
    title="Change driver"
    :subtitle="site?.domain"
    submit-label="Apply"
    :submit-disabled="selected === pinned"
    @close="emit('close')"
    @submit="submit"
  >
    <OptionList
      v-if="site"
      :key="site.name"
      v-model="selected"
      :options="options"
      :searchable="options.length >= SEARCH_FROM"
      search-placeholder="Filter drivers…"
    />
  </ModalDialog>
</template>

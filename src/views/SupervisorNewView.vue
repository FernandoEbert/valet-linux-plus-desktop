<script setup lang="ts">
import { storeToRefs } from "pinia";
import { watch } from "vue";
import { useRouter } from "vue-router";
import SupervisorJobForm from "../components/SupervisorJobForm.vue";
import { useValetStore } from "../stores/valet";

const { state } = storeToRefs(useValetStore());
const router = useRouter();

// The list explains why there is nothing to create (old CLI, Supervisor not enabled).
watch(
  () => state.value?.supervisor?.enabled,
  (enabled) => !enabled && void router.replace("/supervisor"),
  { immediate: true },
);

function saved(name: string | null): void {
  void router.push(name ? `/supervisor/jobs/${encodeURIComponent(name)}` : "/supervisor");
}
</script>

<template>
  <div class="max-w-3xl">
    <SupervisorJobForm :job="null" @saved="saved" />
  </div>
</template>

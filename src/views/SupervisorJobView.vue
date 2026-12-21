<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { storeToRefs } from "pinia";
import { computed, ref, watch } from "vue";
import { RouterLink, useRouter } from "vue-router";
import ActionButton from "../components/ActionButton.vue";
import LogTail from "../components/LogTail.vue";
import SupervisorJobForm from "../components/SupervisorJobForm.vue";
import { formatSize, LOG_LINE_OPTIONS } from "../logs";
import { useVisiblePolling } from "../polling";
import { useValetStore } from "../stores/valet";
import { LOG_CLEAR_MIN_VALET, statusClass, statusLabel, supportsLogClear } from "../supervisor";
import type { SupervisorReport } from "../types/valet";

/** Route parameter: the job name (never passed to an action unless the job exists). */
const props = defineProps<{ job: string }>();

const POLL_MS = 3000;

const { state, lastUpdated } = storeToRefs(useValetStore());
const router = useRouter();

const report = ref<SupervisorReport | null>(null);
const error = ref<string | null>(null);

const logTail = ref<InstanceType<typeof LogTail> | null>(null);
const logLines = ref(200);
const logSize = ref<number | null>(null);
const canClearLog = computed(() => supportsLogClear(state.value?.valet_version));

// Processes and uptimes change without touching any file, so this screen polls while visible.
const { run: reload } = useVisiblePolling(async () => {
  try {
    report.value = await invoke<SupervisorReport>("get_supervisor");
    error.value = null;
  } catch (e) {
    error.value = String(e);
  }
}, POLL_MS);
// Right after an action or a change made in a terminal.
watch(lastUpdated, () => void reload());

// The state knows the job before the first report arrives (and if `valet supervisor` fails).
const job = computed(
  () =>
    report.value?.jobs.find((j) => j.name === props.job) ??
    state.value?.supervisor?.jobs.find((j) => j.name === props.job) ??
    null,
);
const active = computed(() => report.value?.active ?? state.value?.supervisor?.active === true);
const loaded = computed(() => report.value !== null || error.value !== null);

watch(
  () => state.value?.supervisor?.enabled,
  (enabled) => !enabled && void router.replace("/supervisor"),
  { immediate: true },
);
</script>

<template>
  <div class="flex max-w-5xl flex-col gap-4">
    <template v-if="job">
      <div class="flex flex-wrap items-center gap-3">
        <h2 class="font-mono text-base font-semibold">{{ job.name }}</h2>
        <span class="rounded px-1.5 py-0.5 text-xs font-medium ring-1 ring-inset" :class="statusClass(job.state)">
          {{ statusLabel(job) }}
        </span>
        <RouterLink
          v-if="job.site"
          :to="{ path: '/supervisor', query: { site: job.site } }"
          class="text-xs text-zinc-500 hover:underline"
        >
          {{ job.site }}
        </RouterLink>
        <div class="ml-auto flex flex-wrap gap-1.5">
          <ActionButton
            :action="{ kind: 'supervisor_start', name: job.name }"
            :options="{ label: `Starting ${job.name}` }"
            :disabled="!active || job.running === job.numprocs"
          >
            Start
          </ActionButton>
          <ActionButton
            :action="{ kind: 'supervisor_restart', name: job.name }"
            :options="{ label: `Restarting ${job.name} (may take up to a minute)` }"
            :disabled="!active"
          >
            Restart
          </ActionButton>
          <ActionButton
            variant="danger"
            :action="{ kind: 'supervisor_stop', name: job.name }"
            :options="{ label: `Stopping ${job.name} (may take up to a minute)`, confirm: `Stop ${job.name}?` }"
            :disabled="!active || job.running === 0"
          >
            Stop
          </ActionButton>
          <ActionButton
            variant="danger"
            :action="{ kind: 'supervisor_remove', name: job.name }"
            :options="{ label: `Removing ${job.name}`, confirm: `Remove ${job.name} and stop its processes?` }"
            @done="(ok) => ok && router.replace('/supervisor')"
          >
            Remove
          </ActionButton>
        </div>
      </div>

      <div
        v-if="!active"
        class="rounded-md border border-amber-300/70 bg-amber-50 px-4 py-2.5 text-sm text-amber-900 dark:border-amber-900/60 dark:bg-amber-950/30 dark:text-amber-200"
      >
        Supervisor is not running. Start it from the
        <RouterLink to="/supervisor" class="underline underline-offset-2">Supervisor</RouterLink> screen.
      </div>
      <p v-if="error" class="font-mono text-xs text-red-600 dark:text-red-400">{{ error }}</p>

      <section class="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
        <h2 class="mb-3 text-xs font-semibold tracking-wide text-zinc-500 uppercase">Processes</h2>
        <table class="w-full text-left">
          <thead class="border-b border-zinc-200 text-xs text-zinc-500 dark:border-zinc-800">
            <tr>
              <th class="py-2 pr-3 font-medium">Process</th>
              <th class="px-3 py-2 font-medium">State</th>
              <th class="px-3 py-2 font-medium">PID</th>
              <th class="py-2 pl-3 font-medium">Uptime</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-zinc-100 dark:divide-zinc-800">
            <tr v-for="process in job.processes ?? []" :key="process.name">
              <td class="py-2 pr-3 font-mono text-[13px]">{{ process.name }}</td>
              <td class="px-3 py-2">
                <span class="rounded px-1.5 py-0.5 text-xs font-medium ring-1 ring-inset" :class="statusClass(process.state)">
                  {{ process.state }}
                </span>
              </td>
              <td class="px-3 py-2 font-mono text-[13px]">{{ process.pid ?? "—" }}</td>
              <td class="py-2 pl-3 text-xs text-zinc-600 dark:text-zinc-400">{{ process.uptime ?? process.description }}</td>
            </tr>
            <tr v-if="!job.processes?.length">
              <td colspan="4" class="py-4 text-center text-zinc-500">
                {{ loaded ? "No processes: Supervisor is not running this job." : "Loading…" }}
              </td>
            </tr>
          </tbody>
        </table>
      </section>

      <SupervisorJobForm :job="job" />

      <!-- A fixed height lets the log scroll inside its own box and keep following new lines. -->
      <section class="flex h-[70vh] min-h-96 flex-col">
        <div class="mb-3 flex flex-wrap items-center gap-3">
          <h2 class="text-xs font-semibold tracking-wide text-zinc-500 uppercase">Log</h2>
          <div class="ml-auto flex flex-wrap items-center gap-3">
            <span v-if="job.log && logSize !== null" class="text-xs text-zinc-500">{{ formatSize(logSize) }}</span>
            <select v-model.number="logLines" class="select text-sm" aria-label="Lines">
              <option v-for="n in LOG_LINE_OPTIONS" :key="n" :value="n">last {{ n }} lines</option>
            </select>
            <span :title="canClearLog ? undefined : `Needs valet-linux-plus >= ${LOG_CLEAR_MIN_VALET}`">
              <ActionButton
                variant="danger"
                :action="{ kind: 'supervisor_clear_log', name: job.name }"
                :options="{ label: `Clearing the log of ${job.name}`, confirm: `Clear the log of ${job.name}?` }"
                :disabled="!job.log || !canClearLog"
                @done="(ok) => ok && logTail?.reload()"
              >
                Clear
              </ActionButton>
            </span>
          </div>
        </div>
        <LogTail
          ref="logTail"
          :name="job.log || null"
          :lines="logLines"
          follow
          empty-text="This job has no log."
          @loaded="logSize = $event.size"
        />
      </section>
    </template>

    <div
      v-else
      class="max-w-2xl rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900"
    >
      <p class="font-medium">{{ loaded ? "Job not found" : "Loading…" }}</p>
      <p v-if="loaded" class="mt-1 text-sm text-zinc-500">
        There is no Supervisor job named <span class="font-mono">{{ props.job }}</span>.
        <RouterLink to="/supervisor" class="underline underline-offset-2">Back to the jobs</RouterLink>
      </p>
    </div>
  </div>
</template>

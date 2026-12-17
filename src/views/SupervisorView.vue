<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { storeToRefs } from "pinia";
import { computed, onMounted, ref, watch } from "vue";
import { RouterLink, useRoute } from "vue-router";
import ActionButton from "../components/ActionButton.vue";
import { useActionsStore } from "../stores/actions";
import { useValetStore } from "../stores/valet";
import { statusClass, statusLabel } from "../supervisor";
import type { Action } from "../types/valet";

const store = useValetStore();
const actions = useActionsStore();
const { state } = storeToRefs(store);
const route = useRoute();

const supervisor = computed(() => state.value?.supervisor ?? null);
const query = ref(typeof route.query.site === "string" ? route.query.site : "");
watch(
  () => route.query.site,
  (site) => typeof site === "string" && (query.value = site),
);

const jobs = computed(() => {
  const all = supervisor.value?.jobs ?? [];
  const terms = query.value.trim().toLowerCase().split(/\s+/).filter(Boolean);
  if (!terms.length) return all;

  return all.filter((job) => {
    const haystack = [job.name, job.site, job.command, job.directory, job.php_resolved, job.state]
      .filter(Boolean)
      .join(" ")
      .toLowerCase();
    return terms.every((term) => haystack.includes(term));
  });
});

const rebuild: Action = { kind: "supervisor_rebuild" };
const installCommand = ref<string | null>(null);
const copy = ref<"idle" | "copied" | "failed">("idle");

async function copyInstallCommand(): Promise<void> {
  if (!installCommand.value) return;
  try {
    await navigator.clipboard.writeText(installCommand.value);
    copy.value = "copied";
  } catch {
    // The command is selectable as a fallback.
    copy.value = "failed";
  }
  setTimeout(() => (copy.value = "idle"), 2500);
}

onMounted(async () => {
  // Job states change without touching any file; read them fresh when the screen opens.
  void store.refresh();
  installCommand.value = await invoke<string | null>("supervisor_install_command").catch(() => null);
});
</script>

<template>
  <div class="flex flex-col gap-4">
    <div
      v-if="!supervisor"
      class="max-w-2xl rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900"
    >
      <p class="font-medium">Supervisor jobs need valet-linux-plus 2.7 or newer</p>
      <p class="mt-1 text-sm text-zinc-500">
        Update Valet to keep queue workers, Horizon or the scheduler running in the background from here.
      </p>
    </div>

    <div
      v-else-if="!supervisor.enabled"
      class="max-w-2xl rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900"
    >
      <p class="font-medium">Supervisor is not enabled</p>
      <p class="mt-1 text-sm text-zinc-500">
        Supervisor keeps queue workers, Horizon, the scheduler or a Vite dev server running in the background, like on
        Forge or RunCloud. Enable it once in a terminal: run <span class="font-mono">valet install</span> and check
        Supervisor, or keep your current services and add it:
      </p>
      <div v-if="installCommand" class="mt-3 flex items-center gap-2">
        <code
          class="min-w-0 flex-1 truncate rounded-md border border-zinc-200 bg-zinc-50 px-3 py-1.5 font-mono text-[13px] select-all dark:border-zinc-800 dark:bg-zinc-950"
          :title="installCommand"
          >{{ installCommand }}</code
        >
        <button
          type="button"
          class="rounded-md border border-zinc-300 bg-white px-3 py-1.5 text-sm font-medium whitespace-nowrap hover:bg-zinc-50 dark:border-zinc-700 dark:bg-zinc-900 dark:hover:bg-zinc-800"
          @click="copyInstallCommand"
        >
          {{ copy === "copied" ? "Copied" : "Copy" }}
        </button>
      </div>
      <p v-if="copy === 'failed'" class="mt-1 text-xs text-red-600 dark:text-red-400">
        Could not copy; select the command instead.
      </p>
      <p class="mt-3 text-xs text-zinc-500">The jobs show up here as soon as Supervisor is running.</p>
    </div>

    <template v-else>
      <div
        v-if="supervisor.active === false"
        class="flex items-center justify-between gap-4 rounded-md border border-amber-300/70 bg-amber-50 px-4 py-2.5 text-sm text-amber-900 dark:border-amber-900/60 dark:bg-amber-950/30 dark:text-amber-200"
      >
        <p>Supervisor is not running, so no job runs. Jobs with auto start come back when it starts.</p>
        <ActionButton
          :action="{ kind: 'start', service: 'supervisor' }"
          :options="{ label: 'Starting supervisor' }"
        >
          Start Supervisor
        </ActionButton>
      </div>
      <div
        v-else-if="supervisor.active === null"
        class="rounded-md border border-amber-300/70 bg-amber-50 px-4 py-2.5 text-sm text-amber-900 dark:border-amber-900/60 dark:bg-amber-950/30 dark:text-amber-200"
      >
        Could not read the Supervisor jobs (<span class="font-mono text-xs">~/.config/valet/Supervisor/jobs.json</span>).
      </div>

      <div class="flex items-center gap-3">
        <input
          v-model="query"
          type="search"
          placeholder="Filter by job, site, command, state…"
          class="w-full max-w-md rounded-md border border-zinc-300 bg-white px-3 py-1.5 outline-none placeholder:text-zinc-400 focus:border-zinc-500 dark:border-zinc-700 dark:bg-zinc-900"
        />
        <span class="text-xs text-zinc-500 tabular-nums">{{ jobs.length }} / {{ supervisor.jobs.length }}</span>
        <button
          type="button"
          class="ml-auto rounded-md border border-zinc-300 bg-white px-3 py-1.5 text-sm font-medium whitespace-nowrap hover:bg-zinc-50 disabled:opacity-60 dark:border-zinc-700 dark:bg-zinc-900 dark:hover:bg-zinc-800"
          title="Read the PATH of your shell again and rewrite every job, e.g. after installing tools or changing the default Node version"
          :disabled="actions.isPending(rebuild)"
          @click="actions.run(rebuild, { label: 'Rebuilding the Supervisor jobs' })"
        >
          Rebuild
        </button>
        <RouterLink
          to="/supervisor/new"
          class="rounded-md bg-zinc-900 px-3 py-1.5 text-sm font-medium whitespace-nowrap text-white hover:bg-zinc-700 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
        >
          Add job
        </RouterLink>
      </div>

      <div class="overflow-x-auto rounded-lg border border-zinc-200 bg-white dark:border-zinc-800 dark:bg-zinc-900">
        <table class="w-full text-left">
          <thead class="border-b border-zinc-200 text-xs text-zinc-500 dark:border-zinc-800">
            <tr>
              <th class="px-4 py-2 font-medium">Job</th>
              <th class="px-3 py-2 font-medium">Site</th>
              <th class="px-3 py-2 font-medium">Command</th>
              <th class="px-3 py-2 font-medium">PHP</th>
              <th class="px-3 py-2 font-medium">Status</th>
            </tr>
          </thead>
          <tbody class="divide-y divide-zinc-100 dark:divide-zinc-800">
            <tr v-for="job in jobs" :key="job.name" class="hover:bg-zinc-50 dark:hover:bg-zinc-800/50">
              <td class="px-4 py-2 font-mono text-[13px] whitespace-nowrap">
                <RouterLink :to="`/supervisor/jobs/${encodeURIComponent(job.name)}`" class="hover:underline">
                  {{ job.name }}
                </RouterLink>
              </td>
              <td class="px-3 py-2 whitespace-nowrap">{{ job.site ?? "—" }}</td>
              <td class="w-full max-w-0 truncate px-3 py-2 font-mono text-xs text-zinc-600 dark:text-zinc-400" :title="job.command">
                {{ job.command }}
              </td>
              <td class="px-3 py-2 font-mono text-[13px] whitespace-nowrap">{{ job.php_resolved ?? "—" }}</td>
              <td class="px-3 py-2 whitespace-nowrap">
                <span class="rounded px-1.5 py-0.5 text-xs font-medium ring-1 ring-inset" :class="statusClass(job.state)">
                  {{ statusLabel(job) }}
                </span>
              </td>
            </tr>
            <tr v-if="!jobs.length">
              <td colspan="5" class="px-4 py-6 text-center text-zinc-500">
                {{
                  supervisor.jobs.length
                    ? "No jobs match."
                    : "No jobs yet. Add one to keep a queue worker, Horizon or the scheduler running."
                }}
              </td>
            </tr>
          </tbody>
        </table>
      </div>
    </template>
  </div>
</template>

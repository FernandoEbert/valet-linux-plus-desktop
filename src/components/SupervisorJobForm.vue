<script setup lang="ts">
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { storeToRefs } from "pinia";
import { computed, onUnmounted, ref, watch } from "vue";
import { RouterLink } from "vue-router";
import { useActionsStore } from "../stores/actions";
import { useValetStore } from "../stores/valet";
import { COMMAND_PRESETS, JOB_NAME_RE, MAX_NUMPROCS, startsWithPhp } from "../supervisor";
import type { SupervisorJob, SupervisorJobInput, SupervisorPreview } from "../types/valet";
import ToggleSwitch from "./ToggleSwitch.vue";

/** Creates a job (`job` null) or edits one. */
const props = defineProps<{ job: SupervisorJob | null }>();
const emit = defineEmits<{ saved: [name: string | null] }>();

const OTHER = "__other__";
const PREVIEW_DELAY_MS = 300;

const { state } = storeToRefs(useValetStore());
const actions = useActionsStore();

const sites = computed(() => (state.value?.sites ?? []).filter((site) => site.type !== "proxy" && site.path));
const phpVersions = computed(() => {
  const installed = state.value?.php.installed ?? [];
  // Keep the version of the job selectable even if it was uninstalled since.
  const current = props.job?.php && props.job.php !== "auto" ? [props.job.php] : [];
  return [...new Set([...installed, ...current])].sort((a, b) => b.localeCompare(a, undefined, { numeric: true }));
});

const name = ref("");
const siteChoice = ref("");
const folder = ref("");
const command = ref("");
const php = ref("auto");
const numprocs = ref(1);
const autostart = ref(true);
const autorestart = ref(true);
const extra = ref("");
const saving = ref(false);

/** Fills the form from the job; only when another job is opened, so polling never resets edits. */
function fill(job: SupervisorJob | null): void {
  const site = job ? sites.value.find((s) => s.path === job.directory) : null;
  name.value = job?.name ?? "";
  siteChoice.value = job ? (site?.name ?? OTHER) : "";
  folder.value = job && !site ? job.directory : "";
  command.value = job?.command ?? "";
  php.value = job ? (job.php ?? "none") : "auto";
  numprocs.value = job?.numprocs ?? 1;
  autostart.value = job?.autostart ?? true;
  autorestart.value = job?.autorestart ?? true;
  extra.value = job?.extra ?? "";
}
watch(() => props.job?.name, () => fill(props.job), { immediate: true });

const editing = computed(() => props.job !== null);
const selectedSite = computed(() => sites.value.find((site) => site.name === siteChoice.value) ?? null);
const directory = computed(() => (siteChoice.value === OTHER ? folder.value.trim() : (selectedSite.value?.path ?? "")));
const autoLabel = computed(() => {
  const version = editing.value && props.job?.directory === directory.value ? props.job.php_resolved : selectedSite.value?.php;
  return version ? `Auto (${version}, the PHP of the project)` : "Auto (the PHP of the project)";
});

const input = computed<SupervisorJobInput>(() => ({
  directory: directory.value,
  command: command.value.trim(),
  php: php.value === "none" ? null : php.value,
  numprocs: numprocs.value,
  autostart: autostart.value,
  autorestart: autorestart.value,
  extra: extra.value,
}));

const original = computed<SupervisorJobInput | null>(() =>
  props.job
    ? {
        directory: props.job.directory,
        command: props.job.command,
        php: props.job.php,
        numprocs: props.job.numprocs,
        autostart: props.job.autostart,
        autorestart: props.job.autorestart,
        extra: props.job.extra,
      }
    : null,
);
const dirty = computed(() => JSON.stringify(input.value) !== JSON.stringify(original.value));

// Same rules the backend enforces; the CLI checks the rest in the preview.
const nameError = computed(() => {
  const value = name.value.trim();
  if (editing.value || !value) return null;
  if (!JOB_NAME_RE.test(value)) return "Letters, numbers, _ and - only (up to 64), not starting with -.";
  if (state.value?.supervisor?.jobs.some((job) => job.name === value)) return "A job with this name already exists.";
  return null;
});
const numprocsError = computed(() =>
  Number.isInteger(numprocs.value) && numprocs.value >= 1 && numprocs.value <= MAX_NUMPROCS
    ? null
    : `From 1 to ${MAX_NUMPROCS}.`,
);
const complete = computed(() => !!directory.value && !!input.value.command && !nameError.value && !numprocsError.value);

const preview = ref<SupervisorPreview | null>(null);
const previewError = ref<string | null>(null);
let previewTimer: ReturnType<typeof setTimeout> | null = null;
let previewSeq = 0;

async function loadPreview(): Promise<void> {
  const seq = ++previewSeq;
  if (!complete.value) {
    preview.value = null;
    previewError.value = null;
    return;
  }
  try {
    const result = await invoke<SupervisorPreview>("preview_supervisor_job", {
      job: input.value,
      name: editing.value ? (props.job?.name ?? null) : name.value.trim() || null,
      edit: editing.value,
    });
    // A slower, older request must not overwrite a newer answer.
    if (seq !== previewSeq) return;
    preview.value = result;
    previewError.value = null;
  } catch (e) {
    if (seq !== previewSeq) return;
    preview.value = null;
    previewError.value = String(e);
  }
}

watch(
  [input, name],
  () => {
    if (previewTimer) clearTimeout(previewTimer);
    previewTimer = setTimeout(() => void loadPreview(), PREVIEW_DELAY_MS);
  },
  { immediate: true, deep: true },
);
onUnmounted(() => previewTimer && clearTimeout(previewTimer));

const canSave = computed(
  () => complete.value && !previewError.value && !saving.value && (!editing.value || dirty.value),
);

function applyPreset(event: Event): void {
  const select = event.target as HTMLSelectElement;
  if (select.value) command.value = select.value;
  select.value = "";
}

async function browse(): Promise<void> {
  const picked = await open({ directory: true, multiple: false, title: "Choose the folder the command runs in" });
  if (typeof picked === "string") folder.value = picked;
}

async function save(): Promise<void> {
  if (!canSave.value) return;
  saving.value = true;
  try {
    if (props.job) {
      const ok = await actions.run(
        { kind: "supervisor_edit", name: props.job.name, job: input.value },
        { label: `Saving ${props.job.name}` },
      );
      if (ok) emit("saved", props.job.name);
    } else {
      // The name shown as the placeholder is the one the user saw: keep it.
      const finalName = name.value.trim() || preview.value?.name || null;
      const ok = await actions.run(
        { kind: "supervisor_new", name: finalName, job: input.value },
        { label: `Creating ${finalName ?? "the Supervisor job"}` },
      );
      if (ok) emit("saved", finalName);
    }
  } finally {
    saving.value = false;
  }
}

const box = "rounded-md border border-zinc-300 focus-within:border-zinc-500 dark:border-zinc-700";
const field = `mt-1 ${box}`;
const control = "w-full bg-transparent px-3 py-1.5 font-mono text-sm outline-none";
</script>

<template>
  <form class="flex flex-col gap-4" @submit.prevent="save">
    <section class="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
      <h2 class="mb-3 text-xs font-semibold tracking-wide text-zinc-500 uppercase">Job details</h2>

      <div class="grid gap-4">
        <div>
          <label class="block text-xs text-zinc-500" for="job-name">Job name</label>
          <p v-if="editing" class="mt-1 font-mono text-sm">{{ job?.name }}</p>
          <template v-else>
            <div :class="field">
              <input
                id="job-name"
                v-model="name"
                :class="control"
                :placeholder="preview?.name ?? 'site-command'"
                autocomplete="off"
                spellcheck="false"
              />
            </div>
            <p v-if="nameError" class="mt-1 text-xs text-red-600 dark:text-red-400">{{ nameError }}</p>
            <p v-else class="mt-1 text-xs text-zinc-500">Leave empty to name it after the site and the command.</p>
          </template>
        </div>

        <div>
          <label class="block text-xs text-zinc-500" for="job-site">Directory</label>
          <select id="job-site" v-model="siteChoice" class="select mt-1 w-full text-sm">
            <option value="" disabled>Choose a site…</option>
            <option v-for="site in sites" :key="site.name" :value="site.name">{{ site.name }} — {{ site.path }}</option>
            <option :value="OTHER">Other folder…</option>
          </select>
          <div v-if="siteChoice === OTHER" class="mt-2 flex gap-2">
            <div :class="box" class="flex-1">
              <input v-model="folder" :class="control" placeholder="/path/to/project" spellcheck="false" />
            </div>
            <button
              type="button"
              class="rounded-md border border-zinc-300 bg-white px-3 py-1.5 text-sm font-medium hover:bg-zinc-50 dark:border-zinc-700 dark:bg-zinc-900 dark:hover:bg-zinc-800"
              @click="browse"
            >
              Browse…
            </button>
          </div>
        </div>

        <div>
          <div class="flex items-end justify-between gap-3">
            <label class="block text-xs text-zinc-500" for="job-command">Command</label>
            <select class="select py-1 text-xs" aria-label="Command presets" @change="applyPreset">
              <option value="">Presets…</option>
              <option v-for="preset in COMMAND_PRESETS" :key="preset.command" :value="preset.command">
                {{ preset.label }}: {{ preset.command }}
              </option>
            </select>
          </div>
          <div :class="field">
            <input
              id="job-command"
              v-model="command"
              :class="control"
              placeholder="php artisan queue:work --tries=3"
              autocomplete="off"
              spellcheck="false"
            />
          </div>
        </div>

        <div class="grid gap-4 sm:grid-cols-2">
          <div>
            <label class="block text-xs text-zinc-500" for="job-php">PHP</label>
            <select id="job-php" v-model="php" class="select mt-1 w-full text-sm">
              <option value="auto">{{ autoLabel }}</option>
              <option v-for="version in phpVersions" :key="version" :value="version">PHP {{ version }}</option>
              <option value="none">None (run the command as written)</option>
            </select>
            <p v-if="command.trim() && !startsWithPhp(command)" class="mt-1 text-xs text-zinc-500">
              Only applies to commands that start with php.
            </p>
          </div>
          <div>
            <label class="block text-xs text-zinc-500" for="job-numprocs">Processes</label>
            <div :class="field">
              <input
                id="job-numprocs"
                v-model.number="numprocs"
                type="number"
                min="1"
                :max="MAX_NUMPROCS"
                :class="control"
              />
            </div>
            <p v-if="numprocsError" class="mt-1 text-xs text-red-600 dark:text-red-400">{{ numprocsError }}</p>
          </div>
        </div>

        <div class="divide-y divide-zinc-100 dark:divide-zinc-800">
          <ToggleSwitch v-model="autostart" label="Auto start" description="Start the job when Supervisor starts." />
          <ToggleSwitch v-model="autorestart" label="Auto restart" description="Start the job again when its command exits." />
        </div>

        <div>
          <label class="block text-xs text-zinc-500" for="job-extra">Additional Supervisor config (optional)</label>
          <div :class="field">
            <textarea
              id="job-extra"
              v-model="extra"
              rows="3"
              :class="control"
              class="resize-y"
              placeholder="stopwaitsecs=3600"
              spellcheck="false"
            />
          </div>
          <p class="mt-1 text-xs text-zinc-500">
            key=value lines, appended after the settings Valet writes. Leave empty for the defaults.
          </p>
        </div>
      </div>
    </section>

    <section class="rounded-lg border border-zinc-200 bg-white p-4 dark:border-zinc-800 dark:bg-zinc-900">
      <h2 class="mb-3 text-xs font-semibold tracking-wide text-zinc-500 uppercase">Supervisor config</h2>
      <p v-if="previewError" class="font-mono text-xs text-red-600 dark:text-red-400">{{ previewError }}</p>
      <pre
        v-else
        class="overflow-auto rounded-md bg-zinc-50 p-3 font-mono text-xs leading-relaxed whitespace-pre-wrap text-zinc-700 dark:bg-zinc-950 dark:text-zinc-300"
      >{{ preview?.config ?? "Choose a directory and a command to see the config." }}</pre>
    </section>

    <div class="flex items-center justify-end gap-3">
      <p v-if="editing && dirty" class="mr-auto text-xs text-zinc-500">Saving restarts the job.</p>
      <RouterLink
        to="/supervisor"
        class="rounded-md border border-zinc-300 bg-white px-3 py-1.5 text-sm font-medium hover:bg-zinc-50 dark:border-zinc-700 dark:bg-zinc-900 dark:hover:bg-zinc-800"
      >
        Cancel
      </RouterLink>
      <button
        type="submit"
        class="rounded-md bg-zinc-900 px-3 py-1.5 text-sm font-medium text-white hover:bg-zinc-700 disabled:opacity-50 dark:bg-zinc-100 dark:text-zinc-900 dark:hover:bg-zinc-300"
        :disabled="!canSave"
      >
        {{ editing ? "Save job" : "Create job" }}
      </button>
    </div>
  </form>
</template>

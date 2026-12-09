<script setup lang="ts">
import { openUrl, revealItemInDir } from "@tauri-apps/plugin-opener";
import { computed, onBeforeUnmount, ref } from "vue";
import { driverName } from "../drivers";
import { useActionsStore } from "../stores/actions";
import type { Driver, Site } from "../types/valet";

/** `drivers` is null when the installed valet has no `valet driver` command. */
const props = defineProps<{ site: Site; drivers: Driver[] | null }>();
const emit = defineEmits<{ error: [message: string]; isolate: []; driver: [] }>();

const actions = useActionsStore();
const open = ref(false);
const trigger = ref<HTMLElement | null>(null);
const menu = ref<HTMLElement | null>(null);
// The table scrolls horizontally, which would clip an absolute menu: render it fixed in <body>.
const position = ref<Record<string, string>>({});

function onDocumentClick(event: MouseEvent): void {
  const target = event.target as Node;
  if (!menu.value?.contains(target) && !trigger.value?.contains(target)) close();
}

function toggle(): void {
  if (open.value) return close();

  const rect = trigger.value!.getBoundingClientRect();
  const right = `${window.innerWidth - rect.right}px`;
  position.value =
    rect.bottom > window.innerHeight * 0.6
      ? { right, bottom: `${window.innerHeight - rect.top + 4}px` }
      : { right, top: `${rect.bottom + 4}px` };

  open.value = true;
  document.addEventListener("click", onDocumentClick);
  window.addEventListener("resize", close);
  window.addEventListener("scroll", close, true);
}

function close(): void {
  open.value = false;
  document.removeEventListener("click", onDocumentClick);
  window.removeEventListener("resize", close);
  window.removeEventListener("scroll", close, true);
}

onBeforeUnmount(close);

async function guard(task: () => Promise<unknown>): Promise<void> {
  close();
  try {
    await task();
  } catch (e) {
    emit("error", String(e));
  }
}

const browse = () => guard(() => openUrl(props.site.url));
const reveal = () => guard(() => revealItemInDir(props.site.path ?? ""));
const secure = () =>
  guard(() =>
    props.site.secure
      ? actions.run(
          { kind: "unsecure", site: props.site.name },
          { label: `Unsecuring ${props.site.name}`, confirm: `Remove the TLS certificate of ${props.site.domain}?` },
        )
      : actions.run({ kind: "secure", site: props.site.name }, { label: `Securing ${props.site.name}` }),
  );
// Both are picked in a dialog owned by the table: the lists are too long for this menu.
function pick(dialog: "isolate" | "driver"): void {
  close();
  if (dialog === "isolate") emit("isolate");
  else emit("driver");
}

const currentDriver = computed(() => driverName(props.site.driver, props.drivers));
const unlink = () =>
  guard(() =>
    actions.run(
      { kind: "unlink", name: props.site.name },
      { label: `Unlinking ${props.site.name}`, confirm: `Remove the ${props.site.name} link? The folder is kept.` },
    ),
  );

const item =
  "flex w-full items-center justify-between gap-4 px-3 py-1.5 text-left hover:bg-zinc-100 disabled:opacity-40 dark:hover:bg-zinc-800";
</script>

<template>
  <div class="inline-flex items-center gap-1">
    <button
      type="button"
      class="rounded px-2 py-1 text-xs font-medium whitespace-nowrap text-zinc-600 hover:bg-zinc-100 hover:text-zinc-900 dark:text-zinc-400 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
      :title="`Open ${site.url}`"
      @click="browse"
    >
      Open ↗
    </button>
    <button
      ref="trigger"
      type="button"
      class="rounded px-2 py-1 text-zinc-500 hover:bg-zinc-100 hover:text-zinc-900 dark:hover:bg-zinc-800 dark:hover:text-zinc-100"
      aria-label="More actions"
      :aria-expanded="open"
      @click.stop="toggle"
    >
      ⋯
    </button>

    <Teleport to="body">
    <div
      v-if="open"
      ref="menu"
      :style="position"
      class="fixed z-50 max-h-[70vh] w-56 overflow-y-auto rounded-md border border-zinc-200 bg-white py-1 text-left text-sm shadow-lg dark:border-zinc-700 dark:bg-zinc-900"
      role="menu"
    >
      <button v-if="site.path" type="button" :class="item" role="menuitem" @click="reveal">Show folder</button>
      <button type="button" :class="item" role="menuitem" @click="secure">
        {{ site.secure ? "Unsecure (HTTP)" : "Secure (HTTPS)" }}
      </button>

      <template v-if="site.type !== 'proxy'">
        <div class="my-1 border-t border-zinc-100 dark:border-zinc-800" />
        <button type="button" :class="item" role="menuitem" @click="pick('isolate')">
          <span>Isolate PHP…</span>
          <span class="font-mono text-xs text-zinc-500">{{ site.php ?? "" }}</span>
        </button>
        <button
          type="button"
          :class="item"
          role="menuitem"
          :disabled="!drivers"
          :title="drivers ? undefined : 'Requires valet-linux-plus 2.6 or newer'"
          @click="pick('driver')"
        >
          <span class="whitespace-nowrap">Change driver…</span>
          <span class="truncate text-xs text-zinc-500">{{ drivers ? (currentDriver ?? "") : "valet 2.6+" }}</span>
        </button>
      </template>

      <template v-if="site.type === 'linked'">
        <div class="my-1 border-t border-zinc-100 dark:border-zinc-800" />
        <button type="button" :class="[item, 'text-red-700 dark:text-red-400']" role="menuitem" @click="unlink">
          Unlink
        </button>
      </template>
    </div>
    </Teleport>
  </div>
</template>

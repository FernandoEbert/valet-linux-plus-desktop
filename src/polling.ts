import { onMounted, onUnmounted } from "vue";

/**
 * Runs `task` when the component mounts and then every `ms` while the window is visible, never
 * twice at once. Stops when the component unmounts. Returns `run` to trigger a read right away.
 */
export function useVisiblePolling(task: () => Promise<void>, ms: number): { run: () => Promise<void> } {
  let busy = false;
  let timer: ReturnType<typeof setInterval> | null = null;

  async function run(): Promise<void> {
    if (busy) return;
    busy = true;
    try {
      await task();
    } finally {
      busy = false;
    }
  }

  onMounted(() => {
    void run();
    timer = setInterval(() => document.visibilityState === "visible" && void run(), ms);
  });
  onUnmounted(() => timer && clearInterval(timer));

  return { run };
}

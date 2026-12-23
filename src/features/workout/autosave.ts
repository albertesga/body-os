// Pending saves of the open workout. They belong to the session, not to the field that was
// typed in, so changing view or leaving never drops the last thing written.

/** Autosave delay after the last keystroke (spec: at most 1 s). */
export const AUTOSAVE_MS = 800;

type Save = () => Promise<unknown>;

export class Autosave {
  private pending = new Map<string, { timer: ReturnType<typeof setTimeout>; save: Save }>();
  private running = new Set<Promise<unknown>>();

  /** Saves `key` after the delay; a newer save of the same key replaces the waiting one. */
  schedule(key: string, save: Save): void {
    this.cancel(key);
    this.pending.set(key, { save, timer: setTimeout(() => void this.runNow(key), AUTOSAVE_MS) });
  }

  cancel(key: string): void {
    clearTimeout(this.pending.get(key)?.timer);
    this.pending.delete(key);
  }

  /** Drops the waiting save of `key` (a newer value is about to be sent) and lets the ones
   * in flight end first, so answers arrive in order. */
  async settle(key: string): Promise<void> {
    this.cancel(key);
    await Promise.all(this.running);
  }

  /** Saves everything that is waiting and resolves when nothing is left in flight. */
  async flush(): Promise<void> {
    for (const key of [...this.pending.keys()]) void this.runNow(key);
    await Promise.all(this.running);
  }

  private async runNow(key: string): Promise<void> {
    const p = this.pending.get(key);
    if (!p) return;
    this.cancel(key);
    const run = p.save().catch(() => undefined);
    this.running.add(run);
    await run;
    this.running.delete(run);
  }
}

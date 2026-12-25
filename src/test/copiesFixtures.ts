import type { FullCopies } from "../ipc/bindings/FullCopies";
import type { FullCopyChoice } from "../ipc/bindings/FullCopyChoice";
import type { RestoredCopy } from "../ipc/bindings/RestoredCopy";
import type { SavedCopy } from "../ipc/bindings/SavedCopy";

const MB = 1024 * 1024;

export const COPIES: FullCopies = {
  copies: [
    { name: "before-restore-20261207T184100Z.planosbackup", reason: "restore", created_at: "2026-12-07T18:41:00Z", bytes: 412 * MB },
    { name: "before-update-20261201T071500Z.planosbackup", reason: "update", created_at: "2026-12-01T07:15:00Z", bytes: 9.4 * MB },
  ],
  media: { files: 12, bytes: 398 * MB },
  closed: [],
  restore_word: "RESTAURAR",
  can_restore: true,
};

export const CHOICE: FullCopyChoice = {
  choice: 3,
  name: "plan-os-2026-12-08.planosbackup",
  created_at: "2026-12-08T19:05:00Z",
  parts: ["body", "food", "learn"],
  media: { files: 12, bytes: 398 * MB },
};

/** The commands of the copies of everything. */
export const copiesHandlers = (info: FullCopies = COPIES) => ({
  get_full_copies: () => info,
  save_full_copy: (a: Record<string, unknown>): SavedCopy | null => ({ file: `plan-os-${String(a.today)}.planosbackup`, missing: info.closed }),
  pick_full_copy: (): FullCopyChoice | null => CHOICE,
  open_full_copy: (a: Record<string, unknown>): FullCopyChoice => ({ ...CHOICE, name: String(a.name), media: { files: 0, bytes: 0 } }),
  delete_full_copy: (a: Record<string, unknown>): FullCopies => ({ ...info, copies: info.copies.filter((c) => c.name !== a.name) }),
  restore_full_copy: (): RestoredCopy => ({ restarting: false }),
});

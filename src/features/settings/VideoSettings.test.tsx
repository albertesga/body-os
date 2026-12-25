import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it } from "vitest";
import { mockBackend, PROFILE } from "../../test/fixtures";
import { SettingsScreen } from "./SettingsScreen";

describe("VideoSettings", () => {
  it("turns the YouTube tutorials off from Ajustes → Entrenamiento", async () => {
    let on = true;
    const backend = mockBackend(
      { profile: PROFILE },
      {
        get_app_preferences: () => ({ online_videos: on }),
        save_app_preferences: (a) => {
          on = (a.input as { online_videos: boolean }).online_videos;
          return { online_videos: on };
        },
      },
    );
    const user = userEvent.setup();
    render(<SettingsScreen today="2026-12-10" onSync={() => {}} profile={PROFILE} onSaved={() => {}} onRestored={() => {}} onClose={() => {}} />);
    await user.click(screen.getByRole("button", { name: "Entrenamiento" }));
    const box = await screen.findByRole("checkbox", { name: "Ofrecer tutoriales y documentales de YouTube" });
    expect(box).toBeChecked();
    await user.click(box);
    await waitFor(() => expect(box).not.toBeChecked());
    expect(backend.callsTo("save_app_preferences")[0]!.args).toEqual({ input: { online_videos: false } });
  });
});

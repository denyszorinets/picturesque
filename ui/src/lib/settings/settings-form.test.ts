import { describe, expect, it } from "vitest";
import type { Settings, SettingsUpdate } from "../api";
import { SettingsForm } from "./settings-form.svelte";

const SAVED: Settings = {
  library_root: "/photos",
  path_template: "{year}/{date}/{name}.{ext}",
  sidecar_naming: "file_extension",
  series: {
    max_gap_seconds: 30,
    max_distance: 16,
    group_gap_seconds: 600,
    gps_jump_m: 200,
    pose_max_deg: 25,
    view_max_yaw_deg: 30,
  },
  ranking: { sharpness: 0.6, exposure: 0.3, noise: 0.1, aesthetic: 0.4 },
  ai: { provider: "auto", pose: true },
  import: { rescan_minutes: 5 },
  auto_pick: { enabled: true, min_quality: 0.5, suggest_rejects: true },
  taste: { personal_weight: 0.5, shared: true },
  critic: {
    enabled: false,
    backend: "builtin",
    server: "http://127.0.0.1:11434/v1",
    model: "qwen3-vl:4b",
    preset: "amateur",
    rubric: null,
    background: false,
    intensity: "gentle",
    score_weight: 0.25,
    potential_weight: 0.15,
  },
  onboarding: { tour_done: false },
  open_folder: null,
  recent_folders: [],
  labels: { pick: "green", auto_pick: "yellow" },
  delete_after_copy: "verified",
  delete_after_import: "never",
  pair_view: "image",
};

function loaded(): SettingsForm {
  const form = new SettingsForm();
  form.load(SAVED);
  return form;
}

describe("SettingsForm", () => {
  it("is not dirty before anything is loaded or edited", () => {
    const form = new SettingsForm();
    expect(form.dirty).toBe(false);
    expect(form.update()).toEqual({});

    form.load(SAVED);
    expect(form.dirty).toBe(false);
    expect(form.valid).toBe(true);
    expect(form.update()).toEqual({});
    expect(form.autoPickPercent).toBe(50);
    expect(form.critic.rubric).toBe("");
  });

  it.each<[string, (f: SettingsForm) => void, SettingsUpdate]>([
    [
      "library folder, trimmed",
      (f) => (f.libraryRoot = " /new "),
      { library_root: "/new" },
    ],
    [
      "path template",
      (f) => (f.template = "{name}.{ext}"),
      { path_template: "{name}.{ext}" },
    ],
    [
      "sidecar naming",
      (f) => (f.sidecarNaming = "base_name"),
      { sidecar_naming: "base_name" },
    ],
    [
      "colour labels",
      (f) => (f.pickLabel = null),
      { labels: { pick: null, auto_pick: "yellow" } },
    ],
    [
      "delete after copy",
      (f) => (f.deleteAfterCopy = "never"),
      { delete_after_copy: "never" },
    ],
    [
      "delete after import",
      (f) => (f.deleteAfterImport = "ask"),
      { delete_after_import: "ask" },
    ],
    ["pair view", (f) => (f.pairView = "raw"), { pair_view: "raw" }],
    ["rescan", (f) => (f.rescanMinutes = 0), { import: { rescan_minutes: 0 } }],
    [
      "series, keeping the other series fields",
      (f) => (f.maxGap = 120),
      { series: { ...SAVED.series, group_gap_seconds: 120 } },
    ],
    [
      "ranking",
      (f) => (f.weights.noise = 0.2),
      { ranking: { ...SAVED.ranking, noise: 0.2 } },
    ],
    [
      "auto-pick quality as a fraction",
      (f) => (f.autoPickPercent = 70),
      {
        auto_pick: { enabled: true, min_quality: 0.7, suggest_rejects: true },
      },
    ],
    [
      "AI provider",
      (f) => (f.provider = "cpu"),
      { ai: { provider: "cpu", pose: true } },
    ],
    [
      "taste weight",
      (f) => (f.tastePercent = 80),
      { taste: { personal_weight: 0.8, shared: true } },
    ],
    [
      "critic, trimmed, with an empty rubric as null",
      (f) => {
        f.critic.model = " other ";
        f.critic.scorePercent = 40;
      },
      {
        critic: {
          ...SAVED.critic,
          model: "other",
          score_weight: 0.4,
        },
      },
    ],
  ])("saves only a changed %s", (_name, edit, expected) => {
    const form = loaded();
    edit(form);
    expect(form.dirty).toBe(true);
    expect(form.update()).toEqual(expected);
  });

  it("is not dirty after an edit is undone", () => {
    const form = loaded();
    form.template = "{name}.{ext}";
    form.template = `${SAVED.path_template} `;
    expect(form.dirty).toBe(false);
  });

  it.each<[string, (f: SettingsForm) => void]>([
    ["taste", (f) => (f.tastePercent = null)],
    ["critique score", (f) => (f.critic.scorePercent = 150)],
    ["RAW potential", (f) => (f.critic.potentialPercent = -1)],
  ])("is not valid with a bad %s percent", (_name, edit) => {
    const form = loaded();
    edit(form);
    expect(form.valid).toBe(false);
  });

  it("does not save an invalid taste weight", () => {
    const form = loaded();
    form.tastePercent = null;
    expect(form.tasteChanged).toBe(false);
    expect(form.update()).toEqual({});
  });
});

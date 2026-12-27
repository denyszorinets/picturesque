import type { MessageKey } from "../i18n";

type HelpKey = MessageKey & `help.${string}`;

/** One row of the shortcut guide. */
export interface Shortcut {
  /** Key caps; "key" and "arrow" are placeholders shown translated. */
  keys: string[];
  /** Each key works on its own, rather than as part of a chord. */
  alternatives?: boolean;
  action: HelpKey;
}

export interface ShortcutGroup {
  /** Stable id for tests, the same in every language. */
  id: string;
  title: HelpKey;
  /** Where the keys work, when not everywhere. */
  note?: HelpKey;
  items: Shortcut[];
}

/** Placeholder key caps, shown in the interface language. */
export const KEY_PLACEHOLDERS: Partial<Record<string, HelpKey>> = {
  key: "help.key.any",
  arrow: "help.key.arrow",
};

/**
 * Every keyboard shortcut, as handled by LibraryView, Loupe and Compare.
 * Keep in step with those handlers.
 */
export const SHORTCUTS: ShortcutGroup[] = [
  {
    id: "Culling",
    title: "help.group.culling",
    note: "help.culling.note",
    items: [
      { keys: ["P"], action: "help.culling.pick" },
      { keys: ["X"], action: "help.culling.reject" },
      { keys: ["U"], action: "help.culling.unflag" },
      {
        keys: ["↑", "↓"],
        alternatives: true,
        action: "help.culling.pickRejectLoupeAnd",
      },
      { keys: ["1–5"], action: "help.culling.rate1To5" },
      { keys: ["0"], action: "help.culling.clearTheRating" },
      { keys: ["Shift", "key"], action: "help.culling.decideThenGoTo" },
      { keys: ["Ctrl", "Z"], action: "help.culling.undo" },
      { keys: ["Ctrl", "Shift", "Z"], action: "help.culling.redoAlsoCtrly" },
    ],
  },
  {
    id: "Moving",
    title: "help.group.moving",
    items: [
      {
        keys: ["←", "→", "↑", "↓"],
        alternatives: true,
        action: "help.moving.moveThroughThePhotos",
      },
      { keys: ["Shift", "arrow"], action: "help.moving.extendTheSelection" },
      { keys: ["Home"], action: "help.moving.firstPhotoEndLast" },
      { keys: ["Enter"], action: "help.moving.openThePhotoIn" },
      { keys: ["Esc"], action: "help.moving.clearTheSelection" },
      { keys: ["/"], action: "help.moving.searchPhotos" },
    ],
  },
  {
    id: "Series",
    title: "help.group.series",
    items: [
      { keys: ["C"], action: "help.series.compareTheSelectionOr" },
      { keys: ["B"], action: "help.series.makeThisTheBest" },
      { keys: ["A"], action: "help.series.rejectTheSuggestedRejects" },
      { keys: ["S"], action: "help.series.split" },
      { keys: ["J"], action: "help.series.join" },
      { keys: ["Shift", "S"], action: "help.series.splitPose" },
      { keys: ["Shift", "J"], action: "help.series.joinPose" },
    ],
  },
  {
    id: "Loupe",
    title: "help.group.loupe",
    items: [
      {
        keys: ["←", "→"],
        alternatives: true,
        action: "help.loupe.previousOrNextPhoto",
      },
      { keys: ["Z"], action: "help.loupe.zoomTo100" },
      { keys: ["I"], action: "help.loupe.showOrHideThe" },
      { keys: ["R"], action: "help.loupe.switchBetweenTheRaw" },
      { keys: ["Esc"], action: "help.loupe.backToTheTimeline" },
    ],
  },
  {
    id: "Compare",
    title: "help.group.compare",
    items: [
      {
        keys: ["←", "→"],
        alternatives: true,
        action: "help.compare.previousOrNextPhoto",
      },
      { keys: ["L"], action: "help.compare.show2Or4" },
      { keys: ["Z"], action: "help.compare.zoomAllPhotosTogether" },
      { keys: ["Shift", "arrow"], action: "help.compare.panWhileZoomed" },
      {
        keys: ["P", "X", "B"],
        alternatives: true,
        action: "help.compare.pickRejectOrChoose",
      },
      {
        keys: ["↑", "↓"],
        alternatives: true,
        action: "help.compare.pickOrReject",
      },
      { keys: ["Esc"], action: "help.compare.backToTheTimeline" },
    ],
  },
  {
    id: "Anywhere",
    title: "help.group.anywhere",
    items: [{ keys: ["?"], action: "help.anywhere.showTheseShortcutsAnd" }],
  },
];

const DOCS = "https://denyszorinets.github.io/picturesque/docs";

/** The darktable guide, also linked when a folder is opened. */
export const DARKTABLE_GUIDE = `${DOCS}/getting-started/darktable.html`;

/** Guides opened in the browser from Help. */
export const GUIDES: { label: HelpKey; url: string }[] = [
  {
    label: "help.guide.firstImport",
    url: `${DOCS}/getting-started/first-import.html`,
  },
  {
    label: "help.guide.firstCull",
    url: `${DOCS}/getting-started/first-cull.html`,
  },
  {
    label: "help.guide.darktable",
    url: DARKTABLE_GUIDE,
  },
  { label: "help.guide.docs", url: `${DOCS}/` },
  {
    label: "help.guide.report",
    url: "https://github.com/denyszorinets/picturesque/issues",
  },
];

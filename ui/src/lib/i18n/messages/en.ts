import type { Message } from "../format";

/** English: the source catalog. Every key exists here; other languages
 * translate some or all of them (docs/development/translations.rst). */
export const en = {
  "language.system": "Same as the system ({name})",
  "settings.forgetRejects.remembered": {
    one: "{count} deleted file is remembered, so importing it again is skipped.",
    other:
      "{count} deleted files are remembered, so importing them again is skipped.",
  },
  "settings.forgetRejects.forget": "Forget",
  "settings.forgetRejects.after": "to import them again.",
  "settings.taste.label": "Your taste",
  "settings.taste.ofAesthetic": "% of the aesthetic score",
  "settings.taste.invalid": "Enter a percentage from 0 to 100.",
  "settings.taste.hint":
    "Picturesque learns what you like from your picks and rejects, and blends it with the general aesthetic score: 0% uses only the general score, 100% only yours.",
  "settings.taste.shared": "Learn from every folder",
  "settings.taste.sharedHint":
    "Picks and rejects in every folder you cull and in the library teach the same taste, so a new folder starts already trained. Only a description of each photo's look is kept, not its name or location. Off: only the open folder's decisions count.",
  "settings.taste.learned":
    "Learned from {picks} picks and {rejects} rejects; it scores your picks above your rejects {percent}% of the time.",
  "settings.taste.needs":
    "Pick and reject at least {needed} analyzed photos each to teach it (now {picks} and {rejects}).",
  "settings.taste.picks": { one: "{count} pick", other: "{count} picks" },
  "settings.taste.rejects": { one: "{count} reject", other: "{count} rejects" },
  "settings.ai.acceleration": "AI acceleration",
  "settings.ai.automatic": "Automatic",
  "settings.ai.cpuOnly": "CPU only",
  "settings.ai.runsOn": "Models run on {provider}.",
  "settings.ai.notWorking": "Local AI is not working on this computer.",
  "settings.ai.checking": "Checking…",
  "settings.ai.poses": "Find people and poses",
  "settings.ai.posesHint":
    "Splits a series by pose. Needs the pose model below; turn it off to skip the extra analysis time.",
  "settings.ai.models": "AI models",
  "settings.ai.modelsHint":
    "Downloaded once when you ask, then used offline. Each model's license is linked.",
  "settings.series.title": "Series",
  "settings.series.maxGap": "Longest pause between shots of a series",
  "settings.series.seconds": "seconds",
  "settings.series.maxDistance": "Similarity limit",
  "settings.series.bits": "bits (lower is stricter)",
  "settings.series.gpsJump": "Moving this far starts a new series",
  "settings.series.metres": "metres",
  "settings.series.pose": "Same pose within",
  "settings.series.poseUnit": "degrees of joint angle",
  "settings.series.view": "Same view angle within",
  "settings.series.viewUnit": "degrees of head turn",
  "settings.series.hint":
    "Photos taken at one spot within this pause form a series, split by pose, view angle and camera settings.",
  "settings.series.best": "Best photo of a series",
  "settings.series.weight.sharpness": "Sharpness",
  "settings.series.weight.exposure": "Exposure",
  "settings.series.weight.noise": "Low noise",
  "settings.series.weight.aesthetic": "Aesthetic",
  "settings.series.weightsHint":
    "How much each score counts when choosing the best photo; only the ratios matter.",
  "settings.series.autoPick": "Auto-pick",
  "settings.series.autoPickAtLeast": "Mark keepers with quality of at least",
  "settings.series.percent": "%",
  "settings.series.autoPickHint":
    "The best photo of each series (or a photo in none) with nobody's eyes closed is shown as <em>Auto-picked</em> until you pick or reject it. It is only a suggestion: it is not written to sidecars or exported as a pick.",
  "settings.series.suggestRejects": "Suggest rejects",
  "settings.series.suggestRejectsHint":
    "Marks photos of a series that are much blurrier than its best photo, or nearly the same and scored lower, with <em>Reject?</em>. Press <kbd>A</kbd> to reject them; nothing changes until you do.",
  "settings.title": "Settings",
  "settings.showTour": "Show the culling tour",
  "settings.runSetup": "Run setup again",
  "settings.language": "Language",
  "settings.languageHint":
    "Applies at once, on this computer. Messages from the photo engine stay in English.",
  "settings.inFolder":
    "You are culling <code>{folder}</code> in place. The library folder and its folder structure apply when you go back to the library; every other setting applies everywhere.",
  "settings.libraryFolder": "Library folder (output)",
  "settings.libraryFolderInput": "Library folder",
  "settings.libraryFolderHint":
    "Imported photos are <strong>copied</strong> here. Your originals are only read: never moved, renamed, edited or deleted.",
  "settings.folderStructure": "Folder structure",
  "settings.custom": "Custom",
  "settings.pathTemplate": "Path template",
  "settings.rescan": "Check watched import folders every",
  "settings.minutes": "minutes",
  "settings.rescanHint":
    "Folders also report new photos as they arrive; this catches what they miss, such as network shares. 0 checks only on changes and at start.",
  "settings.pairs": "RAW+JPEG pairs",
  "settings.pairs.image": "Show the camera's JPEG",
  "settings.pairs.raw": "Show the RAW",
  "settings.pairsHint":
    "When a camera saves a RAW and a JPEG of each photo, the grid, loupe and compare show this one. In the loupe, <kbd>R</kbd> switches to the other file.",
  "settings.sidecars": "New XMP sidecars",
  "settings.sidecarsHint":
    "Picks, rejects and ratings are written to sidecars so other photo tools see them.",
  "settings.colourLabels": "Colour labels in sidecars",
  "settings.colourLabels.picks": "Picks",
  "settings.colourLabels.auto": "Auto-picked",
  "settings.colour.none": "No label",
  "settings.colour.red": "Red",
  "settings.colour.yellow": "Yellow",
  "settings.colour.green": "Green",
  "settings.colour.blue": "Blue",
  "settings.colour.purple": "Purple",
  "settings.colourLabelsHint":
    "darktable has no pick flag: it shows picks by this colour label (Lightroom and digiKam show it too). Auto-picked photos get theirs when you finish a folder. Labels you set in another tool are kept; changes apply to sidecars written from now on.",
  "settings.afterImport": "After importing",
  "settings.afterImport.never": "Keep my originals",
  "settings.afterImport.ask":
    "Offer to delete originals that are safely copied",
  "settings.afterImport.immediately":
    "Delete each original right after it is safely copied",
  "settings.afterImportHint":
    "With the offer, <strong>Activity</strong> shows <strong>Delete originals…</strong> once a folder has been imported. Each original is deleted only if it matches the verified copy in your library, and only after you confirm. Deleting is permanent. Each import folder can override this in Activity. <strong>Delete each original right after…</strong> does the same checks for every photo as it is imported, without asking, so a library larger than the free disk space can be imported.",
  "settings.afterCopy": "After copying keepers",
  "settings.afterCopy.verified": "Clear folder deletes verified copies only",
  "settings.afterCopy.verifiedAndRejects":
    "Clear folder deletes verified copies and rejects",
  "settings.afterCopy.never": "Never delete originals",
  "settings.afterCopyHint":
    "In a folder culled in place (a memory card), <strong>Clear folder…</strong> deletes the originals you copied, after checking each copy again. With rejects, rejected photos are deleted too, without a copy. Deleting is permanent and only happens when you click it.",
  "settings.analysis": "Analysis",
  "settings.analysisHint":
    "Photos are analyzed once, after import. Analyze them again after a failed analysis, or to get scores from new models. Earlier results are used until the new ones are ready.",
  "settings.reanalyze": "Re-analyze all photos",
  "settings.reanalyzeConfirm":
    "Analyze every photo in the library again? This runs in the background and can take a while.",
  "settings.critic": "AI critic",
  "settings.save": "Save",
  "settings.saved": "Saved.",
} satisfies Record<string, Message>;

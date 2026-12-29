import { i18n, t } from "../i18n";
import { sourceMessages } from "../i18n/languages";
import type { TemplatePresetView } from "../api";

const presets = new Map(
  Object.entries({
    date: "template.date",
    date_place: "template.datePlace",
    month: "template.month",
    country_date: "template.countryDate",
    camera: "template.camera",
    renamed: "template.renamed",
  } as const),
);

export function presetLabel(preset: TemplatePresetView): string {
  const key = presets.get(preset.id);
  return key && i18n.language !== "en" ? t(key) : preset.label;
}

// Preview examples have no IDs. Only translate the three built-in captions.
const captions = ["template.pair", "template.phone", "template.scan"] as const;
export function exampleLabel(description: string): string {
  const key = captions.find((k) => sourceMessages[k] === description);
  return key ? t(key) : description;
}

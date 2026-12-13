import type { MessageKey } from "../i18n";

type TourKey = MessageKey & (`tour.${string}.title` | `tour.${string}.text`);

/** One step of a tour: what it points at and what it says. */
export interface TourStep {
  /** CSS selector of the control described; the step is centred when it
   * is not on screen. */
  target: string;
  title: TourKey;
  text: TourKey;
}

/** The culling tour, shown once the library has photos. */
export const CULLING_TOUR: TourStep[] = [
  {
    target: "[data-testid=timeline]",
    title: "tour.photos.title",
    text: "tour.photos.text",
  },
  {
    target: "button.tile",
    title: "tour.decide.title",
    text: "tour.decide.text",
  },
  {
    target: "button.tile",
    title: "tour.closer.title",
    text: "tour.closer.text",
  },
  {
    target: "[data-testid=open-compare]",
    title: "tour.compare.title",
    text: "tour.compare.text",
  },
  {
    target: "[data-testid=toggle-filters]",
    title: "tour.filter.title",
    text: "tour.filter.text",
  },
  {
    target: "[data-testid=open-export]",
    title: "tour.export.title",
    text: "tour.export.text",
  },
  {
    target: "[data-testid=open-help]",
    title: "tour.help.title",
    text: "tour.help.text",
  },
];

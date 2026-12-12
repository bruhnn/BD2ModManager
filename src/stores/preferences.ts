import { useLocalStorage } from "@vueuse/core";
import { defineStore } from "pinia";
import type { DateFormat } from "../utils/formatDate";

const MOD_LIST_COLUMNS = ["name", "character", "modType", "author", "addedAt"];

export const usePreferencesStore = defineStore("preferences", () => {
  const visibleModListColumns = useLocalStorage("columns", [
    "name",
    "character",
    "modType",
    "author",
    "addedAt",
  ]);

  // columns added in an update are shown once, then the user can hide them
  const knownModListColumns = useLocalStorage("knownColumns", [
    "name",
    "character",
    "modType",
    "author",
  ]);
  for (const column of MOD_LIST_COLUMNS) {
    if (knownModListColumns.value.includes(column)) continue;
    if (!visibleModListColumns.value.includes(column)) {
      visibleModListColumns.value.push(column);
    }
    knownModListColumns.value.push(column);
  }

  const openCharactersInModal = useLocalStorage("characters-open-in-modal", false);
  const characterGridPortrait = useLocalStorage<"compact" | "full">("characters-grid-portrait", "full");
  const dateFormat = useLocalStorage<DateFormat>("dateFormat", "language");
  const modSelectionHintDismissed = useLocalStorage("modSelectionHintDismissed", false);
  
  const cutsceneThumbnailBackgrounds = useLocalStorage("cutsceneThumbnailBackgrounds", false);
  const cutsceneThumbnailsRegeneratedAt = useLocalStorage("cutsceneThumbnailsRegeneratedAt", 0);
  const modNameDisplay = useLocalStorage("modNameDisplay", "short");
  const characterDisplay = useLocalStorage("characterDisplay", "full");
  const modTypeDisplay = useLocalStorage("modTypeDisplay", "full");
  const enableModTypeColors = useLocalStorage("modTypeColors", true);
  const forceEnglishNames  = useLocalStorage("forceEnglishNames", false)


  return {
    openCharactersInModal,
    characterGridPortrait,
    cutsceneThumbnailBackgrounds,
    cutsceneThumbnailsRegeneratedAt,
    visibleModListColumns,
    modSelectionHintDismissed,
    enableModTypeColors,
    modNameDisplay,
    characterDisplay,
    modTypeDisplay,
    forceEnglishNames,
    dateFormat
  };
});

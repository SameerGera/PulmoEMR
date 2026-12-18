export type Shortcut = {
  id: string;
  chord: string;
  label: string;
  active: boolean;
};

export const SHORTCUTS: readonly Shortcut[] = [
  { id: "palette", chord: "Ctrl+K", label: "Search", active: true },
  { id: "newPatient", chord: "Ctrl+N", label: "New patient", active: true },
  { id: "settings", chord: "Ctrl+,", label: "Settings", active: true },
  { id: "dismiss", chord: "Esc", label: "Close modal / Blur / Back", active: true },
  { id: "back", chord: "Alt+←", label: "Back", active: true },
  { id: "registrySearch", chord: "/", label: "Focus Registry search", active: true },
  { id: "registryBrowse", chord: "↑/↓ + Enter", label: "Browse & open patient", active: true },
  { id: "save", chord: "Ctrl+S", label: "Save", active: true },
  { id: "complaints", chord: "Alt+1", label: "Complaints", active: true },
  { id: "vitals", chord: "Alt+2", label: "Vitals", active: true },
  { id: "lungs", chord: "Alt+3", label: "Lungs", active: true },
  { id: "spirometry", chord: "Alt+4", label: "Spirometry", active: true },
  { id: "rx", chord: "Alt+5", label: "Rx", active: true },
  { id: "advice", chord: "Alt+6", label: "Advice", active: true },
  { id: "newVisit", chord: "Ctrl+Shift+N", label: "New visit", active: true },
  { id: "copyLastRx", chord: "Ctrl+Shift+L", label: "Copy last Rx", active: true },
  { id: "finalize", chord: "Ctrl+Enter", label: "Finalize", active: true },
  { id: "print", chord: "Ctrl+P", label: "Print", active: true },
  { id: "doseMorning", chord: "Ctrl+1", label: "1-0-0", active: true },
  { id: "doseNight", chord: "Ctrl+2", label: "0-0-1", active: true },
  { id: "doseTwice", chord: "Ctrl+3", label: "1-0-1", active: true },
  { id: "doseThrice", chord: "Ctrl+4", label: "1-1-1", active: true },
  { id: "doseBd", chord: "Ctrl+5", label: "BD", active: true },
  { id: "doseTds", chord: "Ctrl+6", label: "TDS", active: true },
  { id: "doseSos", chord: "Ctrl+7", label: "SOS", active: true },
  { id: "doseHs", chord: "Ctrl+8", label: "HS", active: true },
];

function hasModifier(event: KeyboardEvent, shift: boolean): boolean {
  return event.ctrlKey && !event.altKey && !event.metaKey && event.shiftKey === shift && !event.repeat;
}

export function isPaletteChord(event: KeyboardEvent): boolean {
  return hasModifier(event, false) && event.key.toLowerCase() === "k";
}

export function isNewPatientChord(event: KeyboardEvent): boolean {
  return hasModifier(event, false) && event.key.toLowerCase() === "n";
}

export function isSettingsChord(event: KeyboardEvent): boolean {
  return hasModifier(event, false) && event.key === ",";
}

export function isSaveChord(event: KeyboardEvent): boolean {
  return hasModifier(event, false) && event.key.toLowerCase() === "s";
}

export function isDismissChord(event: KeyboardEvent): boolean {
  return event.key === "Escape" && !event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey;
}

export function isBackChord(event: KeyboardEvent): boolean {
  return event.key === "ArrowLeft" && event.altKey && !event.ctrlKey && !event.metaKey && !event.shiftKey && !event.repeat;
}

export function isRegistrySearchChord(event: KeyboardEvent): boolean {
  return event.key === "/" && !event.ctrlKey && !event.altKey && !event.metaKey && !event.shiftKey && !event.repeat;
}

export function isNewVisitChord(event: KeyboardEvent): boolean {
  return event.ctrlKey && event.shiftKey && !event.altKey && !event.metaKey && !event.repeat && event.key.toLowerCase() === "n";
}

export function isFinalizeChord(event: KeyboardEvent): boolean {
  return event.ctrlKey && !event.shiftKey && !event.altKey && !event.metaKey && !event.repeat && event.key === "Enter";
}

export function isPrintChord(event: KeyboardEvent): boolean {
  return event.ctrlKey && !event.shiftKey && !event.altKey && !event.metaKey && !event.repeat && event.key.toLowerCase() === "p";
}

export function isCopyLastRxChord(event: KeyboardEvent): boolean {
  return event.ctrlKey && event.shiftKey && !event.altKey && !event.metaKey && !event.repeat && event.key.toLowerCase() === "l";
}

export function altSection(event: KeyboardEvent): number | null {
  if (!event.altKey || event.ctrlKey || event.metaKey || event.shiftKey || event.repeat) {
    return null;
  }
  if (event.key >= "1" && event.key <= "6") {
    return Number(event.key);
  }
  return null;
}

export function dosePresetDigit(event: KeyboardEvent): number | null {
  if (!event.ctrlKey || event.altKey || event.metaKey || event.shiftKey || event.repeat) {
    return null;
  }
  if (event.key >= "1" && event.key <= "8") {
    return Number(event.key);
  }
  return null;
}

export const DOSE_PRESETS: Readonly<Record<number, string>> = {
  1: "1-0-0",
  2: "0-0-1",
  3: "1-0-1",
  4: "1-1-1",
  5: "BD",
  6: "TDS",
  7: "SOS",
  8: "HS",
};

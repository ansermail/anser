export const themePalettes = [
  { id: "pine", name: "appearance.palette.anserPine" },
  { id: "github", name: "appearance.palette.github" },
  { id: "vscode", name: "appearance.palette.vsCodeModern" },
  {
    id: "dracula",
    name: "appearance.palette.dracula",
    light: "appearance.palette.alucard",
  },
  {
    id: "catppuccin",
    name: "appearance.palette.catppuccin",
    light: "appearance.palette.latte",
    dark: "appearance.palette.mocha",
  },
  { id: "solarized", name: "appearance.palette.solarized" },
  {
    id: "nord",
    name: "appearance.palette.nord",
    light: "appearance.palette.snowStorm",
    dark: "appearance.palette.polarNight",
  },
  {
    id: "tokyo",
    name: "appearance.palette.tokyoNight",
    light: "appearance.palette.day",
    dark: "appearance.palette.night",
  },
  { id: "blue", name: "appearance.palette.seaMistBlue" },
  { id: "sand", name: "appearance.palette.warmSand" },
] as const;

export type ThemePalette = (typeof themePalettes)[number]["id"];

export function normalizeThemePalette(value: unknown): ThemePalette {
  return themePalettes.find(({ id }) => id === value)?.id ?? "pine";
}

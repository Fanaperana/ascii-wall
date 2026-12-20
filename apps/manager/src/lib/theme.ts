export type Theme = 'system' | 'light' | 'dark';

const STORAGE_KEY = 'theme';
/** Fired on window after the theme changes, so every theme control on screen can update. */
export const THEME_EVENT = 'sparse-theme';

export function storedTheme(): Theme {
  const value = localStorage.getItem(STORAGE_KEY);
  return value === 'light' || value === 'dark' ? value : 'system';
}

export function applyTheme(theme: Theme) {
  const dark = theme === 'dark' || (theme === 'system' && matchMedia('(prefers-color-scheme: dark)').matches);
  document.documentElement.classList.toggle('dark', dark);
  window.dispatchEvent(new Event(THEME_EVENT));
}

export function setTheme(theme: Theme) {
  localStorage.setItem(STORAGE_KEY, theme);
  applyTheme(theme);
}

/** Interface font: Space Grotesk (the SparseCore default) or Inter, for a quieter, more neutral UI. */
export type UiFont = 'grotesk' | 'inter';

const FONT_KEY = 'font';

export function storedFont(): UiFont {
  return localStorage.getItem(FONT_KEY) === 'inter' ? 'inter' : 'grotesk';
}

/** Fired on window after the font changes, so every font control on screen can update. */
export const FONT_EVENT = 'sparse-font';

/** Sets <html data-font>, which swaps --font-ui for body text and titles alike. */
export function applyFont(font: UiFont) {
  if (font === 'inter') document.documentElement.dataset.font = 'inter';
  else delete document.documentElement.dataset.font;
  window.dispatchEvent(new Event(FONT_EVENT));
}

export function setFont(font: UiFont) {
  localStorage.setItem(FONT_KEY, font);
  applyFont(font);
}

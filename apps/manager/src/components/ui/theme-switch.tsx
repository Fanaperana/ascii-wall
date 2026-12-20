'use client';
import { Monitor, Moon, Sun, Type } from 'lucide-react';
import { useEffect, useState } from 'react';
import { FONT_EVENT, THEME_EVENT, setFont, setTheme, storedFont, storedTheme, type Theme, type UiFont } from '@/lib/theme';
import { cn } from '@/lib/utils';

const OPTIONS: { value: Theme; label: string; icon: typeof Sun }[] = [
  { value: 'system', label: 'System', icon: Monitor },
  { value: 'light', label: 'Light', icon: Sun },
  { value: 'dark', label: 'Dark', icon: Moon },
];

/** The stored choice and the resolved look, kept current across every control on screen. */
function useThemeState() {
  const read = () => ({ theme: storedTheme(), dark: typeof document !== 'undefined' && document.documentElement.classList.contains('dark') });
  const [state, set] = useState(read);
  useEffect(() => {
    const on = () => set(read());
    window.addEventListener(THEME_EVENT, on);
    return () => window.removeEventListener(THEME_EVENT, on);
  }, []);
  return state;
}

/** System / Light / Dark, saved in localStorage. Put it where the app keeps its settings. */
export function ThemeSwitch({ className }: { className?: string }) {
  const { theme } = useThemeState();
  return (
    <div role="radiogroup" aria-label="Theme" className={cn('inline-flex h-8 items-center gap-0.5 rounded-lg bg-muted p-0.5', className)}>
      {OPTIONS.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={theme === o.value}
          title={o.label}
          onClick={() => setTheme(o.value)}
          className={cn('inline-flex h-7 items-center gap-1.5 rounded-md px-2 text-[13px] text-muted-foreground hover:text-foreground', theme === o.value && 'bg-card text-foreground shadow-xs')}
        >
          <o.icon className="size-3.5" />
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** A 28px icon button that flips light/dark. For tight chrome such as a sidebar footer. */
export function ThemeToggle() {
  const { dark } = useThemeState();
  return (
    <button
      type="button"
      onClick={() => setTheme(dark ? 'light' : 'dark')}
      aria-label={dark ? 'Light mode' : 'Dark mode'}
      title={dark ? 'Light mode' : 'Dark mode'}
      className="flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-hover hover:text-foreground"
    >
      {dark ? <Sun className="size-3.5" /> : <Moon className="size-3.5" />}
    </button>
  );
}

const FONTS: { value: UiFont; label: string; family: string }[] = [
  { value: 'grotesk', label: 'Space Grotesk', family: '"Space Grotesk Variable"' },
  { value: 'inter', label: 'Inter', family: '"Inter Variable"' },
];

/** The stored interface font, kept current across every control on screen. */
function useFont() {
  const [font, set] = useState<UiFont>(() => (typeof localStorage === 'undefined' ? 'grotesk' : storedFont()));
  useEffect(() => {
    const on = () => set(storedFont());
    window.addEventListener(FONT_EVENT, on);
    return () => window.removeEventListener(FONT_EVENT, on);
  }, []);
  return font;
}

/** Space Grotesk / Inter for the whole interface, saved in localStorage. Each label is drawn in its own font. */
export function FontSwitch({ className }: { className?: string }) {
  const font = useFont();
  return (
    <div role="radiogroup" aria-label="Font" className={cn('inline-flex h-8 items-center gap-0.5 rounded-lg bg-muted p-0.5', className)}>
      {FONTS.map((o) => (
        <button
          key={o.value}
          type="button"
          role="radio"
          aria-checked={font === o.value}
          onClick={() => setFont(o.value)}
          style={{ fontFamily: o.family }}
          className={cn('inline-flex h-7 items-center rounded-md px-2 text-[13px] text-muted-foreground hover:text-foreground', font === o.value && 'bg-card text-foreground shadow-xs')}
        >
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** A 28px icon button that flips Space Grotesk and Inter. For tight chrome such as a sidebar footer. */
export function FontToggle() {
  const font = useFont();
  const next = font === 'inter' ? 'Space Grotesk' : 'Inter';
  return (
    <button
      type="button"
      onClick={() => setFont(font === 'inter' ? 'grotesk' : 'inter')}
      aria-label={`Use ${next}`}
      title={`Use ${next}`}
      className="flex size-7 items-center justify-center rounded-md text-muted-foreground hover:bg-hover hover:text-foreground"
    >
      <Type className="size-3.5" />
    </button>
  );
}

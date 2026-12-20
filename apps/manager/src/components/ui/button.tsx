import { cva, type VariantProps } from 'class-variance-authority';
import { LoaderCircle } from 'lucide-react';
import { forwardRef, type ButtonHTMLAttributes, type ReactNode } from 'react';
import { cn } from '@/lib/utils';

/** One `primary` per view. `default` is the bordered workhorse, `ghost` for toolbars and icons. `tone` colours any
    variant for meaning (see ButtonTone). */
export const buttonVariants = cva(
  'inline-flex shrink-0 select-none items-center justify-center gap-1.5 whitespace-nowrap rounded-md font-medium transition-[color,background-color,border-color,scale] duration-150 ease-out-soft active:scale-[0.98] motion-reduce:active:scale-100 disabled:pointer-events-none disabled:opacity-50 [&_svg]:size-4 [&_svg]:shrink-0',
  {
    variants: {
      variant: {
        primary: 'bg-signal text-white shadow-xs hover:brightness-95 dark:text-[oklch(0.18_0.01_60)]',
        default: 'border border-input bg-card text-foreground shadow-xs hover:bg-hover',
        ghost: 'text-muted-foreground hover:bg-hover hover:text-foreground',
        subtle: 'bg-hover text-foreground hover:bg-accent',
        danger: 'text-red hover:bg-red-soft',
      },
      size: {
        sm: 'h-7 px-2 text-[13px]',
        md: 'h-8 rounded-lg px-3 text-[13px]',
        icon: 'size-7',
        'icon-sm': 'size-6 [&_svg]:size-3.5',
      },
    },
    defaultVariants: { variant: 'default', size: 'sm' },
  },
);

/** A colour with a meaning: green approve, red destroy, blue send or info, amber caution, purple AI. */
export type ButtonTone = 'signal' | 'green' | 'amber' | 'red' | 'blue' | 'purple' | 'teal' | 'pink';

// Literal classes per tone and variant, so Tailwind finds them. Solid fills take white text in light and dark
// text in dark, where the theme's tone colours are light.
const SOLID = 'shadow-xs hover:brightness-95 text-white dark:text-[oklch(0.18_0.01_60)]';
const TONE: Record<ButtonTone, Record<'primary' | 'default' | 'ghost' | 'subtle', string>> = {
  signal: { primary: `bg-signal ${SOLID}`, default: 'text-signal', ghost: 'text-signal hover:bg-signal-soft hover:text-signal', subtle: 'bg-signal-soft text-signal hover:bg-signal-soft hover:brightness-95' },
  green: { primary: `bg-green ${SOLID}`, default: 'text-green', ghost: 'text-green hover:bg-green-soft hover:text-green', subtle: 'bg-green-soft text-green hover:bg-green-soft hover:brightness-95' },
  amber: { primary: `bg-amber ${SOLID}`, default: 'text-amber', ghost: 'text-amber hover:bg-amber-soft hover:text-amber', subtle: 'bg-amber-soft text-amber hover:bg-amber-soft hover:brightness-95' },
  red: { primary: `bg-red ${SOLID}`, default: 'text-red', ghost: 'text-red hover:bg-red-soft hover:text-red', subtle: 'bg-red-soft text-red hover:bg-red-soft hover:brightness-95' },
  blue: { primary: `bg-blue ${SOLID}`, default: 'text-blue', ghost: 'text-blue hover:bg-blue-soft hover:text-blue', subtle: 'bg-blue-soft text-blue hover:bg-blue-soft hover:brightness-95' },
  purple: { primary: `bg-purple ${SOLID}`, default: 'text-purple', ghost: 'text-purple hover:bg-purple-soft hover:text-purple', subtle: 'bg-purple-soft text-purple hover:bg-purple-soft hover:brightness-95' },
  teal: { primary: `bg-teal ${SOLID}`, default: 'text-teal', ghost: 'text-teal hover:bg-teal-soft hover:text-teal', subtle: 'bg-teal-soft text-teal hover:bg-teal-soft hover:brightness-95' },
  pink: { primary: `bg-pink ${SOLID}`, default: 'text-pink', ghost: 'text-pink hover:bg-pink-soft hover:text-pink', subtle: 'bg-pink-soft text-pink hover:bg-pink-soft hover:brightness-95' },
};

/** The tone's classes for a variant; `danger` is already red and ignores tone. */
export function toneClasses(tone: ButtonTone | undefined, variant: ButtonProps['variant']): string | undefined {
  if (!tone || variant === 'danger') return undefined;
  return TONE[tone][variant ?? 'default'];
}

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement>, VariantProps<typeof buttonVariants> {
  /** Waiting on the server: the label stays, a spinner shows, and the button is disabled. */
  loading?: boolean;
  /** Colour for meaning: `primary` becomes a solid of this colour, `subtle` a soft tint, `default` and `ghost`
      coloured text. Use it when the colour says something (Approve green, Delete red), not to decorate. */
  tone?: ButtonTone;
}

export const Button = forwardRef<HTMLButtonElement, ButtonProps>(
  ({ className, variant, size, tone, type = 'button', loading = false, disabled, children, ...props }, ref) => (
    <button
      ref={ref}
      type={type}
      disabled={disabled || loading}
      aria-busy={loading || undefined}
      className={cn(buttonVariants({ variant, size }), toneClasses(tone, variant), className)}
      {...props}
    >
      {loading && <LoaderCircle className="animate-spin" aria-hidden />}
      {children}
    </button>
  ),
);
Button.displayName = 'Button';

/** Buttons joined into one control: a split "Save | ⌄" or a small toolbar. Children are Buttons (or Tips
    around them) of the default variant; borders overlap so the seams stay 1px. */
export function ButtonGroup({ children, className, 'aria-label': ariaLabel }: { children: ReactNode; className?: string; 'aria-label'?: string }) {
  return (
    <div
      role="group"
      aria-label={ariaLabel}
      className={cn(
        'inline-flex items-center [&>*]:rounded-none [&>*]:focus-visible:z-10 [&>*:first-child]:rounded-l-md [&>*:last-child]:rounded-r-md [&>*:not(:first-child)]:-ml-px',
        className,
      )}
    >
      {children}
    </div>
  );
}

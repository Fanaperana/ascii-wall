import { forwardRef, type InputHTMLAttributes, type TextareaHTMLAttributes } from 'react';
import { cn } from '@/lib/utils';

/** The one field look: h-8, 13px, card background, ring border on focus, red with aria-invalid. Reuse it for custom triggers. */
export const fieldClass =
  'w-full rounded-lg border border-input bg-card px-2 text-[13px] text-foreground shadow-xs placeholder:text-faint focus-visible:border-ring focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring/25 disabled:opacity-60 aria-invalid:border-red aria-invalid:focus-visible:ring-red/25';

export const Input = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement>>(({ className, ...props }, ref) => (
  <input ref={ref} className={cn(fieldClass, 'h-8', className)} {...props} />
));
Input.displayName = 'Input';

export const Textarea = forwardRef<HTMLTextAreaElement, TextareaHTMLAttributes<HTMLTextAreaElement>>(({ className, ...props }, ref) => (
  <textarea ref={ref} className={cn(fieldClass, 'min-h-16 py-1.5 leading-relaxed', className)} {...props} />
));
Textarea.displayName = 'Textarea';

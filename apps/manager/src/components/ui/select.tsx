'use client';
import { Check, ChevronDown } from 'lucide-react';
import { Select as S } from 'radix-ui';
import { Children, isValidElement, type ReactElement, type ReactNode } from 'react';
import { fieldClass } from '@/components/ui/input';
import { cn } from '@/lib/utils';

/* Radix Select with the props of a native <select> (`value`, `onChange(e)` and <option>
   children) so call sites stay simple. Never the OS list. */

const EMPTY = '__empty__';

export interface SelectProps {
  value?: string | number;
  onChange?(e: { target: { value: string } }): void;
  children?: ReactNode;
  className?: string;
  disabled?: boolean;
  'aria-label'?: string;
  id?: string;
}

function options(children: ReactNode): { value: string; label: ReactNode; disabled?: boolean }[] {
  return Children.toArray(children).flatMap((c) => {
    if (!isValidElement(c)) return [];
    const el = c as ReactElement<{ value?: string | number; children?: ReactNode; disabled?: boolean }>;
    if (el.type === 'option') return [{ value: String(el.props.value ?? ''), label: el.props.children, disabled: el.props.disabled }];
    return options(el.props.children);
  });
}

export function Select({ value, onChange, children, className, disabled, id, 'aria-label': ariaLabel }: SelectProps) {
  const opts = options(children);
  const v = value === undefined || value === '' ? EMPTY : String(value);
  return (
    <S.Root value={v} disabled={disabled} onValueChange={(nv) => onChange?.({ target: { value: nv === EMPTY ? '' : nv } })}>
      <S.Trigger id={id} aria-label={ariaLabel} className={cn(fieldClass, 'flex h-8 items-center justify-between gap-1.5 text-left data-[placeholder]:text-faint data-[state=open]:border-ring [&>span]:truncate', className)}>
        <S.Value />
        <S.Icon asChild>
          <ChevronDown className="size-3.5 shrink-0 text-muted-foreground" />
        </S.Icon>
      </S.Trigger>
      <S.Portal>
        <S.Content position="popper" sideOffset={4} className="z-[60] max-h-[min(var(--radix-select-content-available-height),320px)] min-w-[var(--radix-select-trigger-width)] overflow-hidden rounded-xl border border-border bg-popover text-[13px] shadow-lg animate-in fade-in zoom-in-98 data-[side=bottom]:slide-in-from-top-1 data-[side=top]:slide-in-from-bottom-1 data-[side=left]:slide-in-from-right-1 data-[side=right]:slide-in-from-left-1 duration-150 ease-out-soft data-[state=closed]:animate-out data-[state=closed]:fade-out data-[state=closed]:zoom-out-98 data-[state=closed]:duration-100">
          <S.Viewport className="p-1">
            {opts.map((o) => (
              <S.Item
                key={o.value || EMPTY}
                value={o.value === '' ? EMPTY : o.value}
                disabled={o.disabled}
                className="relative flex h-8 cursor-default select-none items-center rounded-lg pl-2 pr-7 outline-none data-[disabled]:opacity-50 data-[highlighted]:bg-hover"
              >
                <S.ItemText>{o.label}</S.ItemText>
                <S.ItemIndicator className="absolute right-2 flex items-center">
                  <Check className="size-3.5 text-signal" />
                </S.ItemIndicator>
              </S.Item>
            ))}
          </S.Viewport>
        </S.Content>
      </S.Portal>
    </S.Root>
  );
}

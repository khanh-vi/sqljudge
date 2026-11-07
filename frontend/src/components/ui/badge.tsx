import * as React from 'react';
import { cva, type VariantProps } from 'class-variance-authority';
import { cn } from '@/lib/utils';

export const badgeVariants = cva(
  'inline-flex items-center rounded-md border px-2.5 py-0.5 text-xs font-semibold transition-colors focus:outline-none focus:ring-2 focus:ring-zinc-400 focus:ring-offset-2',
  {
    variants: {
      variant: {
        default: 'border-transparent bg-zinc-900 text-zinc-50 shadow dark:bg-zinc-50 dark:text-zinc-900',
        secondary: 'border-transparent bg-zinc-100 text-zinc-900 dark:bg-zinc-800 dark:text-zinc-50',
        destructive: 'border-transparent bg-red-500 text-zinc-50 shadow dark:bg-red-900 dark:text-zinc-50',
        outline: 'text-zinc-950 dark:text-zinc-50 border-zinc-200 dark:border-zinc-800',
        success: 'border-emerald-500/30 bg-emerald-500/10 text-emerald-500 dark:border-emerald-500/30 dark:bg-emerald-500/10 dark:text-emerald-400',
        warning: 'border-amber-500/30 bg-amber-500/10 text-amber-500 dark:border-amber-500/30 dark:bg-amber-500/10 dark:text-amber-400',
        danger: 'border-rose-500/30 bg-rose-500/10 text-rose-500 dark:border-rose-500/30 dark:bg-rose-500/10 dark:text-rose-400',
        info: 'border-blue-500/30 bg-blue-500/10 text-blue-500 dark:border-blue-500/30 dark:bg-blue-500/10 dark:text-blue-400',
      },
    },
    defaultVariants: {
      variant: 'default',
    },
  }
);

export interface BadgeProps
  extends React.HTMLAttributes<HTMLDivElement>,
    VariantProps<typeof badgeVariants> {}

export function Badge({ className, variant, ...props }: BadgeProps) {
  return <div className={cn(badgeVariants({ variant }), className)} {...props} />;
}

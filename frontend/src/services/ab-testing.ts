/**
 * Fulgor (輝煌) Client-Side A/B Testing & Feature Experimentation Engine
 * Tracks variant assignments and user engagement telemetry.
 */

'use client';

import { useState, useEffect } from 'react';

export interface Experiment {
  id: string;
  name: string;
  description: string;
  variants: string[];
  defaultVariant: string;
}

export const REGISTERED_EXPERIMENTS: Record<string, Experiment> = {
  'workspace-diff-layout': {
    id: 'workspace-diff-layout',
    name: 'Workspace Diff Layout Variant',
    description: 'A/B test testing Unified Tabs vs Side-by-Side 2-Column Diff comparison',
    variants: ['tabs', 'side-by-side'],
    defaultVariant: 'tabs',
  },
  'portal-density': {
    id: 'portal-density',
    name: 'Problemset Table Density',
    description: 'A/B test testing Compact Brutalist density vs Standard Comfortable density',
    variants: ['compact', 'standard'],
    defaultVariant: 'compact',
  },
};

const STORAGE_PREFIX = 'fulgor_ab_exp_';

export function getExperimentVariant(experimentId: string): string {
  if (typeof window === 'undefined') {
    return REGISTERED_EXPERIMENTS[experimentId]?.defaultVariant ?? 'control';
  }

  const exp = REGISTERED_EXPERIMENTS[experimentId];
  if (!exp) return 'control';

  const stored = localStorage.getItem(`${STORAGE_PREFIX}${experimentId}`);
  if (stored && exp.variants.includes(stored)) {
    return stored;
  }

  // Deterministic pseudo-random assignment based on Math.random or user hash
  const chosenIndex = Math.floor(Math.random() * exp.variants.length);
  const chosen = exp.variants[chosenIndex];
  localStorage.setItem(`${STORAGE_PREFIX}${experimentId}`, chosen);
  return chosen;
}

export function setExperimentVariant(experimentId: string, variant: string): void {
  if (typeof window === 'undefined') return;
  const exp = REGISTERED_EXPERIMENTS[experimentId];
  if (exp && exp.variants.includes(variant)) {
    localStorage.setItem(`${STORAGE_PREFIX}${experimentId}`, variant);
  }
}

export function trackExperimentEvent(experimentId: string, eventName: string, meta?: Record<string, unknown>): void {
  const variant = getExperimentVariant(experimentId);
  // Log telemetry event (can be flushed to backend analytics / k6 metrics)
  if (process.env.NODE_ENV !== 'production') {
    console.debug(`[A/B Telemetry] Exp: ${experimentId} | Variant: ${variant} | Event: ${eventName}`, meta);
  }
}

export function useExperiment(experimentId: string): {
  variant: string;
  setVariant: (variant: string) => void;
  track: (eventName: string, meta?: Record<string, unknown>) => void;
} {
  const [variant, setVariantState] = useState<string>(() => {
    return REGISTERED_EXPERIMENTS[experimentId]?.defaultVariant ?? 'control';
  });

  useEffect(() => {
    const assigned = getExperimentVariant(experimentId);
    setVariantState(assigned);
  }, [experimentId]);

  const setVariant = (v: string) => {
    setExperimentVariant(experimentId, v);
    setVariantState(v);
  };

  const track = (eventName: string, meta?: Record<string, unknown>) => {
    trackExperimentEvent(experimentId, eventName, meta);
  };

  return { variant, setVariant, track };
}

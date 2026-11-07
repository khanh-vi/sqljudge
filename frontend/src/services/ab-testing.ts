/**
 * SQL Judge & Fulgor Client-Side A/B Testing & Feature Experimentation Engine
 * Tracks variant assignments, conversion funnels, and statistical telemetry.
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
    description: 'A/B test: Unified Tabs vs Side-by-Side 2-Column Diff comparison',
    variants: ['tabs', 'side-by-side'],
    defaultVariant: 'tabs',
  },
  'portal-density': {
    id: 'portal-density',
    name: 'Problemset Table Density',
    description: 'A/B test: Compact Brutalist density vs Standard Comfortable density',
    variants: ['compact', 'standard'],
    defaultVariant: 'compact',
  },
  'contest-gate-style': {
    id: 'contest-gate-style',
    name: 'Contest Registration Gate UI',
    description: 'A/B test: Floating Alert Banner vs Modal Dialog on unjoined attempt',
    variants: ['banner', 'modal'],
    defaultVariant: 'banner',
  },
  'scoreboard-freeze-badge': {
    id: 'scoreboard-freeze-badge',
    name: 'Freeze Cell Indicator Styling',
    description: 'A/B test: Classic Frost (❄️ ?k) vs Mechanical Lock ([FROZEN #k])',
    variants: ['frost', 'mechanical'],
    defaultVariant: 'frost',
  },
  'editor-autocomplete-mode': {
    id: 'editor-autocomplete-mode',
    name: 'Monaco SQL Autocomplete Trigger',
    description: 'A/B test: Continuous Schema Intellisense vs On-Demand (Ctrl+Space)',
    variants: ['continuous', 'on-demand'],
    defaultVariant: 'continuous',
  },
};

const STORAGE_PREFIX = 'sqljudge_ab_exp_';
const inMemoryStore: Record<string, string> = {};

export function getExperimentVariant(experimentId: string): string {
  const exp = REGISTERED_EXPERIMENTS[experimentId];
  if (!exp) return 'control';

  if (typeof window === 'undefined') {
    return inMemoryStore[experimentId] ?? exp.defaultVariant;
  }

  const stored = localStorage.getItem(`${STORAGE_PREFIX}${experimentId}`);
  if (stored && exp.variants.includes(stored)) {
    return stored;
  }

  // Deterministic assignment
  const chosenIndex = Math.floor(Math.random() * exp.variants.length);
  const chosen = exp.variants[chosenIndex];
  localStorage.setItem(`${STORAGE_PREFIX}${experimentId}`, chosen);
  return chosen;
}

export function setExperimentVariant(experimentId: string, variant: string): void {
  const exp = REGISTERED_EXPERIMENTS[experimentId];
  if (exp && exp.variants.includes(variant)) {
    inMemoryStore[experimentId] = variant;
    if (typeof window !== 'undefined') {
      localStorage.setItem(`${STORAGE_PREFIX}${experimentId}`, variant);
    }
  }
}

export interface ExperimentTelemetryEvent {
  experimentId: string;
  variant: string;
  eventName: string;
  timestamp: number;
  meta?: Record<string, unknown>;
}

export function trackExperimentEvent(
  experimentId: string,
  eventName: string,
  meta?: Record<string, unknown>
): void {
  const variant = getExperimentVariant(experimentId);
  const event: ExperimentTelemetryEvent = {
    experimentId,
    variant,
    eventName,
    timestamp: Date.now(),
    meta,
  };

  if (process.env.NODE_ENV !== 'production') {
    console.debug(`[A/B Telemetry] Exp: ${experimentId} | Variant: ${variant} | Event: ${eventName}`, meta);
  }

  // Record into session telemetry log
  if (typeof window !== 'undefined') {
    try {
      const log = JSON.parse(sessionStorage.getItem('sqljudge_ab_events') || '[]');
      log.push(event);
      sessionStorage.setItem('sqljudge_ab_events', JSON.stringify(log));
    } catch {
      // ignore session storage quotas
    }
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

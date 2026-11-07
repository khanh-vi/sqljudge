/**
 * Fulgor (輝煌) SQL AST Validator Hook
 * Coordinates background Web Worker execution with 150ms debounce
 */

'use client';

import { useEffect, useRef, useState, useCallback } from 'react';
import {
  SqlDialect,
  ProblemMode,
  AstMarker,
  AstAnalysisSummary,
  WorkerValidateRequest,
  WorkerValidateResponse,
} from '../types/fulgor';

interface UseSqlValidatorProps {
  sql: string;
  dialect: SqlDialect;
  mode: ProblemMode;
  allowedTables: string[];
  forbiddenKeywords: string[];
  debounceMs?: number;
}

export function useSqlValidator({
  sql,
  dialect,
  mode,
  allowedTables,
  forbiddenKeywords,
  debounceMs = 150,
}: UseSqlValidatorProps) {
  const workerRef = useRef<Worker | null>(null);
  const requestIdRef = useRef<number>(0);
  const debounceTimerRef = useRef<NodeJS.Timeout | null>(null);

  const [markers, setMarkers] = useState<AstMarker[]>([]);
  const [summary, setSummary] = useState<AstAnalysisSummary>({
    isValid: true,
    statementType: 'SELECT',
    referencedTables: [],
    forbiddenKeywordsUsed: [],
    dialect,
    mode,
  });
  const [isValidating, setIsValidating] = useState<boolean>(false);

  // Initialize Web Worker strictly on client
  useEffect(() => {
    if (typeof window === 'undefined') return;

    try {
      const worker = new Worker(new URL('./sql-ast.worker.ts', import.meta.url));

      worker.onmessage = (event: MessageEvent<WorkerValidateResponse>) => {
        const { requestId, markers: nextMarkers, summary: nextSummary } = event.data;
        // Ignore stale responses
        if (requestId === requestIdRef.current) {
          setMarkers(nextMarkers);
          setSummary(nextSummary);
          setIsValidating(false);
        }
      };

      workerRef.current = worker;
    } catch (err) {
      console.warn('Could not initialize SQL AST Web Worker, running fallback', err);
    }

    return () => {
      if (workerRef.current) {
        workerRef.current.terminate();
        workerRef.current = null;
      }
    };
  }, []);

  // Post validation requests with debounce
  const triggerValidation = useCallback(() => {
    clearTimeout(debounceTimerRef.current ?? undefined);

    setIsValidating(true);
    debounceTimerRef.current = setTimeout(() => {
      requestIdRef.current += 1;
      const req: WorkerValidateRequest = {
        requestId: requestIdRef.current,
        sql,
        dialect,
        mode,
        allowedTables,
        forbiddenKeywords,
      };

      if (workerRef.current) {
        workerRef.current.postMessage(req);
      } else {
        setIsValidating(false);
      }
    }, debounceMs);
  }, [sql, dialect, mode, allowedTables, forbiddenKeywords, debounceMs]);

  useEffect(() => {
    triggerValidation();
    return () => {
      clearTimeout(debounceTimerRef.current ?? undefined);
    };
  }, [triggerValidation]);

  return {
    markers,
    summary,
    isValidating,
  };
}

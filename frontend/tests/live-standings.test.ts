import assert from 'node:assert/strict';
import { test } from 'node:test';
import { AxumApiDataProvider } from '../src/services/data-provider';

// Exercise both public adapter paths with the same snapshots the Rust server emits.
test('standings keep their penalty in minutes across HTTP and live updates', async (t) => {
  const row = {
    rank: 1, user_id: 1, username: 'student', full_name: 'Student',
    total_score: 5, total_penalty_sec: 15900, problem_breakdown: {},
  };
  const provider = new AxumApiDataProvider('http://localhost');
  const streamUrls: string[] = [];
  const streamHeaders: Array<HeadersInit | undefined> = [];
  const frames = [15900, 0, 15960].map((seconds) =>
    `data: ${JSON.stringify([{ ...row, total_penalty_sec: seconds }])}\n\n`);
  t.mock.method(globalThis, 'fetch', async (url: string, init?: RequestInit) => {
    if (!String(url).endsWith('/stream')) return Response.json({ standings: [row] });
    streamUrls.push(String(url));
    streamHeaders.push(init?.headers);
    const encoder = new TextEncoder();
    // Split one frame across two chunks to cover frames that arrive in pieces.
    const chunks = [frames[0].slice(0, 20), frames[0].slice(20), frames[1], frames[2]];
    return new Response(new ReadableStream({
      start(controller) {
        for (const chunk of chunks) controller.enqueue(encoder.encode(chunk));
        controller.close();
      },
    }), { headers: { 'content-type': 'text/event-stream' } });
  });
  const initial = await provider.getContestStandings('round');
  assert.equal(initial[0].total_penalty_min, 265);

  const originalWindow = Object.getOwnPropertyDescriptor(globalThis, 'window');
  try {
    Object.defineProperty(globalThis, 'window', { value: {}, configurable: true });
    const minutes: number[] = [];
    const stop = provider.subscribeContestStandings('round', ([standing]) => minutes.push(standing.total_penalty_min));
    for (let i = 0; i < 100 && minutes.length < 3; i += 1) await new Promise((resolve) => setTimeout(resolve, 10));
    stop();
    assert.deepEqual(minutes, [265, 0, 266]);
    // The token must never be part of the URL.
    assert.ok(streamUrls.length >= 1);
    assert.ok(streamUrls.every((url) => !url.includes('token')), streamUrls.join(', '));
  } finally {
    if (originalWindow) Object.defineProperty(globalThis, 'window', originalWindow);
    else Reflect.deleteProperty(globalThis, 'window');
  }
});

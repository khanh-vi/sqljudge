import assert from 'node:assert/strict';
import { test } from 'node:test';
import { AxumApiDataProvider } from '../src/services/data-provider';

// Exercise both public adapter paths with the same snapshots the Rust server emits.
test('standings keep their penalty in minutes across HTTP and live updates', async (t) => {
  const row = {
    rank: 1, user_id: 1, username: 'student', full_name: 'Student',
    total_score: 5, total_penalty_sec: 15900, problem_breakdown: {},
  };
  const httpMock = t.mock.method(globalThis, 'fetch', async () => Response.json({ standings: [row] }));
  const provider = new AxumApiDataProvider('http://localhost');
  const initial = await provider.getContestStandings('round');
  assert.equal(initial[0].total_penalty_min, 265);
  httpMock.mock.restore();

  // The live stream is read with fetch + Authorization header, never ?token= in the URL (#83).
  const frames = [15900, 0, 15960]
    .map((seconds) => `data: ${JSON.stringify([{ ...row, total_penalty_sec: seconds }])}\n\n`)
    .join('');
  const calls: Array<{ url: string; headers: Record<string, string> }> = [];
  t.mock.method(globalThis, 'fetch', async (url: string, init?: RequestInit) => {
    calls.push({ url: String(url), headers: (init?.headers ?? {}) as Record<string, string> });
    // Keep the stream open after the frames, like the server does.
    const body = new ReadableStream<Uint8Array>({
      start(controller) { controller.enqueue(new TextEncoder().encode(frames)); },
    });
    return new Response(body, { headers: { 'Content-Type': 'text/event-stream' } });
  });

  const session = JSON.stringify({ token: 'secret-jwt', user: { username: 'student' } });
  const storage = { getItem: (key: string) => (key === 'sqljudge_auth_session' ? session : null) };
  const original = Object.getOwnPropertyDescriptor(globalThis, 'window');
  try {
    Object.defineProperty(globalThis, 'window', {
      value: { localStorage: storage, setTimeout, clearTimeout },
      configurable: true,
    });
    const minutes: number[] = [];
    const stop = provider.subscribeContestStandings('round', ([standing]) => minutes.push(standing.total_penalty_min));
    for (let i = 0; i < 50 && minutes.length < 3; i++) await new Promise((r) => setTimeout(r, 10));
    stop();
    assert.deepEqual(minutes, [265, 0, 266]);
    assert.equal(calls.length, 1);
    assert.equal(calls[0].url, 'http://localhost/api/v1/contests/round/stream');
    assert.ok(!calls[0].url.includes('token='));
    assert.equal(calls[0].headers.Authorization, 'Bearer secret-jwt');
  } finally {
    if (original) Object.defineProperty(globalThis, 'window', original);
    else Reflect.deleteProperty(globalThis, 'window');
  }
});

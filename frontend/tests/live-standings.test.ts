import assert from 'node:assert/strict';
import { test } from 'node:test';
import { AxumApiDataProvider } from '../src/services/data-provider';

// Exercise both public adapter paths with the same snapshots the Rust server emits.
test('standings keep their penalty in minutes across HTTP and live updates', async (t) => {
  const row = {
    rank: 1, user_id: 1, username: 'student', full_name: 'Student',
    total_score: 5, total_penalty_sec: 15900, problem_breakdown: {},
  };
  t.mock.method(globalThis, 'fetch', async () => Response.json({ standings: [row] }));
  const provider = new AxumApiDataProvider('http://localhost');
  const initial = await provider.getContestStandings('round');
  assert.equal(initial[0].total_penalty_min, 265);

  const source: Pick<EventSource, 'onmessage' | 'close'> = { onmessage: null, close() {} };
  const originals = ['window', 'EventSource'].map((key) => [key, Object.getOwnPropertyDescriptor(globalThis, key)] as const);
  try {
    Object.defineProperty(globalThis, 'window', { value: {}, configurable: true });
    Object.defineProperty(globalThis, 'EventSource', { value: function () { return source; }, configurable: true });
    const minutes: number[] = [];
    const stop = provider.subscribeContestStandings('round', ([standing]) => minutes.push(standing.total_penalty_min));
    for (const seconds of [15900, 0, 15960]) {
      const data = JSON.stringify([{ ...row, total_penalty_sec: seconds }]);
      source.onmessage?.call(source as EventSource, new MessageEvent('message', { data }));
    }
    stop();
    assert.deepEqual(minutes, [265, 0, 266]);
  } finally {
    for (const [key, descriptor] of originals) {
      if (descriptor) Object.defineProperty(globalThis, key, descriptor);
      else Reflect.deleteProperty(globalThis, key);
    }
  }
});

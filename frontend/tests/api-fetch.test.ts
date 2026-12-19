import assert from 'node:assert/strict';
import test from 'node:test';
import { apiFetch } from '../src/services/api-fetch';

test('only an ngrok API gets the header that skips the ngrok warning page', async () => {
  const realFetch = globalThis.fetch;
  const seen: Headers[] = [];
  globalThis.fetch = (async (_url: string, init?: RequestInit) => {
    seen.push(new Headers(init?.headers));
    return new Response('[]');
  }) as typeof fetch;
  try {
    await apiFetch('https://demo.ngrok-free.dev/api/v1/problems', { headers: { Authorization: 'Bearer t' } });
    await apiFetch('https://sqljudge.onrender.com/api/v1/problems', { headers: { Authorization: 'Bearer t' } });
  } finally {
    globalThis.fetch = realFetch;
  }
  assert.equal(seen[0].get('ngrok-skip-browser-warning'), '1');
  assert.equal(seen[0].get('Authorization'), 'Bearer t');
  assert.equal(seen[1].has('ngrok-skip-browser-warning'), false);
  assert.equal(seen[1].get('Authorization'), 'Bearer t');
});

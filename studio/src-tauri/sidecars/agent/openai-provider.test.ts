import { describe, it, expect, vi, afterEach } from 'vitest';
import { OpenAICompatibleProvider } from './providers/openai.js';

// Records the body of every chat request and answers with an empty turn.
function stubFetch(): Array<Record<string, unknown>> {
  const bodies: Array<Record<string, unknown>> = [];
  vi.stubGlobal(
    'fetch',
    vi.fn(async (_url: string, init?: { body?: string }) => {
      if (init?.body) bodies.push(JSON.parse(init.body));
      return { ok: true, json: async () => ({ choices: [{ message: { content: 'ok' } }] }) };
    }),
  );
  return bodies;
}

async function oneTurn(baseURL: string): Promise<Record<string, unknown>> {
  const bodies = stubFetch();
  const provider = new OpenAICompatibleProvider({ system: 's', baseURL, model: 'm' });
  provider.addUser('hello');
  await provider.step([]);
  return bodies[0];
}

afterEach(() => {
  vi.unstubAllGlobals();
});

// Gemini's OpenAI-compatible endpoint answers HTTP 400 "Unknown name
// chat_template_kwargs" to any request that carries the key.
describe('chat_template_kwargs', () => {
  it('is sent to a model server on this machine', async () => {
    for (const url of ['http://localhost:8081/v1', 'http://127.0.0.1:8081/v1', 'http://[::1]:8081/v1']) {
      expect(await oneTurn(url)).toHaveProperty('chat_template_kwargs', { enable_thinking: false });
    }
  });

  it('is not sent to a hosted API', async () => {
    for (const url of [
      'https://generativelanguage.googleapis.com/v1beta/openai',
      'https://api.openai.com/v1',
      'http://localhost.example.com/v1',
    ]) {
      expect(await oneTurn(url)).not.toHaveProperty('chat_template_kwargs');
    }
  });
});

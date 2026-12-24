import { vi } from "vitest";

export interface Call {
  url: string;
  method: string;
  body: unknown;
}

type Reply = { status?: number; json: unknown };

/** Replaces `fetch`; each route answers its replies in order and repeats the last. */
export function fakeApi(routes: Record<string, Reply[]>): Call[] {
  const calls: Call[] = [];
  vi.stubGlobal("fetch", async (url: string, init?: RequestInit) => {
    const method = init?.method ?? "GET";
    const body = typeof init?.body === "string" ? JSON.parse(init.body) : init?.body;
    calls.push({ url, method, body });
    const replies = routes[`${method} ${url}`];
    if (!replies) throw new Error(`unexpected ${method} ${url}`);
    const reply = replies.length > 1 ? replies.shift()! : replies[0]!;
    return new Response(JSON.stringify(reply.json), { status: reply.status ?? 200 });
  });
  return calls;
}

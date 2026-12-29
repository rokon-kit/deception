import { mockIPC } from "@tauri-apps/api/mocks";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { render } from "@testing-library/react";
import type { ReactElement } from "react";
import { MemoryRouter, Route, Routes } from "react-router";
import { vi } from "vitest";

type Handlers = Record<string, unknown>;

/**
 * Renders with a fake backend. A handler is a fixed answer or a function of the
 * arguments; an unexpected command fails the test. Returns a spy on every call.
 */
export function renderWithBackend(element: ReactElement, handlers: Handlers, path = "/") {
  const calls = vi.fn<(command: string, args: unknown) => void>();
  mockIPC(
    (command, args) => {
      calls(command, args);
      if (!(command in handlers)) throw new Error(`unexpected command ${command}`);
      const handler = handlers[command];
      return typeof handler === "function" ? (handler as (input: unknown) => unknown)(args) : handler;
    },
    { shouldMockEvents: true },
  );
  const client = new QueryClient({ defaultOptions: { queries: { retry: false }, mutations: { retry: false } } });
  render(
    <QueryClientProvider client={client}>
      <MemoryRouter initialEntries={[path]}>
        <Routes>
          <Route path="/" element={element} />
          <Route path="*" element={<p>Another page</p>} />
        </Routes>
      </MemoryRouter>
    </QueryClientProvider>,
  );
  return calls;
}

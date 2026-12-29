import "@fontsource-variable/geist-mono";
import "@fontsource-variable/outfit/wght.css";
import "@fontsource/hind-siliguri/bengali-400.css";
import "@fontsource/hind-siliguri/bengali-500.css";
import "@fontsource/hind-siliguri/bengali-600.css";
import "@/index.css";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "@/App";

// Decided at build time, so the demo backend is never part of a real build.
if (import.meta.env.MODE === "mock") {
  const { installMockBackend } = await import("@/mock/backend");
  installMockBackend();
}

const client = new QueryClient({
  // The backend is local: a failure is an answer, not a network glitch.
  defaultOptions: { queries: { retry: false, staleTime: 2_000 }, mutations: { retry: false } },
});

const root = document.getElementById("root");
if (!root) throw new Error("index.html has no #root element");
createRoot(root).render(
  <StrictMode>
    <QueryClientProvider client={client}>
      <App />
    </QueryClientProvider>
  </StrictMode>,
);

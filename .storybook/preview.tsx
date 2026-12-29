import "@fontsource-variable/geist-mono";
import "@fontsource-variable/outfit/wght.css";
import "@fontsource/hind-siliguri/bengali-400.css";
import "@fontsource/hind-siliguri/bengali-500.css";
import "@fontsource/hind-siliguri/bengali-600.css";
import "../src/index.css";
import type { Preview } from "@storybook/react-vite";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import { useEffect } from "react";
import { MemoryRouter } from "react-router";
import { installMockBackend } from "../src/mock/backend";

installMockBackend({ empty: false });
const client = new QueryClient();

const preview: Preview = {
  globalTypes: {
    theme: { description: "Theme", toolbar: { icon: "contrast", items: ["light", "dark"], dynamicTitle: true } },
  },
  initialGlobals: { theme: "light" },
  parameters: { layout: "padded", backgrounds: { disable: true } },
  decorators: [
    function WithApp(Story, { globals }) {
      const dark = globals.theme === "dark";
      useEffect(() => {
        document.documentElement.classList.toggle("dark", dark);
      }, [dark]);
      return (
        <QueryClientProvider client={client}>
          <MemoryRouter>
            <Story />
          </MemoryRouter>
        </QueryClientProvider>
      );
    },
  ],
};

export default preview;

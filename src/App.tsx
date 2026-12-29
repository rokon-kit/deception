import { MotionConfig } from "framer-motion";
import { useEffect } from "react";
import { HashRouter, Navigate, Route, Routes } from "react-router";
import { Layout } from "@/components/Layout";
import { useBackendEvents } from "@/lib/useBackendEvents";
import { Dashboard } from "@/pages/Dashboard";
import { Active, EngagementPage } from "@/pages/Engagements";
import { Findings } from "@/pages/Findings";
import { NewEngagement } from "@/pages/NewEngagement";
import { Reports } from "@/pages/Reports";
import { Settings } from "@/pages/Settings";
import { useUi } from "@/store/ui";

export function App() {
  useBackendEvents();
  const theme = useUi((state) => state.theme);
  useEffect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark");
  }, [theme]);
  return (
    <MotionConfig reducedMotion="user">
      <HashRouter>
        <Routes>
          <Route element={<Layout />}>
            <Route index element={<Dashboard />} />
            <Route path="new" element={<NewEngagement />} />
            <Route path="active" element={<Active />} />
            <Route path="engagements/:id" element={<EngagementPage />} />
            <Route path="findings" element={<Findings />} />
            <Route path="reports" element={<Reports />} />
            <Route path="settings" element={<Settings />} />
            <Route path="*" element={<Navigate to="/" replace />} />
          </Route>
        </Routes>
      </HashRouter>
    </MotionConfig>
  );
}

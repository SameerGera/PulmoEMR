import { QueryClientProvider } from "@tanstack/react-query";
import { AppShell } from "./components/shell/AppShell";
import { queryClient } from "./lib/queryClient";

export function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <AppShell />
    </QueryClientProvider>
  );
}

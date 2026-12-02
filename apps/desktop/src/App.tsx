import { EmptyState } from "./components/EmptyState";
import { FileTable } from "./components/FileTable";
import { StatusBar } from "./components/StatusBar";
import { Toolbar } from "./components/Toolbar";
import { useArchiveStore } from "./store/useArchiveStore";
import "./styles/app.css";

export default function App() {
  const entries = useArchiveStore((state) => state.entries);
  const status = useArchiveStore((state) => state.status);
  const isReady = status === "ready";

  return (
    <div className="app-shell zx-app">
      <Toolbar canExtract={isReady && entries.length > 0} />
      <main className="zx-main">
        {isReady ? <FileTable entries={entries} /> : <EmptyState />}
      </main>
      <StatusBar entries={entries} />
    </div>
  );
}

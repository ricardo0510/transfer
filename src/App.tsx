import { useState, useEffect } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import DeviceList from "./components/DeviceList";
import ClipboardPanel from "./components/ClipboardPanel";
import FileTransfer from "./components/FileTransfer";
import StatusBar from "./components/StatusBar";
import Toast from "./components/Toast";
import "./App.css";

interface DeviceInfo {
  id: string;
  name: string;
  ip: string;
  port: number;
  os_type: string;
}

interface ClipboardEntry {
  content: string;
  from_device: string;
  timestamp: number;
}

interface TransferProgress {
  file_name: string;
  bytes_sent: number;
  total_bytes: number;
  status: string;
}

interface FileReceived {
  name: string;
  path: string;
  size: number;
}

interface ToastItem {
  id: string;
  icon: string;
  message: string;
}

function App() {
  const [devices, setDevices] = useState<DeviceInfo[]>([]);
  const [selectedDevice, setSelectedDevice] = useState<DeviceInfo | null>(null);
  const [clipboardHistory, setClipboardHistory] = useState<ClipboardEntry[]>(
    [],
  );
  const [transfers, setTransfers] = useState<TransferProgress[]>([]);
  const [receivedFiles, setReceivedFiles] = useState<FileReceived[]>([]);
  const [syncEnabled, setSyncEnabled] = useState(true);
  const [activeTab, setActiveTab] = useState<"clipboard" | "files">(
    "clipboard",
  );
  const [myInfo, setMyInfo] = useState<Record<string, string>>({});
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const addToast = (icon: string, message: string) => {
    const id = Date.now().toString();
    setToasts((prev) => [...prev, { id, icon, message }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 4000);
  };

  const removeToast = (id: string) => {
    setToasts((prev) => prev.filter((t) => t.id !== id));
  };

  useEffect(() => {
    // Fetch initial data
    invoke<Record<string, string>>("get_my_info")
      .then(setMyInfo)
      .catch(console.error);
    invoke<DeviceInfo[]>("get_devices").then(setDevices).catch(console.error);
    invoke<ClipboardEntry[]>("get_clipboard_history")
      .then(setClipboardHistory)
      .catch(console.error);
    invoke<boolean>("get_sync_enabled")
      .then(setSyncEnabled)
      .catch(console.error);

    // Listen for events
    const unlisten1 = listen<DeviceInfo[]>("devices-changed", (event) => {
      setDevices(event.payload);
      addToast("📡", "设备列表已更新");
    });

    const unlisten2 = listen<ClipboardEntry>("clipboard-changed", (event) => {
      setClipboardHistory((prev) => {
        const newHistory = [event.payload, ...prev];
        return newHistory.slice(0, 50);
      });
    });

    const unlisten3 = listen<TransferProgress>("transfer-progress", (event) => {
      const p = event.payload;
      setTransfers((prev) => {
        const existing = prev.findIndex((t) => t.file_name === p.file_name);
        if (existing >= 0) {
          const next = [...prev];
          next[existing] = p;
          return next;
        }
        return [p, ...prev];
      });

      if (p.status === "done") {
        addToast("✅", `${p.file_name} 发送成功`);
      } else if (p.status === "error") {
        addToast("❌", `${p.file_name} 发送失败`);
      }
    });

    const unlisten4 = listen<FileReceived>("file-received", (event) => {
      const f = event.payload;
      setReceivedFiles((prev) => [f, ...prev]);
      addToast("📥", `收到文件: ${f.name}`);
    });

    return () => {
      unlisten1.then((fn) => fn());
      unlisten2.then((fn) => fn());
      unlisten3.then((fn) => fn());
      unlisten4.then((fn) => fn());
    };
  }, []);

  const handleToggleSync = async (enabled: boolean) => {
    await invoke("set_sync_enabled", { enabled });
    setSyncEnabled(enabled);
  };

  return (
    <div className="app-layout">
      {/* Sidebar */}
      <aside className="sidebar">
        <div className="sidebar-header">
          <h1>⚡ Transfer</h1>
          <div className="subtitle">跨平台传输助手</div>
        </div>
        <DeviceList
          devices={devices}
          selectedDevice={selectedDevice}
          onSelect={setSelectedDevice}
        />
      </aside>

      {/* Main */}
      <div className="main-content">
        <div className="tab-bar">
          <button
            className={`tab ${activeTab === "clipboard" ? "active" : ""}`}
            onClick={() => setActiveTab("clipboard")}
          >
            📋 剪贴板同步
          </button>
          <button
            className={`tab ${activeTab === "files" ? "active" : ""}`}
            onClick={() => setActiveTab("files")}
          >
            📁 文件传输
          </button>
        </div>

        <div className="panel">
          {activeTab === "clipboard" ? (
            <ClipboardPanel
              history={clipboardHistory}
              selectedDevice={selectedDevice}
            />
          ) : (
            <FileTransfer
              selectedDevice={selectedDevice}
              transfers={transfers}
              receivedFiles={receivedFiles}
            />
          )}
        </div>

        <StatusBar
          myInfo={myInfo}
          deviceCount={devices.length}
          syncEnabled={syncEnabled}
          onToggleSync={handleToggleSync}
        />
      </div>

      {/* Toasts */}
      <Toast toasts={toasts} onRemove={removeToast} />
    </div>
  );
}

export default App;

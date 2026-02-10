import { invoke } from "@tauri-apps/api/core";

interface ClipboardEntry {
  content: string;
  from_device: string;
  timestamp: number;
}

interface DeviceInfo {
  id: string;
  name: string;
  ip: string;
  port: number;
  os_type: string;
}

interface ClipboardPanelProps {
  history: ClipboardEntry[];
  selectedDevice: DeviceInfo | null;
}

function formatTime(timestamp: number): string {
  const date = new Date(timestamp * 1000);
  const now = new Date();
  const diff = Math.floor((now.getTime() - date.getTime()) / 1000);

  if (diff < 60) return "刚刚";
  if (diff < 3600) return `${Math.floor(diff / 60)} 分钟前`;
  if (diff < 86400) return `${Math.floor(diff / 3600)} 小时前`;
  return date.toLocaleDateString("zh-CN", {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

function truncate(str: string, maxLen: number): string {
  if (str.length <= maxLen) return str;
  return str.slice(0, maxLen) + "...";
}

export default function ClipboardPanel({
  history,
  selectedDevice,
}: ClipboardPanelProps) {
  const copyToLocal = async (content: string) => {
    try {
      await navigator.clipboard.writeText(content);
    } catch {
      // Fallback: use a textarea
      const ta = document.createElement("textarea");
      ta.value = content;
      document.body.appendChild(ta);
      ta.select();
      document.execCommand("copy");
      document.body.removeChild(ta);
    }
  };

  const sendToDevice = async (content: string) => {
    if (!selectedDevice) return;
    try {
      await invoke("send_clipboard_to_device", {
        targetDeviceId: selectedDevice.id,
        content,
      });
    } catch (e) {
      console.error("Failed to send clipboard:", e);
    }
  };

  if (history.length === 0) {
    return (
      <div className="clipboard-panel">
        <div className="empty-state">
          <div className="icon">📋</div>
          <h3>暂无剪贴板记录</h3>
          <p>复制任何文本内容，它将自动同步到所有已连接设备</p>
        </div>
      </div>
    );
  }

  return (
    <div className="clipboard-panel">
      {history.map((entry, index) => (
        <div key={`${entry.timestamp}-${index}`} className="clipboard-item">
          <div className="clipboard-item-header">
            <div className="clipboard-item-source">
              <span className="badge">{entry.from_device}</span>
            </div>
            <div className="clipboard-item-time">
              {formatTime(entry.timestamp)}
            </div>
          </div>
          <div
            className={`clipboard-item-content ${
              entry.content.length > 200 ? "overflow" : ""
            }`}
          >
            {truncate(entry.content, 500)}
          </div>
          <div className="clipboard-item-actions">
            <button
              className="btn btn-sm"
              onClick={() => copyToLocal(entry.content)}
            >
              📋 复制
            </button>
            {selectedDevice && (
              <button
                className="btn btn-sm"
                onClick={() => sendToDevice(entry.content)}
              >
                📤 发送到 {selectedDevice.name}
              </button>
            )}
          </div>
        </div>
      ))}
    </div>
  );
}

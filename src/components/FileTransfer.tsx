import { useState, useCallback } from "react";
import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

interface DeviceInfo {
  id: string;
  name: string;
  ip: string;
  port: number;
  os_type: string;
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

interface FileTransferProps {
  selectedDevice: DeviceInfo | null;
  transfers: TransferProgress[];
  receivedFiles: FileReceived[];
}

function formatSize(bytes: number): string {
  if (bytes === 0) return "0 B";
  const units = ["B", "KB", "MB", "GB"];
  const i = Math.floor(Math.log(bytes) / Math.log(1024));
  return (bytes / Math.pow(1024, i)).toFixed(1) + " " + units[i];
}

function getFileIcon(name: string): string {
  const ext = name.split(".").pop()?.toLowerCase() || "";
  const iconMap: Record<string, string> = {
    pdf: "📕",
    doc: "📘",
    docx: "📘",
    xls: "📗",
    xlsx: "📗",
    ppt: "📙",
    pptx: "📙",
    zip: "🗜️",
    rar: "🗜️",
    "7z": "🗜️",
    jpg: "🖼️",
    jpeg: "🖼️",
    png: "🖼️",
    gif: "🖼️",
    webp: "🖼️",
    svg: "🖼️",
    mp4: "🎬",
    mov: "🎬",
    avi: "🎬",
    mp3: "🎵",
    wav: "🎵",
    flac: "🎵",
    txt: "📄",
    md: "📝",
    js: "📜",
    ts: "📜",
    py: "🐍",
    rs: "🦀",
  };
  return iconMap[ext] || "📎";
}

export default function FileTransfer({
  selectedDevice,
  transfers,
  receivedFiles,
}: FileTransferProps) {
  const [isDragOver, setIsDragOver] = useState(false);

  const sendFile = useCallback(
    async (filePath: string) => {
      if (!selectedDevice) return;
      try {
        await invoke("send_file", {
          targetDeviceId: selectedDevice.id,
          filePath,
        });
      } catch (e) {
        console.error("Send file error:", e);
      }
    },
    [selectedDevice],
  );

  const handleBrowse = async () => {
    if (!selectedDevice) return;
    try {
      const result = await open({
        multiple: true,
        directory: false,
      });
      if (result) {
        // result is a string or string[] depending on `multiple`
        const paths = Array.isArray(result) ? result : [result];
        for (const p of paths) {
          await sendFile(p);
        }
      }
    } catch (e) {
      console.error("File dialog error:", e);
    }
  };

  const handleDrop = async (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragOver(false);

    if (!selectedDevice) return;

    const files = e.dataTransfer.files;
    for (let i = 0; i < files.length; i++) {
      const file = files[i];
      // In Tauri, we can get the file path from the drop event
      // The path is available via webkitRelativePath or Tauri's drag-drop
      const path = (file as any).path;
      if (path) {
        await sendFile(path);
      }
    }
  };

  const handleDragOver = (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragOver(true);
  };

  const handleDragLeave = () => {
    setIsDragOver(false);
  };

  const allItems = [
    ...transfers.map((t) => ({ type: "transfer" as const, data: t })),
    ...receivedFiles.map((f) => ({ type: "received" as const, data: f })),
  ];

  return (
    <div className="file-transfer-panel">
      {/* Drop Zone */}
      <div
        className={`drop-zone ${isDragOver ? "drag-over" : ""}`}
        onDragOver={handleDragOver}
        onDragLeave={handleDragLeave}
        onDrop={handleDrop}
        onClick={!selectedDevice ? undefined : handleBrowse}
      >
        <div className="icon">
          {!selectedDevice ? "🔗" : isDragOver ? "📥" : "📤"}
        </div>
        <h3>
          {!selectedDevice
            ? "请先选择目标设备"
            : isDragOver
              ? "释放以发送文件"
              : "拖拽文件到此处发送"}
        </h3>
        <p>
          {!selectedDevice
            ? "在左侧设备列表中选择一个在线设备"
            : `文件将发送到 ${selectedDevice.name}`}
        </p>
        {selectedDevice && (
          <button className="btn btn-primary browse-btn" onClick={handleBrowse}>
            📂 选择文件
          </button>
        )}
      </div>

      {/* Transfer History */}
      {allItems.length > 0 && (
        <div className="transfer-list">
          <div className="transfer-list-title">传输记录</div>
          {allItems.map((item, index) => {
            if (item.type === "transfer") {
              const t = item.data as TransferProgress;
              const percent =
                t.total_bytes > 0
                  ? Math.round((t.bytes_sent / t.total_bytes) * 100)
                  : 0;
              return (
                <div key={`t-${index}`} className="transfer-item">
                  <div className="transfer-item-icon">
                    {getFileIcon(t.file_name)}
                  </div>
                  <div className="transfer-item-info">
                    <div className="transfer-item-name">{t.file_name}</div>
                    <div className="transfer-item-meta">
                      {formatSize(t.bytes_sent)} / {formatSize(t.total_bytes)}
                      {t.status === "sending" && ` · ${percent}%`}
                    </div>
                    {t.status === "sending" && (
                      <div className="transfer-item-progress">
                        <div
                          className="transfer-item-progress-bar"
                          style={{ width: `${percent}%` }}
                        />
                      </div>
                    )}
                  </div>
                  <span className={`transfer-item-status ${t.status}`}>
                    {t.status === "sending"
                      ? "发送中"
                      : t.status === "done"
                        ? "已完成"
                        : "失败"}
                  </span>
                </div>
              );
            } else {
              const f = item.data as FileReceived;
              return (
                <div key={`r-${index}`} className="transfer-item">
                  <div className="transfer-item-icon">
                    {getFileIcon(f.name)}
                  </div>
                  <div className="transfer-item-info">
                    <div className="transfer-item-name">{f.name}</div>
                    <div className="transfer-item-meta">
                      {formatSize(f.size)} · 已保存到下载文件夹
                    </div>
                  </div>
                  <span className="transfer-item-status received">已接收</span>
                </div>
              );
            }
          })}
        </div>
      )}
    </div>
  );
}

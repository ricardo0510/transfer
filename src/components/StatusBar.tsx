interface StatusBarProps {
  myInfo: Record<string, string>;
  deviceCount: number;
  syncEnabled: boolean;
  onToggleSync: (enabled: boolean) => void;
}

export default function StatusBar({
  myInfo,
  deviceCount,
  syncEnabled,
  onToggleSync,
}: StatusBarProps) {
  return (
    <div className="status-bar">
      <div className="status-bar-left">
        <div className="status-indicator">
          <span className="status-dot online" />
          <span>服务运行中</span>
        </div>
        <span>
          {myInfo.ip || "..."}:{myInfo.port || "..."}
        </span>
        <span>{deviceCount} 台设备在线</span>
      </div>
      <div className="status-bar-right">
        <div className="sync-toggle" onClick={() => onToggleSync(!syncEnabled)}>
          <span>剪贴板同步</span>
          <div className={`toggle-track ${syncEnabled ? "on" : ""}`}>
            <div className="toggle-knob" />
          </div>
        </div>
      </div>
    </div>
  );
}

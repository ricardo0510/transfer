interface DeviceInfo {
  id: string;
  name: string;
  ip: string;
  port: number;
  os_type: string;
}

interface DeviceListProps {
  devices: DeviceInfo[];
  selectedDevice: DeviceInfo | null;
  onSelect: (device: DeviceInfo) => void;
}

function getOSIcon(osType: string): string {
  switch (osType.toLowerCase()) {
    case "windows":
      return "🪟";
    case "macos":
    case "darwin":
      return "🍎";
    case "linux":
      return "🐧";
    default:
      return "💻";
  }
}

function getOSClass(osType: string): string {
  switch (osType.toLowerCase()) {
    case "windows":
      return "windows";
    case "macos":
    case "darwin":
      return "macos";
    case "linux":
      return "linux";
    default:
      return "windows";
  }
}

export default function DeviceList({
  devices,
  selectedDevice,
  onSelect,
}: DeviceListProps) {
  return (
    <div className="device-section">
      <div className="device-section-title">在线设备 ({devices.length})</div>

      {devices.length === 0 ? (
        <div className="no-devices">
          <div className="icon">📡</div>
          <div>正在搜索局域网设备...</div>
          <p>请确保其他设备也运行了 Transfer 应用</p>
        </div>
      ) : (
        devices.map((device) => (
          <div
            key={device.id}
            className={`device-card ${
              selectedDevice?.id === device.id ? "active" : ""
            }`}
            onClick={() => onSelect(device)}
          >
            <div className={`device-avatar ${getOSClass(device.os_type)}`}>
              {getOSIcon(device.os_type)}
            </div>
            <div className="device-info">
              <div className="device-name">{device.name}</div>
              <div className="device-ip">
                {device.ip}:{device.port}
              </div>
            </div>
            <div className="device-status-dot" />
          </div>
        ))
      )}
    </div>
  );
}

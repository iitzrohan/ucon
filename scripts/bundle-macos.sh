#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
APP_NAME="ucon"
APP_DIR="${ROOT_DIR}/${APP_NAME}.app"
CONTENTS_DIR="${APP_DIR}/Contents"
MACOS_DIR="${CONTENTS_DIR}/MacOS"
RESOURCES_DIR="${CONTENTS_DIR}/Resources"

CARGO_FLAGS=("--release")
if [[ "${1:-}" == "--offline" ]]; then
    CARGO_FLAGS+=("--offline")
fi

if [[ "${SKIP_WEB_BUILD:-0}" == "1" ]] || { [[ -f "${ROOT_DIR}/web/dist/index.html" ]] && [[ ! -d "${ROOT_DIR}/web/node_modules" ]]; }; then
    echo "==> Using pre-built ucon Web UI (web/dist)..."
else
    echo "==> Building ucon Web UI (web/dist)..."
    if [[ -x "${ROOT_DIR}/web/node_modules/.bin/vite" ]]; then
        (cd "${ROOT_DIR}/web" && ./node_modules/.bin/tsc --noEmit && ./node_modules/.bin/vite build)
    else
        (cd "${ROOT_DIR}/web" && npm run build)
    fi
fi

echo "==> Building native Rust binaries (ucon-desktop, ucon CLI)..."
(cd "${ROOT_DIR}" && cargo build "${CARGO_FLAGS[@]}" -p ucon-desktop -p ucon-cli)

echo "==> Assembling ${APP_DIR}..."
rm -rf "${APP_DIR}"
mkdir -p "${MACOS_DIR}" "${RESOURCES_DIR}/web"

cp "${ROOT_DIR}/target/release/ucon-desktop" "${MACOS_DIR}/ucon-desktop"
cp "${ROOT_DIR}/target/release/ucon" "${MACOS_DIR}/ucon"
cp -R "${ROOT_DIR}/web/dist/." "${RESOURCES_DIR}/web/"
chmod +x "${MACOS_DIR}/ucon-desktop" "${MACOS_DIR}/ucon"

# Generate crisp native macOS AppIcon.icns directly in Python (stdlib only)
if command -v python3 >/dev/null 2>&1; then
    echo "==> Generating native macOS AppIcon.icns..."
    python3 - "${RESOURCES_DIR}/AppIcon.icns" << 'PYEOF'
import math, struct, sys, zlib

out_icns = sys.argv[1]

def encode_png(w, h, rgba):
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    raw = bytearray()
    stride = w * 4
    for y in range(h):
        raw.append(0)
        raw.extend(rgba[y * stride:(y + 1) * stride])
    ihdr = struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(raw), 6)) + chunk(b"IEND", b"")

def clamp01(v):
    return 0.0 if v < 0.0 else (1.0 if v > 1.0 else v)

def smoothstep(edge0, edge1, x):
    t = clamp01((x - edge0) / (edge1 - edge0))
    return t * t * (3.0 - 2.0 * t)

def render_icon(size):
    buf = bytearray(size * size * 4)
    inv = 1.0 / size
    aa = 1.5 * inv
    for py in range(size):
        y = (py + 0.5) * inv
        for px in range(size):
            x = (px + 0.5) * inv
            qx = abs(x - 0.5) - 0.23
            qy = abs(y - 0.5) - 0.23
            sdf = math.hypot(max(qx, 0.0), max(qy, 0.0)) + min(max(qx, qy), 0.0) - 0.19
            alpha = 1.0 - smoothstep(-aa, aa, sdf)
            if alpha <= 0.001:
                continue

            g = clamp01(x * 0.4 + y * 0.6)
            r = 12.0 + 18.0 * g
            gr = 18.0 + 24.0 * g
            b = 32.0 + 38.0 * g

            border = 1.0 - smoothstep(0.0, 0.018, abs(sdf))
            r += (45.0 - r) * border * 0.5
            gr += (212.0 - gr) * border * 0.5
            b += (191.0 - b) * border * 0.5

            # Stylized U-arc + dual analog dots representing ucon
            dx, dy = x - 0.5, y - 0.52
            dist = math.hypot(dx, dy)
            ring = 1.0 - smoothstep(0.032 - aa, 0.032 + aa, abs(dist - 0.255))
            if dy > -0.02:
                r = r * (1.0 - ring) + 45.0 * ring
                gr = gr * (1.0 - ring) + 212.0 * ring
                b = b * (1.0 - ring) + 191.0 * ring

            # Vertical stems of the U
            for sx in (0.245, 0.755):
                if 0.29 <= y <= 0.52:
                    stem = 1.0 - smoothstep(0.032 - aa, 0.032 + aa, abs(x - sx))
                    r = r * (1.0 - stem) + 45.0 * stem
                    gr = gr * (1.0 - stem) + 212.0 * stem
                    b = b * (1.0 - stem) + 191.0 * stem

            # Dual stick nodes
            d1 = math.hypot(x - 0.39, y - 0.44)
            s1 = 1.0 - smoothstep(0.062 - aa, 0.062 + aa, d1)
            r = r * (1.0 - s1) + 56.0 * s1
            gr = gr * (1.0 - s1) + 189.0 * s1
            b = b * (1.0 - s1) + 248.0 * s1

            d2 = math.hypot(x - 0.61, y - 0.44)
            s2 = 1.0 - smoothstep(0.062 - aa, 0.062 + aa, d2)
            r = r * (1.0 - s2) + 167.0 * s2
            gr = gr * (1.0 - s2) + 139.0 * s2
            b = b * (1.0 - s2) + 250.0 * s2

            idx = (py * size + px) * 4
            buf[idx] = int(clamp01(r / 255.0) * 255)
            buf[idx + 1] = int(clamp01(gr / 255.0) * 255)
            buf[idx + 2] = int(clamp01(b / 255.0) * 255)
            buf[idx + 3] = int(alpha * 255)
    return buf

entries = [
    (b"icp4", 16),
    (b"icp5", 32),
    (b"ic11", 32),
    (b"ic12", 64),
    (b"ic07", 128),
    (b"ic08", 256),
    (b"ic13", 256),
    (b"ic09", 512),
    (b"ic14", 512),
]
png_cache = {}
body = bytearray()
for tag, sz in entries:
    if sz not in png_cache:
        png_cache[sz] = encode_png(sz, sz, render_icon(sz))
    png = png_cache[sz]
    body.extend(tag)
    body.extend(struct.pack(">I", 8 + len(png)))
    body.extend(png)

with open(out_icns, "wb") as f:
    f.write(b"icns" + struct.pack(">I", 8 + len(body)) + body)
PYEOF
fi

cat > "${CONTENTS_DIR}/Info.plist" << 'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>ucon</string>
    <key>CFBundleExecutable</key>
    <string>ucon-desktop</string>
    <key>CFBundleIconFile</key>
    <string>AppIcon</string>
    <key>CFBundleIdentifier</key>
    <string>io.ucon.app</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>ucon</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>0.4.0</string>
    <key>CFBundleVersion</key>
    <string>4</string>
    <key>LSMinimumSystemVersion</key>
    <string>13.0</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key>
    <true/>
    <key>NSBluetoothAlwaysUsageDescription</key>
    <string>ucon uses Bluetooth HID to monitor and configure connected wireless controllers without interrupting native macOS game input.</string>
    <key>NSRemovableVolumesUsageDescription</key>
    <string>ucon needs Removable Volumes access to communicate with USB controller bootloaders for flash backups and firmware updates.</string>
    <key>NSAppTransportSecurity</key>
    <dict>
        <key>NSAllowsLocalNetworking</key>
        <true/>
    </dict>
</dict>
</plist>
EOF

if command -v codesign >/dev/null 2>&1; then
    echo "==> Ad-hoc signing ${APP_DIR}..."
    codesign --force --deep --sign - "${APP_DIR}"
fi

echo "==> Done! Launch with: open \"${APP_DIR}\""

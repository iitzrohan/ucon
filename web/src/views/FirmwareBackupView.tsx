import {
  AlertTriangle,
  CheckCircle2,
  ChevronDown,
  ChevronRight,
  Copy,
  Download,
  FileCheck2,
  FlaskConical,
  HardDriveDownload,
  RefreshCw,
  Search,
  ShieldCheck,
  Target,
  Terminal,
  Upload,
  Wrench,
  Zap,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { parseUfwBuffer } from '../lib/ufw';
import {
  type CachedUfwEntry,
  type ConnectRelease,
  type DiscoveredDevice,
  type FirmwareVersion,
  type TransportKind,
  type UbootDeviceInfo,
  type UfwImage,
  isUfwValid,
} from '../lib/types';

interface Props {
  transportKind: TransportKind;
  device: DiscoveredDevice | null;
  firmware: FirmwareVersion | null;
  ubootPresent: boolean;
  busy: boolean;
  latestRelease: ConnectRelease | null;
  cachedUfws: CachedUfwEntry[];
  selectedUfw: { path: string; info: UfwImage } | null;
  lastProbe: UbootDeviceInfo | null;
  fwLogs: string[];
  onSelectUfw: (entry: { path: string; info: UfwImage }) => void;
  onCheckCdn: () => void;
  onFetchLatestUfws: () => void;
  onUploadUfwToBridge: (fileName: string, bytes: Uint8Array) => Promise<void>;
  onProbeUboot: (alreadyInUboot: boolean) => void;
  onBackupFlash: (alreadyInUboot: boolean) => void;
  onFlashUfw: (path: string, dryRun: boolean, alreadyInUboot: boolean) => void;
  onExportJsonBackup: () => void;
  onImportJsonBackup: (jsonText: string) => void;
  onCalibration: (state: number) => void;
}

/** Normalize JieLi compact versions like "3.56" -> "3.5.6" to match controller HID reports. */
function normalizeFwVersion(raw: string): string {
  const clean = raw.trim().replace(/^v/i, '');
  const compact = /^(\d+)\.(\d)(\d)$/.exec(clean);
  if (compact) return `${compact[1]}.${compact[2]}.${compact[3]}`;
  return clean;
}

function compareFwVersions(a: string, b: string): number {
  const pa = normalizeFwVersion(a)
    .split('.')
    .map((n) => Number.parseInt(n, 10) || 0);
  const pb = normalizeFwVersion(b)
    .split('.')
    .map((n) => Number.parseInt(n, 10) || 0);
  const len = Math.max(pa.length, pb.length);
  for (let i = 0; i < len; i++) {
    const diff = (pa[i] ?? 0) - (pb[i] ?? 0);
    if (diff !== 0) return diff;
  }
  return 0;
}

export function FirmwareBackupView({
  transportKind,
  device,
  firmware,
  ubootPresent,
  busy,
  latestRelease,
  cachedUfws,
  selectedUfw,
  lastProbe,
  fwLogs,
  onSelectUfw,
  onCheckCdn,
  onFetchLatestUfws,
  onUploadUfwToBridge,
  onProbeUboot,
  onBackupFlash,
  onFlashUfw,
  onExportJsonBackup,
  onImportJsonBackup,
  onCalibration,
}: Props) {
  const [alreadyInUboot, setAlreadyInUboot] = useState(ubootPresent);
  const [advancedOpen, setAdvancedOpen] = useState(ubootPresent);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [copiedCmd, setCopiedCmd] = useState(false);
  const [parseErr, setParseErr] = useState<string | null>(null);
  const ufwInputRef = useRef<HTMLInputElement | null>(null);
  const jsonInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    setAlreadyInUboot(ubootPresent);
    if (ubootPresent) setAdvancedOpen(true);
  }, [ubootPresent]);

  const hasBridge = transportKind === 'bridge';
  const hasProfiles = device?.capabilities?.profiles !== false;
  const hasCalibration = device?.capabilities?.calibration !== false;
  const hasFwUpdate = device?.capabilities?.firmware_update !== false;
  const currentVerRaw = firmware?.controller || lastProbe?.flash_version_str || '';
  const targetVerRaw = selectedUfw?.info.version || (latestRelease ? '3.5.6' : '');
  const currentVer = currentVerRaw ? normalizeFwVersion(currentVerRaw) : '';
  const targetVer = targetVerRaw ? normalizeFwVersion(targetVerRaw) : '';
  const isUpToDate = Boolean(currentVer && targetVer && compareFwVersions(currentVer, targetVer) >= 0);
  const isWiredUsb = !device || (device.bus !== 'bluetooth' && device.bus !== 'dongle24_g');

  const canFlash =
    hasBridge &&
    !busy &&
    ((isWiredUsb && hasFwUpdate) || alreadyInUboot) &&
    Boolean(selectedUfw?.path) &&
    Boolean(selectedUfw && isUfwValid(selectedUfw.info));

  const latestLog = fwLogs.length > 0 ? fwLogs[fwLogs.length - 1] : null;

  const handleLocalUfwFile = async (file: File) => {
    setParseErr(null);
    try {
      const buf = new Uint8Array(await file.arrayBuffer());
      if (hasBridge) {
        await onUploadUfwToBridge(file.name, buf);
      } else {
        const info = await parseUfwBuffer(file.name, buf);
        onSelectUfw({ path: '', info });
      }
    } catch (e) {
      setParseErr(e instanceof Error ? e.message : String(e));
    }
  };

  const handleJsonFile = async (file: File) => {
    const text = await file.text();
    onImportJsonBackup(text);
  };

  return (
    <div className="space-y-5">
      <h2 className="font-display text-xl font-bold text-white">Firmware &amp; Backup</h2>

      {/* Primary Firmware Update Hero Card */}
      <div className="studio-card rounded-3xl p-6">
        <div className="flex flex-wrap items-center justify-between gap-5">
          <div className="flex items-center gap-4">
            <div
              className={`flex h-12 w-12 items-center justify-center rounded-2xl ring-1 ${
                isUpToDate
                  ? 'bg-emerald-400/10 text-emerald-300 ring-emerald-400/30'
                  : ubootPresent
                    ? 'bg-amber-400/10 text-amber-300 ring-amber-400/35'
                    : 'bg-teal-400/10 text-teal-300 ring-teal-400/30'
              }`}
            >
              {isUpToDate ? <CheckCircle2 className="h-6 w-6" /> : <ShieldCheck className="h-6 w-6" />}
            </div>

            <div>
              <div className="flex flex-wrap items-center gap-2.5">
                <span className="font-display text-2xl font-bold text-white">
                  {currentVer ? `v${currentVer}` : ubootPresent ? 'Bootloader' : 'Not Connected'}
                </span>
                {isUpToDate && (
                  <span className="rounded-full bg-emerald-400/15 px-2.5 py-0.5 text-[11px] font-semibold text-emerald-300 ring-1 ring-emerald-400/30">
                    Up to date
                  </span>
                )}
                {!isUpToDate && currentVer && targetVer && (
                  <span className="rounded-full bg-teal-400/15 px-2.5 py-0.5 text-[11px] font-semibold text-teal-200 ring-1 ring-teal-400/35">
                    v{targetVer} available
                  </span>
                )}
                {ubootPresent && (
                  <span className="rounded-full bg-amber-400/15 px-2.5 py-0.5 font-mono-code text-[11px] font-semibold text-amber-300 ring-1 ring-amber-400/35">
                    Recovery Ready
                  </span>
                )}
              </div>

              <div className="mt-1 flex flex-wrap items-center gap-x-3 gap-y-1 font-mono-code text-[11px] text-slate-400">
                <span>{device?.description || (ubootPresent ? 'BR23 Bootloader (4c4a:2342)' : 'No device')}</span>
                {latestRelease && <span>· Package v{latestRelease.version}</span>}
                {lastProbe && (
                  <span className="text-purple-300">
                    · {lastProbe.flash_product_id} (0x{lastProbe.chip_key.toString(16).toUpperCase().padStart(4, '0')})
                  </span>
                )}
              </div>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={busy}
              onClick={onCheckCdn}
              className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-3.5 py-2 text-xs font-semibold text-slate-200 hover:border-teal-400/50 hover:text-white disabled:opacity-40"
            >
              <RefreshCw className={`h-3.5 w-3.5 text-sky-400 ${busy ? 'animate-spin' : ''}`} />
              Check Updates
            </button>

            {hasBridge && !selectedUfw?.path && (
              <button
                type="button"
                disabled={busy}
                onClick={onFetchLatestUfws}
                className="inline-flex items-center gap-1.5 rounded-xl bg-teal-400 px-4 py-2 text-xs font-bold text-slate-950 hover:bg-teal-300 disabled:opacity-40"
              >
                <Download className="h-3.5 w-3.5" />
                Download Firmware
              </button>
            )}

            {hasBridge && selectedUfw?.path && (
              <button
                type="button"
                disabled={!canFlash}
                onClick={() => setConfirmOpen(true)}
                className={`inline-flex items-center gap-1.5 rounded-xl px-4 py-2 text-xs font-bold disabled:opacity-40 ${
                  isUpToDate
                    ? 'border border-white/15 bg-white/[0.07] text-white hover:border-teal-400/50'
                    : 'bg-teal-400 text-slate-950 hover:bg-teal-300'
                }`}
              >
                <Zap className="h-3.5 w-3.5" />
                {isUpToDate ? `Reinstall v${targetVer}` : `Update to v${targetVer}`}
              </button>
            )}
          </div>
        </div>

        {/* Minimal inline status bar while running or after an operation */}
        {(busy || latestLog || ((!isWiredUsb || !hasFwUpdate) && device && !alreadyInUboot)) && (
          <div className="mt-4 flex flex-wrap items-center justify-between gap-2 rounded-2xl border border-white/[0.06] bg-black/40 px-4 py-2.5 text-xs">
            <span className="truncate font-mono-code text-[11px] text-slate-300">
              {!latestLog && device && !isWiredUsb
                ? 'Connect via USB-C cable in XInput mode to update firmware.'
                : !latestLog && device && !hasFwUpdate
                  ? 'Switch controller to USB-C XInput mode (hold View + Menu 2s) for firmware updates.'
                  : latestLog || 'Working...'}
            </span>
            {fwLogs.length > 0 && !advancedOpen && (
              <button
                type="button"
                onClick={() => setAdvancedOpen(true)}
                className="shrink-0 text-[11px] font-semibold text-teal-300 hover:text-teal-200"
              >
                View Log
              </button>
            )}
          </div>
        )}

        {!hasBridge && (
          <div className="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-amber-400/25 bg-amber-500/[0.06] px-4 py-3 text-xs">
            <span className="text-amber-200">
              Run <code className="font-mono-code text-teal-300">ucon serve</code> for USB firmware updates.
            </span>
            <button
              type="button"
              onClick={() => {
                navigator.clipboard?.writeText('ucon serve');
                setCopiedCmd(true);
                setTimeout(() => setCopiedCmd(false), 1800);
              }}
              className="inline-flex items-center gap-1 rounded-lg bg-white/10 px-2.5 py-1 text-[11px] font-medium text-white hover:bg-white/20"
            >
              <Copy className="h-3 w-3" />
              {copiedCmd ? 'Copied' : 'Copy'}
            </button>
          </div>
        )}
      </div>

      {/* Profiles & Calibration */}
      <div className="grid gap-5 lg:grid-cols-2">
        <div className="studio-card flex flex-wrap items-center justify-between gap-4 rounded-3xl p-5">
          <div>
            <div className="text-sm font-semibold text-white">Profiles &amp; Lighting Backup</div>
            <p className="mt-0.5 text-xs text-slate-400">
              {hasProfiles
                ? 'Export or restore all profiles as JSON.'
                : 'Switch to XInput or Bluetooth HID to export/import profiles.'}
            </p>
          </div>
          <div className="flex gap-2">
            <button
              type="button"
              disabled={busy || !hasProfiles}
              onClick={onExportJsonBackup}
              className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-3.5 py-2 text-xs font-semibold text-slate-200 hover:border-teal-400/50 disabled:opacity-40"
            >
              <Download className="h-3.5 w-3.5 text-teal-300" />
              Export
            </button>
            <button
              type="button"
              disabled={busy || !hasProfiles}
              onClick={() => jsonInputRef.current?.click()}
              className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-3.5 py-2 text-xs font-semibold text-slate-200 hover:border-sky-400/50 disabled:opacity-40"
            >
              <Upload className="h-3.5 w-3.5 text-sky-300" />
              Import
            </button>
            <input
              ref={jsonInputRef}
              type="file"
              accept=".json"
              className="hidden"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) handleJsonFile(f);
                e.target.value = '';
              }}
            />
          </div>
        </div>

        <div className="studio-card flex flex-wrap items-center justify-between gap-4 rounded-3xl p-5">
          <div>
            <div className="flex items-center gap-1.5 text-sm font-semibold text-white">
              <Target className="h-4 w-4 text-teal-400" />
              Stick &amp; Trigger Calibration
            </div>
            <p className="mt-0.5 text-xs text-slate-400">
              Pad shortcut: hold View + Menu + Home (2s), press A, rotate sticks &amp; pull triggers 3×, press A. Gyro: M + Capture (3s).
            </p>
          </div>
          <div className="flex gap-2">
            <button
              type="button"
              disabled={busy || !hasCalibration}
              onClick={() => onCalibration(1)}
              className="rounded-xl bg-teal-400/20 px-3.5 py-2 text-xs font-semibold text-teal-200 ring-1 ring-teal-400/35 hover:bg-teal-400/30 disabled:opacity-40"
            >
              Start
            </button>
            <button
              type="button"
              disabled={busy || !hasCalibration}
              onClick={() => onCalibration(0)}
              className="rounded-xl border border-white/10 bg-white/[0.05] px-3.5 py-2 text-xs font-semibold text-slate-200 hover:border-white/25 disabled:opacity-40"
            >
              Finish
            </button>
          </div>
        </div>
      </div>

      {/* Collapsible Advanced & Recovery Drawer */}
      <div className="studio-card overflow-hidden rounded-3xl">
        <button
          type="button"
          onClick={() => setAdvancedOpen((v) => !v)}
          className="flex w-full items-center justify-between px-5 py-4 text-left transition hover:bg-white/[0.02]"
        >
          <div className="flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-slate-400">
            <Wrench className="h-3.5 w-3.5 text-slate-400" />
            Advanced &amp; Recovery
          </div>
          {advancedOpen ? (
            <ChevronDown className="h-4 w-4 text-slate-500" />
          ) : (
            <ChevronRight className="h-4 w-4 text-slate-500" />
          )}
        </button>

        {advancedOpen && (
          <div className="grid gap-5 border-t border-white/[0.07] p-5 lg:grid-cols-12">
            {/* Manual Package Inspector */}
            <div className="space-y-3.5 lg:col-span-6">
              <div className="flex items-center justify-between">
                <span className="flex items-center gap-1.5 text-xs font-semibold text-slate-300">
                  <FileCheck2 className="h-3.5 w-3.5 text-teal-400" />
                  Firmware Package
                </span>
                <div className="flex gap-2">
                  {hasBridge && (
                    <button
                      type="button"
                      disabled={busy}
                      onClick={onFetchLatestUfws}
                      className="rounded-lg border border-white/10 bg-white/[0.04] px-2.5 py-1 text-[11px] font-medium text-slate-300 hover:border-teal-400/50 hover:text-white disabled:opacity-40"
                    >
                      Refresh Cache
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => ufwInputRef.current?.click()}
                    className="inline-flex items-center gap-1 rounded-lg border border-white/10 bg-white/[0.04] px-2.5 py-1 text-[11px] font-medium text-slate-200 hover:border-teal-400/50"
                  >
                    <Upload className="h-3 w-3" />
                    Load .ufw
                  </button>
                </div>
                <input
                  ref={ufwInputRef}
                  type="file"
                  accept=".ufw"
                  className="hidden"
                  onChange={(e) => {
                    const f = e.target.files?.[0];
                    if (f) handleLocalUfwFile(f);
                    e.target.value = '';
                  }}
                />
              </div>

              {cachedUfws.length > 0 && (
                <div className="flex flex-wrap gap-1.5">
                  {cachedUfws.map((c) => {
                    const sel = selectedUfw?.info.file_name === c.file_name;
                    return (
                      <button
                        key={c.path}
                        type="button"
                        onClick={() => onSelectUfw({ path: c.path, info: c.info })}
                        className={`rounded-lg border px-2 py-1 font-mono-code text-[10px] transition ${
                          sel
                            ? 'border-teal-400 bg-teal-400/15 text-teal-100'
                            : 'border-white/[0.08] bg-white/[0.03] text-slate-400 hover:border-white/25 hover:text-slate-200'
                        }`}
                      >
                        {c.file_name}
                      </button>
                    );
                  })}
                </div>
              )}

              {parseErr && (
                <div className="rounded-xl border border-rose-400/40 bg-rose-500/10 p-2.5 text-xs text-rose-200">
                  {parseErr}
                </div>
              )}

              {selectedUfw ? (
                <div className="studio-well space-y-2.5 rounded-2xl p-3.5 font-mono-code text-[11px]">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-semibold text-white">{selectedUfw.info.file_name}</span>
                    <span
                      className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                        isUfwValid(selectedUfw.info)
                          ? 'bg-emerald-400/15 text-emerald-300'
                          : 'bg-rose-400/15 text-rose-300'
                      }`}
                    >
                      {isUfwValid(selectedUfw.info) ? 'CRC OK' : 'CRC Error'}
                    </span>
                    {selectedUfw.info.chipkey !== null && (
                      <span className="rounded-full bg-purple-400/15 px-2 py-0.5 text-[10px] text-purple-200">
                        Key 0x{selectedUfw.info.chipkey.toString(16).toUpperCase().padStart(4, '0')}
                      </span>
                    )}
                    {lastProbe &&
                      selectedUfw.info.chipkey === lastProbe.chip_key &&
                      (selectedUfw.info.flash_header_pid === lastProbe.flash_product_id ||
                        selectedUfw.info.product_id === lastProbe.flash_product_id) && (
                        <span className="rounded-full bg-teal-400/15 px-2 py-0.5 text-[10px] font-semibold text-teal-200">
                          Matched
                        </span>
                      )}
                  </div>
                  <div className="grid grid-cols-2 gap-1.5 text-slate-400">
                    <div>
                      ID: <span className="text-slate-200">{selectedUfw.info.product_id || '—'}</span>
                    </div>
                    <div>
                      Ver: <span className="text-white">{selectedUfw.info.version || '—'}</span>
                    </div>
                    <div>
                      Chip: <span className="text-slate-200">{selectedUfw.info.chip}</span>
                    </div>
                    <div>
                      Addr:{' '}
                      <span className="text-sky-300">
                        0x{(selectedUfw.info.eoffset * 0x1000).toString(16).toUpperCase()}
                      </span>
                    </div>
                  </div>
                </div>
              ) : (
                <div
                  onDragOver={(e) => e.preventDefault()}
                  onDrop={(e) => {
                    e.preventDefault();
                    const f = e.dataTransfer.files[0];
                    if (f) handleLocalUfwFile(f);
                  }}
                  className="studio-well flex flex-col items-center justify-center rounded-2xl border-dashed border-white/15 p-6 text-center"
                >
                  <Upload className="mb-1.5 h-5 w-5 text-slate-500" />
                  <span className="text-xs text-slate-400">
                    Drop a <code className="font-mono-code text-teal-300">.ufw</code> file to inspect
                  </span>
                </div>
              )}
            </div>

            {/* Recovery Tools + Activity Log */}
            <div className="space-y-3.5 lg:col-span-6">
              {hasBridge && (
                <>
                  <label className="flex cursor-pointer items-center gap-2 text-xs text-slate-300">
                    <input
                      type="checkbox"
                      checked={alreadyInUboot}
                      onChange={(e) => setAlreadyInUboot(e.target.checked)}
                      className="h-3.5 w-3.5 accent-amber-400"
                    />
                    <span>Device already in bootloader</span>
                    {ubootPresent && (
                      <span className="rounded-full bg-amber-400/15 px-2 py-0.5 font-mono-code text-[10px] font-semibold text-amber-300">
                        4c4a:2342
                      </span>
                    )}
                  </label>

                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => onProbeUboot(alreadyInUboot)}
                      className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-3 py-1.5 text-xs font-semibold text-slate-200 hover:border-sky-400/50 disabled:opacity-40"
                    >
                      <Search className="h-3.5 w-3.5 text-sky-400" />
                      Probe Device
                    </button>
                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => onBackupFlash(alreadyInUboot)}
                      className="inline-flex items-center gap-1.5 rounded-xl border border-white/10 bg-white/[0.05] px-3 py-1.5 text-xs font-semibold text-slate-200 hover:border-teal-400/50 disabled:opacity-40"
                    >
                      <HardDriveDownload className="h-3.5 w-3.5 text-teal-300" />
                      Backup Flash (1 MB)
                    </button>
                    <button
                      type="button"
                      disabled={!canFlash}
                      onClick={() => selectedUfw && onFlashUfw(selectedUfw.path, true, alreadyInUboot)}
                      className="inline-flex items-center gap-1.5 rounded-xl border border-purple-400/35 bg-purple-500/15 px-3 py-1.5 text-xs font-semibold text-purple-200 hover:bg-purple-500/25 disabled:opacity-40"
                    >
                      <FlaskConical className="h-3.5 w-3.5" />
                      Dry-Run
                    </button>
                  </div>
                </>
              )}

              <div className="space-y-1">
                <div className="flex items-center gap-1.5 text-[10px] font-semibold uppercase tracking-wider text-slate-500">
                  <Terminal className="h-3 w-3" />
                  Activity Log
                </div>
                <div className="h-36 overflow-y-auto rounded-2xl border border-white/[0.07] bg-[#05070c] p-3 font-mono-code text-[11px] leading-relaxed text-slate-300">
                  {fwLogs.length === 0 ? (
                    <span className="text-slate-600">No activity yet.</span>
                  ) : (
                    fwLogs.map((l, i) => <div key={i}>{l}</div>)
                  )}
                </div>
              </div>
            </div>
          </div>
        )}
      </div>

      {/* Confirmation Modal */}
      {confirmOpen && selectedUfw && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/75 p-4 backdrop-blur-sm"
          onClick={() => setConfirmOpen(false)}
        >
          <div
            className="studio-card w-full max-w-md space-y-4 rounded-3xl border-teal-400/30 p-6"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center gap-2 text-white">
              <AlertTriangle className="h-5 w-5 text-amber-300" />
              <h3 className="font-display text-lg font-bold">Install Firmware v{selectedUfw.info.version}?</h3>
            </div>
            <div className="studio-well space-y-1 rounded-2xl p-3.5 font-mono-code text-xs text-slate-300">
              <div>{selectedUfw.info.file_name}</div>
              <div className="text-slate-400">
                {selectedUfw.info.product_id} · Key{' '}
                {selectedUfw.info.chipkey !== null
                  ? `0x${selectedUfw.info.chipkey.toString(16).toUpperCase().padStart(4, '0')}`
                  : 'NONE'}{' '}
                · {Math.round((selectedUfw.info.flash_bin_size ?? 0) / 1024)} KB
              </div>
            </div>
            <p className="text-xs text-slate-400">
              A full flash backup is saved automatically before updating. Keep USB-C connected until reboot finishes.
            </p>
            <div className="flex justify-end gap-2 pt-1">
              <button
                type="button"
                onClick={() => setConfirmOpen(false)}
                className="rounded-xl border border-white/10 bg-white/[0.05] px-4 py-2 text-xs font-semibold text-slate-300 hover:text-white"
              >
                Cancel
              </button>
              <button
                type="button"
                onClick={() => {
                  setConfirmOpen(false);
                  onFlashUfw(selectedUfw.path, false, alreadyInUboot);
                }}
                className="inline-flex items-center gap-1.5 rounded-xl bg-teal-400 px-4 py-2 text-xs font-bold text-slate-950 hover:bg-teal-300"
              >
                <Zap className="h-3.5 w-3.5" />
                Install Now
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

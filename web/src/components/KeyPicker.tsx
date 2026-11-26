import { Search, X } from 'lucide-react';
import { useMemo, useState } from 'react';
import { KEY_DEFS, type KeyCategory, keyName } from '../lib/keycodes';

interface Props {
  value: number;
  onChange: (code: number) => void;
  disabled?: boolean;
  compact?: boolean;
}

const CATEGORIES: ('All' | KeyCategory)[] = [
  'All',
  'Gamepad',
  'Stick',
  'Keyboard',
  'Mouse',
  'Media',
  'Special',
];

export function KeyPicker({ value, onChange, disabled = false, compact = false }: Props) {
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState('');
  const [cat, setCat] = useState<'All' | KeyCategory>('All');

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return KEY_DEFS.filter((k) => {
      if (cat !== 'All' && k.category !== cat) return false;
      if (!q) return true;
      return k.name.toLowerCase().includes(q) || String(k.code) === q;
    });
  }, [query, cat]);

  return (
    <>
      <button
        type="button"
        disabled={disabled}
        onClick={() => {
          setQuery('');
          setCat('All');
          setOpen(true);
        }}
        className={`inline-flex items-center justify-between gap-2 rounded-lg border transition ${
          compact ? 'px-2.5 py-1 text-xs min-w-[92px]' : 'px-3 py-1.5 text-xs min-w-[120px]'
        } ${
          disabled
            ? 'border-white/[0.04] bg-white/[0.02] text-slate-600 cursor-not-allowed'
            : value !== 0
              ? 'border-teal-400/35 bg-teal-400/10 text-teal-200 hover:border-teal-400/60'
              : 'border-white/10 bg-white/[0.04] text-slate-300 hover:border-white/25 hover:text-white'
        }`}
      >
        <span className="truncate font-medium">{keyName(value)}</span>
        <span className="font-mono-code text-[10px] opacity-55">▾</span>
      </button>

      {open && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
          onClick={() => setOpen(false)}
        >
          <div
            className="studio-card flex max-h-[540px] w-full max-w-lg flex-col overflow-hidden rounded-2xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between border-b border-white/[0.07] px-4 py-3">
              <div className="font-display text-sm font-semibold text-white">Select Target Binding</div>
              <button
                type="button"
                onClick={() => setOpen(false)}
                className="rounded-lg p-1 text-slate-400 hover:bg-white/10 hover:text-white"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="space-y-2.5 border-b border-white/[0.07] px-4 py-3">
              <div className="relative">
                <Search className="pointer-events-none absolute left-3 top-2.5 h-3.5 w-3.5 text-slate-500" />
                <input
                  autoFocus
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder="Search keys (e.g. A, Space, L-Shift, Mouse Left)..."
                  className="w-full rounded-xl border border-white/10 bg-black/40 py-2 pl-9 pr-3 text-xs text-white outline-none focus:border-teal-400/60"
                />
              </div>
              <div className="flex flex-wrap gap-1">
                {CATEGORIES.map((c) => (
                  <button
                    key={c}
                    type="button"
                    onClick={() => setCat(c)}
                    className={`rounded-lg px-2.5 py-1 text-[11px] font-medium transition ${
                      cat === c
                        ? 'bg-teal-400/20 text-teal-200 ring-1 ring-teal-400/40'
                        : 'bg-white/[0.04] text-slate-400 hover:text-white'
                    }`}
                  >
                    {c}
                  </button>
                ))}
              </div>
            </div>

            <div className="grid grid-cols-3 gap-1.5 overflow-y-auto p-4 sm:grid-cols-4">
              {filtered.map((k) => {
                const active = k.code === value;
                return (
                  <button
                    key={k.code}
                    type="button"
                    onClick={() => {
                      onChange(k.code);
                      setOpen(false);
                    }}
                    className={`rounded-lg border px-2.5 py-2 text-left text-xs transition ${
                      active
                        ? 'border-teal-400 bg-teal-400/20 font-semibold text-teal-100'
                        : 'border-white/[0.06] bg-white/[0.03] text-slate-300 hover:border-teal-400/40 hover:bg-white/[0.07] hover:text-white'
                    }`}
                  >
                    <div className="truncate">{k.name}</div>
                    <div className="font-mono-code text-[10px] text-slate-500">{k.category}</div>
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      )}
    </>
  );
}

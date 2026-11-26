import type { Cyclone2State, Rgb } from '../lib/types';

interface Props {
  state: Cyclone2State;
  activeProfile: number;
  selectedButton?: string | null;
  onSelectButton?: (name: string) => void;
  interactive?: boolean;
  tiltWithImu?: boolean;
  backButtonsSupported?: boolean;
  className?: string;
}

function cssRgb(c: Rgb, fallback = '#2dd4bf'): string {
  if (c.r === 0 && c.g === 0 && c.b === 0) return fallback;
  return `rgb(${c.r}, ${c.g}, ${c.b})`;
}

export function CycloneSvg({
  state,
  activeProfile,
  selectedButton,
  onSelectButton,
  interactive = false,
  tiltWithImu = false,
  backButtonsSupported = true,
  className = '',
}: Props) {
  const b = state.physical.buttons;
  const hat = state.mapped.hat;
  const lsX = state.mapped.left_stick.x * 16;
  const lsY = state.mapped.left_stick.y * 16;
  const rsX = state.mapped.right_stick.x * 16;
  const rsY = state.mapped.right_stick.y * 16;
  const ltPct = state.mapped.left_trigger / 255;
  const rtPct = state.mapped.right_trigger / 255;

  const homeCol = cssRgb(state.leds.home, '#1e293b');
  const llCol = cssRgb(state.leds.lower_left, '#1e293b');
  const lrCol = cssRgb(state.leds.lower_right, '#1e293b');
  const urCol = cssRgb(state.leds.upper_right, '#2dd4bf');

  const homeOn = state.leds.home.r + state.leds.home.g + state.leds.home.b > 12;
  const llOn = state.leds.lower_left.r + state.leds.lower_left.g + state.leds.lower_left.b > 12;
  const lrOn = state.leds.lower_right.r + state.leds.lower_right.g + state.leds.lower_right.b > 12;

  const dUp = hat === 'Up' || hat === 'UpLeft' || hat === 'UpRight';
  const dDown = hat === 'Down' || hat === 'DownLeft' || hat === 'DownRight';
  const dLeft = hat === 'Left' || hat === 'UpLeft' || hat === 'DownLeft';
  const dRight = hat === 'Right' || hat === 'UpRight' || hat === 'DownRight';

  // Gentle 3D tilt driven by live IMU accel when enabled
  const rollDeg = tiltWithImu ? Math.max(-14, Math.min(14, (state.imu.accel.x / 8192) * 14)) : 0;
  const pitchDeg = tiltWithImu ? Math.max(-10, Math.min(10, (state.imu.accel.y / 8192) * 10)) : 0;

  const btnStyle = (name: string, pressed: boolean) => {
    const sel = selectedButton === name;
    return {
      fill: pressed ? '#2dd4bf' : sel ? 'rgba(56, 189, 248, 0.25)' : '#161c2a',
      stroke: pressed ? '#99f6e4' : sel ? '#38bdf8' : 'rgba(255,255,255,0.16)',
      strokeWidth: pressed || sel ? 2 : 1.2,
      cursor: interactive ? 'pointer' : 'default',
    };
  };

  const pick = (name: string) => {
    if (interactive && onSelectButton) onSelectButton(name);
  };

  return (
    <div
      className={`relative select-none transition-transform duration-100 ease-out ${className}`}
      style={
        tiltWithImu
          ? { transform: `perspective(900px) rotateX(${pitchDeg}deg) rotateY(${rollDeg}deg)` }
          : undefined
      }
    >
      <svg viewBox="0 0 640 410" className="w-full h-auto drop-shadow-[0_26px_45px_rgba(0,0,0,0.75)]">
        <defs>
          <linearGradient id="c2Body" x1="0%" y1="0%" x2="0%" y2="100%">
            <stop offset="0%" stopColor="#1e2636" />
            <stop offset="48%" stopColor="#141925" />
            <stop offset="100%" stopColor="#0c1018" />
          </linearGradient>
          <linearGradient id="c2ShellInner" x1="0%" y1="0%" x2="100%" y2="100%">
            <stop offset="0%" stopColor="rgba(255,255,255,0.09)" />
            <stop offset="100%" stopColor="rgba(255,255,255,0.01)" />
          </linearGradient>
          <radialGradient id="stickCap" cx="38%" cy="32%" r="65%">
            <stop offset="0%" stopColor="#2e384d" />
            <stop offset="70%" stopColor="#181f2e" />
            <stop offset="100%" stopColor="#0f1420" />
          </radialGradient>
          <filter id="rgbGlow" x="-60%" y="-60%" width="220%" height="220%">
            <feGaussianBlur stdDeviation="8" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
          <filter id="softGlow" x="-40%" y="-40%" width="180%" height="180%">
            <feGaussianBlur stdDeviation="4" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>

        {/* Top Triggers (LT / RT) with live analog pressure fill */}
        <g onClick={() => pick('LT')} className={interactive ? 'cursor-pointer' : ''}>
          <rect
            x="128"
            y="22"
            width="92"
            height="20"
            rx="9"
            fill="#111622"
            stroke={selectedButton === 'LT' ? '#38bdf8' : 'rgba(255,255,255,0.12)'}
            strokeWidth={selectedButton === 'LT' ? 1.8 : 1}
          />
          <rect
            x="130"
            y="24"
            width={Math.max(0, 88 * ltPct)}
            height="16"
            rx="7"
            fill="#38bdf8"
            opacity={0.85}
          />
          <text x="174" y="36" textAnchor="middle" fill="#cbd5e1" fontSize="10" fontWeight="600" fontFamily="JetBrains Mono">
            LT {Math.round(ltPct * 100)}%
          </text>
        </g>

        <g onClick={() => pick('RT')} className={interactive ? 'cursor-pointer' : ''}>
          <rect
            x="420"
            y="22"
            width="92"
            height="20"
            rx="9"
            fill="#111622"
            stroke={selectedButton === 'RT' ? '#38bdf8' : 'rgba(255,255,255,0.12)'}
            strokeWidth={selectedButton === 'RT' ? 1.8 : 1}
          />
          <rect
            x={510 - Math.max(0, 88 * rtPct)}
            y="24"
            width={Math.max(0, 88 * rtPct)}
            height="16"
            rx="7"
            fill="#38bdf8"
            opacity={0.85}
          />
          <text x="466" y="36" textAnchor="middle" fill="#cbd5e1" fontSize="10" fontWeight="600" fontFamily="JetBrains Mono">
            RT {Math.round(rtPct * 100)}%
          </text>
        </g>

        {/* Bumpers LB / RB */}
        <path
          d="M 118 74 C 138 52, 206 46, 232 54 L 228 72 C 196 67, 146 72, 124 88 Z"
          {...btnStyle('LB', b.lb)}
          onClick={() => pick('LB')}
        />
        <text x="176" y="65" textAnchor="middle" fill={b.lb ? '#041214' : '#94a3b8'} fontSize="10" fontWeight="700" pointerEvents="none">
          LB
        </text>

        <path
          d="M 522 74 C 502 52, 434 46, 408 54 L 412 72 C 444 67, 494 72, 516 88 Z"
          {...btnStyle('RB', b.rb)}
          onClick={() => pick('RB')}
        />
        <text x="464" y="65" textAnchor="middle" fill={b.rb ? '#041214' : '#94a3b8'} fontSize="10" fontWeight="700" pointerEvents="none">
          RB
        </text>

        {/* Main Cyclone 2 Ergonomic Body Silhouette */}
        <path
          d="M 218 66
             C 254 60, 386 60, 422 66
             C 476 74, 526 94, 548 144
             C 568 190, 586 286, 562 344
             C 548 378, 514 390, 488 372
             C 464 355, 446 312, 422 288
             C 402 272, 378 268, 320 268
             C 262 268, 238 272, 218 288
             C 194 312, 176 355, 152 372
             C 126 390, 92 378, 78 344
             C 54 286, 72 190, 92 144
             C 114 94, 164 74, 218 66 Z"
          fill="url(#c2Body)"
          stroke="rgba(255,255,255,0.14)"
          strokeWidth="1.6"
        />

        {/* Subtle Inner Translucent Faceplate Accent */}
        <path
          d="M 224 76
             C 260 70, 380 70, 416 76
             C 460 83, 498 100, 518 142
             C 533 176, 540 226, 528 262
             C 510 250, 466 250, 434 268
             C 408 256, 378 255, 320 255
             C 262 255, 232 256, 206 268
             C 174 250, 130 250, 112 262
             C 100 226, 107 176, 122 142
             C 142 100, 180 83, 224 76 Z"
          fill="url(#c2ShellInner)"
          stroke="rgba(255,255,255,0.05)"
          strokeWidth="1"
        />

        {/* LIVE RGB ZONE: Left Grip Translucent Strip (lower_left) */}
        <path
          d="M 108 178 C 96 220, 88 284, 102 330"
          fill="none"
          stroke={llCol}
          strokeWidth="8"
          strokeLinecap="round"
          opacity={llOn ? 0.92 : 0.25}
          filter={llOn ? 'url(#rgbGlow)' : undefined}
        />
        <path
          d="M 108 178 C 96 220, 88 284, 102 330"
          fill="none"
          stroke={llOn ? '#ffffff' : 'rgba(255,255,255,0.12)'}
          strokeWidth="2"
          strokeLinecap="round"
          opacity={llOn ? 0.55 : 0.3}
        />

        {/* LIVE RGB ZONE: Right Grip Translucent Strip (lower_right) */}
        <path
          d="M 532 178 C 544 220, 552 284, 538 330"
          fill="none"
          stroke={lrCol}
          strokeWidth="8"
          strokeLinecap="round"
          opacity={lrOn ? 0.92 : 0.25}
          filter={lrOn ? 'url(#rgbGlow)' : undefined}
        />
        <path
          d="M 532 178 C 544 220, 552 284, 538 330"
          fill="none"
          stroke={lrOn ? '#ffffff' : 'rgba(255,255,255,0.12)'}
          strokeWidth="2"
          strokeLinecap="round"
          opacity={lrOn ? 0.55 : 0.3}
        />

        {/* LIVE RGB ZONE: Home Button Luminous Ring (home) */}
        <g onClick={() => pick('Home')} className={interactive ? 'cursor-pointer' : ''}>
          <circle
            cx="320"
            cy="126"
            r="22"
            fill="none"
            stroke={homeCol}
            strokeWidth="4"
            opacity={homeOn ? 0.95 : 0.3}
            filter={homeOn ? 'url(#rgbGlow)' : undefined}
          />
          <circle cx="320" cy="126" r="18" {...btnStyle('Home', b.home)} />
          <text x="320" y="130" textAnchor="middle" fill={b.home ? '#041214' : '#e2e8f0'} fontSize="11" fontWeight="700" pointerEvents="none">
            G
          </text>
        </g>

        {/* LIVE RGB ZONE: 4-LED Profile Bar (upper_right) */}
        <g>
          {[0, 1, 2, 3].map((i) => {
            const lit = activeProfile === i + 1;
            return (
              <rect
                key={i}
                x={292 + i * 16}
                y={160}
                width="10"
                height="4"
                rx="2"
                fill={lit ? urCol : 'rgba(255,255,255,0.12)'}
                filter={lit ? 'url(#softGlow)' : undefined}
              />
            );
          })}
        </g>

        {/* Center System Buttons: View, Capture, Menu, M */}
        <g onClick={() => pick('View')} className={interactive ? 'cursor-pointer' : ''}>
          <circle cx="268" cy="144" r="10" {...btnStyle('View', b.view)} />
          <rect x="263" y="140" width="6" height="5" fill="none" stroke={b.view ? '#041214' : '#94a3b8'} strokeWidth="1.2" pointerEvents="none" />
          <rect x="266" y="143" width="6" height="5" fill="none" stroke={b.view ? '#041214' : '#94a3b8'} strokeWidth="1.2" pointerEvents="none" />
        </g>
        <g onClick={() => pick('Menu')} className={interactive ? 'cursor-pointer' : ''}>
          <circle cx="372" cy="144" r="10" {...btnStyle('Menu', b.menu)} />
          <path d="M267 141" />
          <line x1="367" y1="141" x2="377" y2="141" stroke={b.menu ? '#041214' : '#94a3b8'} strokeWidth="1.3" pointerEvents="none" />
          <line x1="367" y1="144" x2="377" y2="144" stroke={b.menu ? '#041214' : '#94a3b8'} strokeWidth="1.3" pointerEvents="none" />
          <line x1="367" y1="147" x2="377" y2="147" stroke={b.menu ? '#041214' : '#94a3b8'} strokeWidth="1.3" pointerEvents="none" />
        </g>
        <g onClick={() => pick('Capture')} className={interactive ? 'cursor-pointer' : ''}>
          <rect x="309" y="176" width="22" height="12" rx="4" {...btnStyle('Capture', b.capture)} />
          <circle cx="320" cy="182" r="2.2" fill={b.capture ? '#041214' : '#94a3b8'} pointerEvents="none" />
        </g>
        <g opacity={backButtonsSupported ? 1 : 0.4}>
          <title>
            {backButtonsSupported
              ? 'M Function Button'
              : 'M is handled internally by firmware in DS4 / generic HID mode (live press telemetry requires XInput or Bluetooth HID)'}
          </title>
          <rect
            x="306"
            y="222"
            width="28"
            height="16"
            rx="6"
            fill={b.m ? '#2dd4bf' : '#121723'}
            stroke={b.m ? '#99f6e4' : 'rgba(255,255,255,0.15)'}
            strokeDasharray={backButtonsSupported ? undefined : '2 2'}
            strokeWidth="1.2"
          />
          <text x="320" y="233" textAnchor="middle" fill={b.m ? '#041214' : '#94a3b8'} fontSize="9.5" fontWeight="700">
            M
          </text>
        </g>

        {/* Left Analog Stick (Live Animated + LS click) */}
        <g onClick={() => pick('LS')} className={interactive ? 'cursor-pointer' : ''}>
          <circle
            cx="188"
            cy="148"
            r="34"
            fill="#0b0f18"
            stroke={b.ls ? '#2dd4bf' : selectedButton === 'LS' ? '#38bdf8' : 'rgba(255,255,255,0.12)'}
            strokeWidth={b.ls || selectedButton === 'LS' ? 2 : 1.4}
          />
          <circle cx={188 + lsX} cy={148 + lsY} r="22" fill="url(#stickCap)" stroke="rgba(255,255,255,0.18)" strokeWidth="1.4" />
          <circle cx={188 + lsX} cy={148 + lsY} r="13" fill="none" stroke="rgba(45,212,191,0.35)" strokeWidth="1" />
        </g>

        {/* Right Analog Stick (Live Animated + RS click) */}
        <g onClick={() => pick('RS')} className={interactive ? 'cursor-pointer' : ''}>
          <circle
            cx="390"
            cy="218"
            r="34"
            fill="#0b0f18"
            stroke={b.rs ? '#2dd4bf' : selectedButton === 'RS' ? '#38bdf8' : 'rgba(255,255,255,0.12)'}
            strokeWidth={b.rs || selectedButton === 'RS' ? 2 : 1.4}
          />
          <circle cx={390 + rsX} cy={218 + rsY} r="22" fill="url(#stickCap)" stroke="rgba(255,255,255,0.18)" strokeWidth="1.4" />
          <circle cx={390 + rsX} cy={218 + rsY} r="13" fill="none" stroke="rgba(167,139,250,0.4)" strokeWidth="1" />
        </g>

        {/* Mechanical D-Pad */}
        <g>
          <circle cx="250" cy="218" r="32" fill="#0d121d" stroke="rgba(255,255,255,0.08)" strokeWidth="1" />
          <rect x="241" y="191" width="18" height="20" rx="4" {...btnStyle('Up', dUp)} onClick={() => pick('Up')} />
          <rect x="241" y="225" width="18" height="20" rx="4" {...btnStyle('Down', dDown)} onClick={() => pick('Down')} />
          <rect x="223" y="209" width="20" height="18" rx="4" {...btnStyle('Left', dLeft)} onClick={() => pick('Left')} />
          <rect x="257" y="209" width="20" height="18" rx="4" {...btnStyle('Right', dRight)} onClick={() => pick('Right')} />
          <circle cx="250" cy="218" r="6" fill="#141a26" />
        </g>

        {/* Micro-Switch ABXY Cluster */}
        {[
          { name: 'Y', x: 454, y: 118, pressed: b.y, accent: '#fbbf24' },
          { name: 'X', x: 424, y: 148, pressed: b.x, accent: '#38bdf8' },
          { name: 'B', x: 484, y: 148, pressed: b.b, accent: '#f87171' },
          { name: 'A', x: 454, y: 178, pressed: b.a, accent: '#34d399' },
        ].map((btn) => {
          const st = btnStyle(btn.name, btn.pressed);
          return (
            <g key={btn.name} onClick={() => pick(btn.name)} className={interactive ? 'cursor-pointer' : ''}>
              <circle
                cx={btn.x}
                cy={btn.y}
                r="16"
                fill={btn.pressed ? btn.accent : st.fill}
                stroke={btn.pressed ? '#ffffff' : selectedButton === btn.name ? '#38bdf8' : 'rgba(255,255,255,0.18)'}
                strokeWidth={btn.pressed || selectedButton === btn.name ? 2 : 1.3}
                filter={btn.pressed ? 'url(#softGlow)' : undefined}
              />
              <text
                x={btn.x}
                y={btn.y + 4.5}
                textAnchor="middle"
                fill={btn.pressed ? '#07090e' : btn.accent}
                fontSize="13"
                fontWeight="700"
                fontFamily="Space Grotesk"
                pointerEvents="none"
              >
                {btn.name}
              </text>
            </g>
          );
        })}

        {/* Rear Paddles Callout Pills: L4 & R4 */}
        <g
          onClick={() => pick('L4')}
          className={interactive ? 'cursor-pointer' : ''}
          opacity={backButtonsSupported ? 1 : 0.4}
        >
          <title>
            {backButtonsSupported
              ? 'L4 Back Paddle'
              : 'L4 is not present in standard DS4 / generic HID input reports (live press telemetry requires XInput or Bluetooth HID)'}
          </title>
          <line x1="210" y1="316" x2="250" y2="348" stroke="rgba(255,255,255,0.14)" strokeDasharray="3 3" />
          <rect
            x="218"
            y="344"
            width="66"
            height="28"
            rx="9"
            {...btnStyle('L4', b.l4)}
            strokeDasharray={backButtonsSupported ? undefined : '3 3'}
          />
          <text
            x="251"
            y="362"
            textAnchor="middle"
            fill={b.l4 ? '#041214' : '#cbd5e1'}
            fontSize="11"
            fontWeight="700"
            fontFamily="JetBrains Mono"
            pointerEvents="none"
          >
            L4 BACK
          </text>
        </g>

        <g
          onClick={() => pick('R4')}
          className={interactive ? 'cursor-pointer' : ''}
          opacity={backButtonsSupported ? 1 : 0.4}
        >
          <title>
            {backButtonsSupported
              ? 'R4 Back Paddle'
              : 'R4 is not present in standard DS4 / generic HID input reports (live press telemetry requires XInput or Bluetooth HID)'}
          </title>
          <line x1="430" y1="316" x2="390" y2="348" stroke="rgba(255,255,255,0.14)" strokeDasharray="3 3" />
          <rect
            x="356"
            y="344"
            width="66"
            height="28"
            rx="9"
            {...btnStyle('R4', b.r4)}
            strokeDasharray={backButtonsSupported ? undefined : '3 3'}
          />
          <text
            x="389"
            y="362"
            textAnchor="middle"
            fill={b.r4 ? '#041214' : '#cbd5e1'}
            fontSize="11"
            fontWeight="700"
            fontFamily="JetBrains Mono"
            pointerEvents="none"
          >
            R4 BACK
          </text>
        </g>
      </svg>
    </div>
  );
}

/// Cloudflare Worker entry point for ucon (Universal Controller).
/// - Serves static SPA assets via the `ASSETS` binding
/// - Proxies GameSir's official CDN `latest.yml` at `/api/firmware/latest` (CORS-free)
/// - Exposes hardware revision compatibility info at `/api/firmware/catalog`

export interface Env {
  ASSETS: {
    fetch(request: Request): Promise<Response>;
  };
}

const GAMESIR_CDN_BASE = 'https://pc-connect-update.gamesir-cdn.com';
const GAMESIR_LATEST_YML = `${GAMESIR_CDN_BASE}/latest.yml`;

const CORS_HEADERS: Record<string, string> = {
  'Access-Control-Allow-Origin': '*',
  'Access-Control-Allow-Methods': 'GET, OPTIONS',
  'Access-Control-Allow-Headers': 'Content-Type',
};

function jsonResponse(data: unknown, status = 200, maxAge = 0): Response {
  const headers: Record<string, string> = {
    'Content-Type': 'application/json; charset=utf-8',
    ...CORS_HEADERS,
  };
  if (maxAge > 0) {
    headers['Cache-Control'] = `public, max-age=${maxAge}`;
  }
  return new Response(JSON.stringify(data), { status, headers });
}

function parseLatestYml(body: string) {
  let version = '';
  let path = '';
  let size = 0;
  let release_date = '';

  for (const raw of body.split('\n')) {
    const t = raw.trim();
    if (t.startsWith('version:')) {
      version = t.slice('version:'.length).trim().replace(/^['"]|['"]$/g, '');
    } else if (t.startsWith('path:')) {
      path = t.slice('path:'.length).trim().replace(/^['"]|['"]$/g, '');
    } else if (t.startsWith('size:')) {
      size = Number.parseInt(t.slice('size:'.length).trim(), 10) || 0;
    } else if (t.startsWith('releaseDate:')) {
      release_date = t.slice('releaseDate:'.length).trim().replace(/^['"]|['"]$/g, '');
    }
  }

  if (!version || !path) {
    return null;
  }

  return {
    version,
    path,
    download_url: `${GAMESIR_CDN_BASE}/${path.replace(/ /g, '%20')}`,
    size,
    release_date,
  };
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const url = new URL(request.url);

    if (request.method === 'OPTIONS' && url.pathname.startsWith('/api/')) {
      return new Response(null, { status: 204, headers: CORS_HEADERS });
    }

    if (url.pathname === '/api/firmware/latest') {
      try {
        const res = await fetch(GAMESIR_LATEST_YML, {
          headers: { 'User-Agent': 'ucon-worker/0.4' },
        });
        if (!res.ok) {
          return jsonResponse({ error: `GameSir CDN returned HTTP ${res.status}` }, 502);
        }
        const text = await res.text();
        const parsed = parseLatestYml(text);
        if (!parsed) {
          return jsonResponse({ error: 'Could not parse latest.yml from GameSir CDN' }, 502);
        }
        return jsonResponse(parsed, 200, 300);
      } catch (err) {
        return jsonResponse(
          { error: err instanceof Error ? err.message : 'Failed to reach GameSir CDN' },
          502,
        );
      }
    }

    if (url.pathname === '/api/firmware/catalog') {
      return jsonResponse(
        {
          connect_version: '1.17.7',
          revisions: [
            {
              name: 'Cyclone 2 (v3.x / ADC Hardware)',
              vid: 0x3537,
              wired_pid: 0x1053,
              wireless_pid: 0x100b,
              udisk_product_name: 'GS_C2_ADC_DEVICE',
              latest_version: '3.5.6',
              package_key: 'GS_C2_ADC_DEVICE_V356_Key.ufw',
              package_no_key: 'GS_C2_ADC_DEVICE_V356_No_Key.ufw',
              md5_key: '72b3a594d579d6234f554d2dc666688b',
            },
            {
              name: 'Cyclone 2 (v1.x Early Hardware)',
              vid: 0x3537,
              wired_pid: 0x101d,
              wireless_pid: 0x102a,
              udisk_product_name: 'GS_C2_DEVICE',
              latest_version: '1.2.3',
              package_key: 'GS_C2_DEVICE_V123_Key.ufw',
              package_no_key: 'GS_C2_DEVICE_V123_No_Key.ufw',
              md5_key: 'b15aca70bae932b36a7982ce90a367a0',
            },
            {
              name: 'Cyclone 2 2.4 GHz Dongle',
              vid: 0x3537,
              wired_pid: 0x100b,
              wireless_pid: 0x100b,
              udisk_product_name: 'GS_C2_Dongle',
              latest_version: '1.2.1',
              package_key: 'GS_C2_Dongle_V121_Key.ufw',
              package_no_key: 'GS_C2_Dongle_V121_No_Key.ufw',
              md5_key: 'f9b9746e3d1ba02125b1fe1ead97833e',
            },
          ],
        },
        200,
        600,
      );
    }

    return env.ASSETS.fetch(request);
  },
};

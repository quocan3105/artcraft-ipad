#!/usr/bin/env node
'use strict';

/*
 * artcraft-cloud MCP HTTP / SSE Gateway + Control Dashboard (Node.js built-ins only)
 * Usage:
 *   node gateway.js [--host 127.0.0.1] [--lan] [--port 4789] [--token <secret>] [--open]
 *
 * Endpoints:
 *   GET  /            -> Web Control Dashboard (Local/LAN addresses, AI Agent Prompt Box, JSON configs, Live Status)
 *   POST /mcp         -> MCP Streamable HTTP (JSON-RPC 2.0)
 *   GET  /sse         -> MCP Legacy SSE stream
 *   POST /messages    -> MCP Legacy SSE message receiver (?sessionId=...)
 *   GET  /health      -> Health check JSON
 *   GET  /api/info    -> Local & LAN MCP endpoint addresses, tool list, auth state
 *   GET  /api/status  -> Live Hub + GitHub Actions status (calls artcraft_status)
 */

const fs = require('fs');
const path = require('path');
const http = require('http');
const os = require('os');
const crypto = require('crypto');
const { spawn } = require('child_process');

const {
  SERVER_NAME,
  SERVER_VERSION,
  HUB_URL,
  TOOLS,
  callTool,
  handleJsonRpc,
} = require('./server.js');

const DASHBOARD_PATH = path.join(__dirname, 'dashboard.html');
const MAX_BODY_BYTES = 2 * 1024 * 1024;

function parseArgs(argv) {
  let host = process.env.MCP_HOST || '127.0.0.1';
  let port = Number(process.env.MCP_PORT || 4789);
  let token = String(process.env.MCP_TOKEN || '').trim();
  let openBrowser = false;

  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--lan') {
      host = '0.0.0.0';
    } else if (arg === '--open') {
      openBrowser = true;
    } else if (arg === '--no-open') {
      openBrowser = false;
    } else if (arg === '--host' && argv[i + 1]) {
      host = argv[++i];
    } else if (arg.startsWith('--host=')) {
      host = arg.slice(7);
    } else if (arg === '--port' && argv[i + 1]) {
      port = Number(argv[++i]);
    } else if (arg.startsWith('--port=')) {
      port = Number(arg.slice(7));
    } else if (arg === '--token' && argv[i + 1]) {
      token = String(argv[++i]).trim();
    } else if (arg.startsWith('--token=')) {
      token = arg.slice(8).trim();
    } else if (arg === '--help' || arg === '-h') {
      console.log(
        'Usage: node gateway.js [--host 127.0.0.1] [--lan] [--port 4789] [--token <secret>] [--open | --no-open]'
      );
      process.exit(0);
    }
  }

  if (!Number.isInteger(port) || port < 1 || port > 65535) port = 4789;
  return { host, port, token, openBrowser };
}

function getLanIps() {
  const ifaces = os.networkInterfaces();
  const ips = [];
  for (const [name, list] of Object.entries(ifaces)) {
    for (const info of list || []) {
      if (info.family === 'IPv4' && !info.internal && !info.address.startsWith('169.254.')) {
        ips.push({ name, address: info.address });
      }
    }
  }
  ips.sort((a, b) => {
    const score = (ip) => (ip.startsWith('192.168.') ? 0 : ip.startsWith('10.') ? 1 : 2);
    return score(a.address) - score(b.address);
  });
  return ips;
}

function setCors(res) {
  res.setHeader('Access-Control-Allow-Origin', '*');
  res.setHeader('Access-Control-Allow-Methods', 'GET, POST, OPTIONS');
  res.setHeader('Access-Control-Allow-Headers', 'Content-Type, Authorization, Accept, Mcp-Session-Id');
  res.setHeader('Access-Control-Expose-Headers', 'Mcp-Session-Id');
}

function sendJson(res, status, data) {
  const body = JSON.stringify(data);
  setCors(res);
  res.writeHead(status, {
    'Content-Type': 'application/json; charset=utf-8',
    'Content-Length': Buffer.byteLength(body),
    'Cache-Control': 'no-store',
  });
  res.end(body);
}

function readBody(req) {
  return new Promise((resolve, reject) => {
    const chunks = [];
    let total = 0;
    req.on('data', (chunk) => {
      total += chunk.length;
      if (total > MAX_BODY_BYTES) {
        reject(new Error('Request body too large'));
        req.destroy();
        return;
      }
      chunks.push(chunk);
    });
    req.on('end', () => resolve(Buffer.concat(chunks).toString('utf8')));
    req.on('error', reject);
  });
}

function safeEqual(a, b) {
  const ba = Buffer.from(String(a || ''));
  const bb = Buffer.from(String(b || ''));
  return ba.length === bb.length && crypto.timingSafeEqual(ba, bb);
}

function isAuthorized(req, urlObj, token) {
  if (!token) return true;
  const auth = String(req.headers.authorization || '').trim();
  const match = /^Bearer\s+(.+)$/i.exec(auth);
  if (match && safeEqual(match[1].trim(), token)) return true;
  const qToken = urlObj.searchParams.get('token');
  if (qToken && safeEqual(qToken.trim(), token)) return true;
  return false;
}

function createGateway(options) {
  const { host, port, token } = options;
  const lanEnabled = host === '0.0.0.0' || host === '::';
  const sseSessions = new Map();

  function getCodespaceTarget() {
    const name = String(process.env.CODESPACE_NAME || '').trim();
    const domain = String(process.env.GITHUB_CODESPACES_PORT_FORWARDING_DOMAIN || 'app.github.dev').trim();
    if (!name) return null;
    const baseUrl = `https://${name}-${port}.${domain}`;
    return {
      iface: 'GitHub Codespaces HTTPS',
      ip: `${name}-${port}.${domain}`,
      baseUrl,
      mcpUrl: `${baseUrl}/mcp`,
      sseUrl: `${baseUrl}/sse`,
    };
  }

  function buildInfo() {
    const lanIps = getLanIps();
    const localBase = `http://127.0.0.1:${port}`;
    const lanTargets = lanIps.map((item) => ({
      iface: item.name,
      ip: item.address,
      baseUrl: `http://${item.address}:${port}`,
      mcpUrl: `http://${item.address}:${port}/mcp`,
      sseUrl: `http://${item.address}:${port}/sse`,
    }));
    const csTarget = getCodespaceTarget();
    if (csTarget) lanTargets.unshift(csTarget);
    return {
      ok: true,
      server: SERVER_NAME,
      version: SERVER_VERSION,
      host,
      port,
      lanEnabled: lanEnabled || Boolean(csTarget),
      codespace: Boolean(csTarget),
      authEnabled: token.length > 0,
      hubUrl: HUB_URL,
      local: {
        baseUrl: localBase,
        mcpUrl: `${localBase}/mcp`,
        sseUrl: `${localBase}/sse`,
      },
      lan: lanTargets,
      endpoints: {
        dashboard: '/',
        mcp: 'POST /mcp',
        sse: 'GET /sse',
        messages: 'POST /messages?sessionId=<id>',
        health: 'GET /health',
        info: 'GET /api/info',
        status: 'GET /api/status',
      },
      apps: ['photocraft', 'vectorcraft', 'lightcraft', 'cadcraft', 'hub'],
      tools: TOOLS.map((t) => ({ name: t.name, description: t.description })),
      tokenHint: token.length
        ? 'Server đang bật token: gửi Authorization: Bearer <token> hoặc ?token=<token> (giá trị token không được hiển thị ở bất kỳ endpoint nào).'
        : 'Server đang mở (không token) — chỉ chia sẻ địa chỉ trong mạng bạn tin tưởng.',
    };
  }

  async function processRpcPayload(payload) {
    if (Array.isArray(payload)) {
      const results = await Promise.all(payload.map((msg) => handleJsonRpc(msg)));
      const nonNull = results.filter((r) => r !== null);
      return nonNull.length > 0 ? nonNull : null;
    }
    return handleJsonRpc(payload);
  }

  function handleSse(req, res) {
    const sessionId = crypto.randomUUID();
    setCors(res);
    res.writeHead(200, {
      'Content-Type': 'text/event-stream; charset=utf-8',
      'Cache-Control': 'no-cache, no-transform',
      Connection: 'keep-alive',
      'X-Accel-Buffering': 'no',
    });
    const endpoint = token ? `/messages?sessionId=${sessionId}&token=${encodeURIComponent(token)}` : `/messages?sessionId=${sessionId}`;
    res.write(`event: endpoint\ndata: ${endpoint}\n\n`);
    const timer = setInterval(() => {
      if (!res.destroyed) res.write(': keepalive\n\n');
    }, 25000);
    if (timer.unref) timer.unref();
    sseSessions.set(sessionId, { res, timer });
    req.on('close', () => {
      clearInterval(timer);
      sseSessions.delete(sessionId);
    });
  }

  async function handleSseMessage(req, res, urlObj) {
    const sessionId = urlObj.searchParams.get('sessionId') || '';
    const session = sseSessions.get(sessionId);
    if (!session || session.res.destroyed) {
      return sendJson(res, 404, { error: 'Unknown or closed SSE session' });
    }
    let payload;
    try {
      const raw = await readBody(req);
      payload = JSON.parse(raw);
    } catch (err) {
      return sendJson(res, 400, { jsonrpc: '2.0', id: null, error: { code: -32700, message: err.message } });
    }
    try {
      const result = await processRpcPayload(payload);
      if (result !== null) {
        const list = Array.isArray(result) ? result : [result];
        for (const item of list) {
          session.res.write(`event: message\ndata: ${JSON.stringify(item)}\n\n`);
        }
      }
      setCors(res);
      res.writeHead(202, { 'Content-Type': 'application/json; charset=utf-8' });
      res.end(JSON.stringify({ accepted: true, sessionId }));
    } catch (err) {
      sendJson(res, 500, { jsonrpc: '2.0', id: null, error: { code: -32603, message: String(err.message || err) } });
    }
  }

  async function handleMcpPost(req, res) {
    let payload;
    try {
      const raw = await readBody(req);
      if (!raw.trim()) {
        return sendJson(res, 400, { jsonrpc: '2.0', id: null, error: { code: -32700, message: 'Empty JSON-RPC body' } });
      }
      payload = JSON.parse(raw);
    } catch (err) {
      return sendJson(res, 400, { jsonrpc: '2.0', id: null, error: { code: -32700, message: `Parse error: ${err.message}` } });
    }
    if (Array.isArray(payload) && payload.length === 0) {
      return sendJson(res, 400, { jsonrpc: '2.0', id: null, error: { code: -32600, message: 'Empty batch' } });
    }
    try {
      const result = await processRpcPayload(payload);
      if (result === null) {
        setCors(res);
        res.writeHead(202, { 'Content-Length': 0 });
        res.end();
        return;
      }
      sendJson(res, 200, result);
    } catch (err) {
      sendJson(res, 500, { jsonrpc: '2.0', id: null, error: { code: -32603, message: String(err.message || err) } });
    }
  }

  const server = http.createServer(async (req, res) => {
    const method = (req.method || 'GET').toUpperCase();
    const urlObj = new URL(req.url || '/', `http://127.0.0.1:${port}`);
    const pathname = urlObj.pathname;

    // CORS đầy đủ cho MỌI endpoint (kể cả /, /health)
    setCors(res);

    if (method === 'OPTIONS') {
      setCors(res);
      res.writeHead(204);
      res.end();
      return;
    }

    if ((pathname === '/' || pathname === '/index.html') && method === 'GET') {
      try {
        const html = fs.readFileSync(DASHBOARD_PATH, 'utf8');
        res.writeHead(200, {
          'Content-Type': 'text/html; charset=utf-8',
          'Content-Length': Buffer.byteLength(html),
          'Cache-Control': 'no-cache',
        });
        res.end(html);
      } catch (err) {
        sendJson(res, 500, { error: `Cannot read dashboard.html: ${err.message}` });
      }
      return;
    }

    if (pathname === '/health' && method === 'GET') {
      return sendJson(res, 200, {
        ok: true,
        server: SERVER_NAME,
        version: SERVER_VERSION,
        host,
        port,
        lanEnabled,
        authEnabled: token.length > 0,
        endpoints: {
          dashboard: '/',
          mcp: 'POST /mcp',
          sse: 'GET /sse',
          messages: 'POST /messages?sessionId=<id>',
          info: 'GET /api/info',
          status: 'GET /api/status',
        },
      });
    }

    if (pathname === '/api/info' && method === 'GET') {
      return sendJson(res, 200, buildInfo());
    }

    if (!isAuthorized(req, urlObj, token)) {
      setCors(res);
      res.writeHead(401, {
        'Content-Type': 'application/json; charset=utf-8',
        'WWW-Authenticate': 'Bearer realm="artcraft-mcp"',
      });
      res.end(JSON.stringify({ error: 'Unauthorized: missing or invalid Bearer token' }));
      return;
    }

    if (pathname === '/api/status' && method === 'GET') {
      try {
        const out = await callTool('artcraft_status', { include_http: true });
        const text = out && out.content && out.content[0] ? out.content[0].text : '{}';
        const data = JSON.parse(text);
        return sendJson(res, 200, { ok: !(out && out.isError), data });
      } catch (err) {
        return sendJson(res, 500, { ok: false, error: String(err.message || err) });
      }
    }

    if (pathname === '/mcp' && method === 'GET') {
      return sendJson(res, 405, {
        error: 'Method Not Allowed',
        message: 'Streamable HTTP MCP dùng POST /mcp. Nếu client cần SSE, dùng GET /sse.',
        allow: 'POST',
      });
    }

    if (pathname === '/mcp' && method === 'POST') {
      return handleMcpPost(req, res);
    }

    if (pathname === '/sse' && method === 'GET') {
      return handleSse(req, res);
    }

    if (pathname === '/messages' && method === 'POST') {
      return handleSseMessage(req, res, urlObj);
    }

    sendJson(res, 404, { error: 'Not found', path: pathname });
  });

  server.on('close', () => {
    for (const { res, timer } of sseSessions.values()) {
      clearInterval(timer);
      if (!res.destroyed) res.end();
    }
    sseSessions.clear();
  });

  return { server, buildInfo };
}

function openUrlInBrowser(targetUrl) {
  if (process.platform === 'win32') {
    const child = spawn('cmd', ['/c', 'start', '', targetUrl], { detached: true, stdio: 'ignore', windowsHide: true });
    child.unref();
  } else if (process.platform === 'darwin') {
    const child = spawn('open', [targetUrl], { detached: true, stdio: 'ignore' });
    child.unref();
  } else {
    const child = spawn('xdg-open', [targetUrl], { detached: true, stdio: 'ignore' });
    child.unref();
  }
}

if (require.main === module) {
  const opts = parseArgs(process.argv.slice(2));
  const { server, buildInfo } = createGateway(opts);
  server.listen(opts.port, opts.host, () => {
    const info = buildInfo();
    console.log('');
    console.log(`  ArtCraft MCP Gateway v${info.version} (${info.lanEnabled ? 'LOCAL + LAN' : 'LOCAL ONLY'})`);
    console.log(`  Dashboard : ${info.local.baseUrl}/`);
    console.log(`  MCP HTTP  : ${info.local.mcpUrl}`);
    console.log(`  MCP SSE   : ${info.local.sseUrl}`);
    if (info.lanEnabled && info.lan.length > 0) {
      for (const lan of info.lan) {
        console.log(`  LAN (${lan.iface}): ${lan.mcpUrl}  (Dashboard: ${lan.baseUrl}/)`);
      }
    } else if (!info.lanEnabled) {
      console.log('  Tip       : Chay start-gateway-lan.cmd de mo cong cho may khac trong cung Wi-Fi/LAN.');
    }
    if (info.authEnabled) {
      console.log('  Auth      : Bearer Token ENABLED (Authorization: Bearer <token> or ?token=...)');
    }
    console.log('');
    if (opts.openBrowser) {
      openUrlInBrowser(`${info.local.baseUrl}/`);
    }
  });
}

module.exports = { createGateway, getLanIps, parseArgs };

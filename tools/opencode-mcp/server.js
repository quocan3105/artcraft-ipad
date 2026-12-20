#!/usr/bin/env node
'use strict';

/*
 * Cross-platform OpenCode MCP Worker (Linux Cloud Shell / GitHub Codespaces / macOS / Windows)
 * Exposes `opencode_status` and `opencode_run` over stdio JSON-RPC 2.0 so Antigravity (`agy`)
 * or Claude Code can delegate tasks to OpenCode free models without any laptop!
 */

const fs = require('fs');
const os = require('os');
const path = require('path');
const readline = require('readline');
const { spawn, execFileSync } = require('child_process');

const SERVER_NAME = 'opencode-worker';
const SERVER_VERSION = '1.0.0';
const DEFAULT_WORKDIR = process.env.ARTCRAFT_ROOT || path.resolve(__dirname, '..', '..');
const DEFAULT_MODEL = process.env.OPENCODE_MODEL || 'opencode/deepseek-v4.1-flash-free';

const FREE_MODELS = [
  'opencode/deepseek-v4.1-flash-free',
  'opencode/mimo-v2.6-flash-free',
  'opencode/nemotron-3.5-lightning-free',
  'opencode/nemotron-3.5-super-vl-free',
  'opencode/big-pickle',
  'opencode/flint-v1.1-free',
  'opencode/hy4-flash-free',
  'opencode/iceman-free',
  'opencode/muse-ember-1.1-free',
  'opencode/subq-savant-1.4-free',
  'opencode/tidepool-alpha-free',
];

const TOOLS = [
  {
    name: 'opencode_status',
    description: 'Kiểm tra trạng thái OpenCode CLI trên máy hiện tại (đường dẫn, phiên bản, workdir mặc định, danh sách model free).',
    inputSchema: { type: 'object', properties: {}, additionalProperties: false },
  },
  {
    name: 'opencode_run',
    description: 'Giao việc cho OpenCode CLI chạy headless (model free) để tiết kiệm quota Antigravity/Claude.',
    inputSchema: {
      type: 'object',
      properties: {
        prompt: { type: 'string', description: 'Mô tả công việc cụ thể (mục tiêu, đường dẫn, ràng buộc).' },
        workdir: { type: 'string', description: 'Thư mục làm việc (mặc định là thư mục workspace dự án).' },
        session: { type: 'string', description: 'Session id (ses_...) từ lần trước để nói tiếp cùng ngữ cảnh.' },
        agent: { type: 'string', description: 'Tên agent OpenCode: "build" (mặc định) hoặc "plan" (chỉ đọc).' },
        model: { type: 'string', description: 'Model free dạng provider/model (mặc định opencode/deepseek-v4.1-flash-free).' },
        timeout_seconds: { type: 'integer', description: 'Timeout giây (mặc định 240, tối đa 1800).' },
        title: { type: 'string', description: 'Tên phiên ngắn gọn.' },
      },
      required: ['prompt'],
      additionalProperties: false,
    },
  },
];

function findOpencodeCli() {
  const candidates = [];
  if (process.env.OPENCODE_CLI) candidates.push(process.env.OPENCODE_CLI);
  const home = os.homedir();
  candidates.push(
    path.join(home, '.opencode', 'bin', 'opencode'),
    path.join(home, '.local', 'bin', 'opencode'),
    '/usr/local/bin/opencode'
  );
  const exes = process.platform === 'win32' ? ['opencode.exe', 'opencode-cli.exe', 'opencode.cmd'] : ['opencode'];
  for (const dir of (process.env.PATH || '').split(path.delimiter)) {
    if (!dir) continue;
    for (const exe of exes) candidates.push(path.join(dir, exe));
  }
  for (const c of candidates) {
    try {
      if (fs.statSync(c).isFile()) return c;
    } catch (_) {}
  }
  return null;
}

function getVersion(cli) {
  if (!cli) return null;
  try {
    return execFileSync(cli, ['--version'], { timeout: 5000, encoding: 'utf8', windowsHide: true }).trim();
  } catch (_) {
    return 'unknown';
  }
}

function parseJsonLines(stdout) {
  let sessionId = '';
  const textParts = [];
  for (const line of stdout.split(/\r?\n/)) {
    const t = line.trim();
    if (!t || !t.startsWith('{')) continue;
    try {
      const ev = JSON.parse(t);
      if (ev.sessionID && !sessionId) sessionId = String(ev.sessionID);
      if (ev.part && ev.part.type === 'text' && typeof ev.part.text === 'string') {
        textParts.push(ev.part.text);
      } else if (ev.type === 'text' && typeof ev.text === 'string') {
        textParts.push(ev.text);
      }
    } catch (_) {}
  }
  return { sessionId, text: textParts.join('\n').trim() };
}

function runOpencode(argsObj = {}) {
  return new Promise((resolve) => {
    const cli = findOpencodeCli();
    if (!cli) {
      return resolve({
        isError: true,
        content: [{ type: 'text', text: 'Không tìm thấy OpenCode CLI. Hãy cài bằng: curl -fsSL https://opencode.ai/install | bash' }],
      });
    }
    const prompt = String(argsObj.prompt || '').trim();
    if (!prompt) {
      return resolve({ isError: true, content: [{ type: 'text', text: 'Thiếu tham số prompt.' }] });
    }
    const workdir = argsObj.workdir ? path.resolve(String(argsObj.workdir)) : DEFAULT_WORKDIR;
    if (!fs.existsSync(workdir)) {
      return resolve({ isError: true, content: [{ type: 'text', text: `Thư mục workdir không tồn tại: ${workdir}` }] });
    }
    const agent = String(argsObj.agent || 'build');
    const model = String(argsObj.model || DEFAULT_MODEL);
    const session = argsObj.session ? String(argsObj.session).trim() : '';
    const title = argsObj.title ? String(argsObj.title).slice(0, 120) : '';
    let timeoutSec = Number(argsObj.timeout_seconds || 240);
    if (!Number.isFinite(timeoutSec) || timeoutSec <= 0) timeoutSec = 240;
    timeoutSec = Math.min(1800, timeoutSec);

    const cliArgs = ['run', '--format', 'json', '--agent', agent];
    if (model) cliArgs.push('--model', model);
    if (session) cliArgs.push('--session', session);
    if (title) cliArgs.push('--title', title);
    cliArgs.push('--', prompt);

    const child = spawn(cli, cliArgs, {
      cwd: workdir,
      env: process.env,
      windowsHide: true,
      stdio: ['ignore', 'pipe', 'pipe'],
    });

    let stdout = '';
    let stderr = '';
    let timedOut = false;

    child.stdout.on('data', (d) => {
      stdout += d.toString('utf8');
      if (stdout.length > 4_000_000) stdout = stdout.slice(-2_000_000);
    });
    child.stderr.on('data', (d) => {
      stderr += d.toString('utf8');
      if (stderr.length > 200_000) stderr = stderr.slice(-100_000);
    });

    const timer = setTimeout(() => {
      timedOut = true;
      try { child.kill(); } catch (_) {}
    }, timeoutSec * 1000);
    if (timer.unref) timer.unref();

    child.on('error', (err) => {
      clearTimeout(timer);
      resolve({ isError: true, content: [{ type: 'text', text: `Lỗi chạy OpenCode: ${err.message}` }] });
    });

    child.on('close', (code) => {
      clearTimeout(timer);
      const parsed = parseJsonLines(stdout);
      const status = timedOut ? `timeout (${timeoutSec}s)` : code === 0 ? 'ok' : `exit ${code}`;
      const body = parsed.text || stdout.trim().slice(-3000) || stderr.trim().slice(-2000) || '(no output)';
      const header = [
        `OpenCode session: ${parsed.sessionId || '(none)'}`,
        `Workdir: ${workdir}`,
        `Agent: ${agent} | Model: ${model} | Status: ${status}`,
        '',
        body,
      ].join('\n');
      resolve({
        isError: timedOut || code !== 0,
        content: [{ type: 'text', text: header }],
      });
    });
  });
}

async function handleJsonRpc(msg) {
  if (!msg || typeof msg !== 'object' || msg.id === undefined) return null;
  const method = msg.method;
  if (method === 'initialize') {
    const ver = (msg.params && msg.params.protocolVersion) || '2024-11-05';
    return {
      jsonrpc: '2.0',
      id: msg.id,
      result: { protocolVersion: ver, capabilities: { tools: {} }, serverInfo: { name: SERVER_NAME, version: SERVER_VERSION } },
    };
  }
  if (method === 'ping') return { jsonrpc: '2.0', id: msg.id, result: {} };
  if (method === 'tools/list') return { jsonrpc: '2.0', id: msg.id, result: { tools: TOOLS } };
  if (method === 'resources/list') return { jsonrpc: '2.0', id: msg.id, result: { resources: [] } };
  if (method === 'prompts/list') return { jsonrpc: '2.0', id: msg.id, result: { prompts: [] } };
  if (method === 'tools/call') {
    const p = msg.params || {};
    if (p.name === 'opencode_status') {
      const cli = findOpencodeCli();
      const payload = {
        ok: Boolean(cli),
        opencodeCli: cli,
        version: getVersion(cli),
        defaultWorkdir: DEFAULT_WORKDIR,
        defaultModel: DEFAULT_MODEL,
        freeModels: FREE_MODELS,
      };
      return { jsonrpc: '2.0', id: msg.id, result: { content: [{ type: 'text', text: JSON.stringify(payload, null, 2) }] } };
    }
    if (p.name === 'opencode_run') {
      const result = await runOpencode(p.arguments);
      return { jsonrpc: '2.0', id: msg.id, result };
    }
    return { jsonrpc: '2.0', id: msg.id, result: { isError: true, content: [{ type: 'text', text: `Unknown tool: ${p.name}` }] } };
  }
  return { jsonrpc: '2.0', id: msg.id, error: { code: -32601, message: `Method not found: ${method}` } };
}

const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
let pending = 0;
let closed = false;
function maybeExit() { if (closed && pending === 0) process.exit(0); }

rl.on('line', (line) => {
  const t = line.trim();
  if (!t) return;
  let msg;
  try { msg = JSON.parse(t); } catch (_) { return; }
  const items = Array.isArray(msg) ? msg : [msg];
  for (const item of items) {
    pending++;
    handleJsonRpc(item)
      .then((res) => { if (res) process.stdout.write(JSON.stringify(res) + '\n'); })
      .catch((err) => {
        if (item && item.id !== undefined) {
          process.stdout.write(JSON.stringify({ jsonrpc: '2.0', id: item.id, error: { code: -32603, message: String(err.message || err) } }) + '\n');
        }
      })
      .finally(() => { pending--; maybeExit(); });
  }
});
rl.on('close', () => { closed = true; maybeExit(); });

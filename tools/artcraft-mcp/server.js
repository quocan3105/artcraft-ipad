#!/usr/bin/env node
'use strict';

/*
 * artcraft-cloud MCP Server (stdio, newline-delimited JSON-RPC 2.0)
 * Quản lý quy trình cloud build & deploy cho dự án Craft Studio Tablet
 * (PhotoCraft + VectorCraft + LightCraft + CADCraft + Hub trên Galaxy Tab S8 & iPad Pro 2020).
 * stdout chỉ dùng cho JSON-RPC; log lỗi ghi ra stderr.
 *
 * Chạy trực tiếp:  node server.js            -> stdio MCP
 * Nhập từ nơi khác: require('./server.js')   -> { SERVER_NAME, SERVER_VERSION, HUB_URL, REPOS, TOOLS, callTool, handleJsonRpc }
 */

const fs = require('fs');
const path = require('path');
const https = require('https');
const readline = require('readline');
const { execFile } = require('child_process');

const SERVER_NAME = 'artcraft-cloud';
const SERVER_VERSION = '1.3.0';

const REPO_PARENT = path.resolve(__dirname, '..', '..');
const ROOT =
  process.env.ARTCRAFT_ROOT ||
  (fs.existsSync(path.join(REPO_PARENT, 'site')) ? REPO_PARENT : process.platform === 'win32' ? 'C:\\ARTCRAFT' : REPO_PARENT);
const HUB_DIR = fs.existsSync(path.join(ROOT, 'artcraft-ipad')) ? path.join(ROOT, 'artcraft-ipad') : ROOT;
const HUB_URL = 'https://quocan3105.github.io/artcraft-ipad/';
const REPOS = {
  photocraft: {
    gh: 'quocan3105/photocraft',
    workflow: 'ipad-web.yml',
    ref: 'ipad-2020',
    dir: path.join(ROOT, 'forks', 'photocraft'),
  },
  vectorcraft: {
    gh: 'quocan3105/vectorcraft',
    workflow: 'ipad-web.yml',
    ref: 'ipad-2020',
    dir: path.join(ROOT, 'forks', 'vectorcraft'),
  },
  lightcraft: {
    gh: 'quocan3105/lightcraft',
    workflow: 'ipad-web.yml',
    ref: 'ipad-2020',
    dir: path.join(ROOT, 'forks', 'lightcraft'),
  },
  cadcraft: {
    gh: 'quocan3105/cadcraft',
    workflow: 'ipad-web.yml',
    ref: 'ipad-2020',
    dir: path.join(ROOT, 'forks', 'cadcraft'),
  },
  hub: {
    gh: 'quocan3105/artcraft-ipad',
    workflow: 'deploy.yml',
    ref: 'main',
    dir: HUB_DIR,
  },
};

const TOOLS = [
  {
    name: 'artcraft_status',
    description:
      'Kiểm tra nhanh toàn bộ trạng thái dự án Craft Studio Tablet: lượt chạy GitHub Actions mới nhất của PhotoCraft/VectorCraft/LightCraft/CADCraft/Hub, phiên bản live trên GitHub Pages (versions.txt, HTTP 200), và git status sạch/bẩn của 5 repo local.',
    inputSchema: {
      type: 'object',
      properties: {
        include_http: {
          type: 'boolean',
          description:
            'Kiểm tra thêm HTTP status của /, /photo/, /vector/, /light/, /cad/, /sw.js, /manifest.webmanifest (mặc định true).',
        },
      },
      additionalProperties: false,
    },
  },
  {
    name: 'artcraft_build_logs',
    description:
      'Xem chi tiết các job/step và phần cuối log lỗi (nếu có) của một lượt build GitHub Actions cho photocraft, vectorcraft, lightcraft, cadcraft hoặc hub.',
    inputSchema: {
      type: 'object',
      properties: {
        app: {
          type: 'string',
          enum: ['photocraft', 'vectorcraft', 'lightcraft', 'cadcraft', 'hub'],
          description: 'Ứng dụng cần kiểm tra build.',
        },
        run_id: {
          type: 'string',
          description: 'ID lượt chạy GitHub Actions (bỏ trống = tự lấy lượt mới nhất).',
        },
        failed_only: {
          type: 'boolean',
          description: 'Chỉ lấy log bước thất bại (mặc định true).',
        },
        tail_lines: {
          type: 'integer',
          description: 'Số dòng cuối cần trả về (mặc định 60, tối đa 200).',
        },
      },
      required: ['app'],
      additionalProperties: false,
    },
  },
  {
    name: 'artcraft_trigger',
    description:
      'Kích hoạt workflow trên GitHub Actions cloud (deploy Hub GitHub Pages, hoặc build lại PhotoCraft/VectorCraft/LightCraft/CADCraft nhánh ipad-2020). Không tốn tài nguyên máy local.',
    inputSchema: {
      type: 'object',
      properties: {
        target: {
          type: 'string',
          enum: ['hub_deploy', 'photocraft_build', 'vectorcraft_build', 'lightcraft_build', 'cadcraft_build'],
          description: 'Workflow cần chạy trên cloud.',
        },
        use_upstream_only: {
          type: 'boolean',
          description: 'Chỉ áp dụng cho hub_deploy: ép dùng bản chính thức storytold/* thay vì ipad-latest.',
        },
      },
      required: ['target'],
      additionalProperties: false,
    },
  },
  {
    name: 'artcraft_handoff',
    description: 'Đọc hoặc ghi bổ sung ghi chú có dấu thời gian vào C:\\ARTCRAFT\\HANDOFF_NEXT_SESSION.md.',
    inputSchema: {
      type: 'object',
      properties: {
        action: {
          type: 'string',
          enum: ['read', 'append'],
          description: 'read để đọc file bàn giao; append để thêm mục ghi chú mới cuối file.',
        },
        note: {
          type: 'string',
          description: 'Nội dung markdown cần thêm (bắt buộc khi action = append).',
        },
      },
      required: ['action'],
      additionalProperties: false,
    },
  },
  {
    name: 'artcraft_tablet_usb',
    description:
      'Kiểm tra thiết bị Android (Galaxy Tab S8) cắm USB qua adb (nếu có) và trả về hướng dẫn debug nhanh qua chrome://inspect/#devices và ô S Pen Probe trên Hub.',
    inputSchema: {
      type: 'object',
      properties: {},
      additionalProperties: false,
    },
  },
];

function runCmd(file, args, opts = {}) {
  return new Promise((resolve) => {
    execFile(
      file,
      args,
      {
        cwd: opts.cwd || ROOT,
        timeout: opts.timeout || 25000,
        maxBuffer: 4 * 1024 * 1024,
        windowsHide: true,
      },
      (err, stdout, stderr) => {
        resolve({
          ok: !err,
          code: err && typeof err.code === 'number' ? err.code : err ? 1 : 0,
          stdout: String(stdout || '').trim(),
          stderr: String(stderr || '').trim(),
          error: err ? String(err.message || err) : null,
        });
      }
    );
  });
}

function httpGet(url, timeoutMs = 15000) {
  return new Promise((resolve) => {
    const req = https.get(url, { timeout: timeoutMs, headers: { 'Cache-Control': 'no-cache' } }, (res) => {
      let body = '';
      res.on('data', (chunk) => {
        if (body.length < 32768) body += chunk.toString('utf8');
      });
      res.on('end', () => {
        resolve({ ok: res.statusCode >= 200 && res.statusCode < 400, status: res.statusCode, body: body.trim() });
      });
    });
    req.on('timeout', () => {
      req.destroy();
      resolve({ ok: false, status: 0, error: 'timeout' });
    });
    req.on('error', (e) => resolve({ ok: false, status: 0, error: String(e.message || e) }));
  });
}

async function handleStatus(args = {}) {
  const includeHttp = args.include_http !== false;
  const result = {
    hubUrl: HUB_URL,
    checkedAt: new Date().toISOString(),
    cloudRuns: {},
    localGit: {},
    livePages: {},
  };

  await Promise.all(
    Object.entries(REPOS).map(async ([key, cfg]) => {
      const gh = await runCmd('gh', [
        'run',
        'list',
        '-R',
        cfg.gh,
        '-L',
        '2',
        '--json',
        'databaseId,status,conclusion,headBranch,displayTitle,createdAt,updatedAt,url',
      ]);
      if (gh.ok && gh.stdout) {
        try {
          result.cloudRuns[key] = JSON.parse(gh.stdout);
        } catch (_) {
          result.cloudRuns[key] = { raw: gh.stdout };
        }
      } else {
        result.cloudRuns[key] = { error: gh.stderr || gh.error || 'gh failed' };
      }

      if (fs.existsSync(cfg.dir)) {
        const [br, st] = await Promise.all([
          runCmd('git', ['-C', cfg.dir, 'rev-parse', '--abbrev-ref', 'HEAD']),
          runCmd('git', ['-C', cfg.dir, 'status', '--short']),
        ]);
        result.localGit[key] = {
          dir: cfg.dir,
          branch: br.stdout || 'unknown',
          clean: st.stdout === '',
          changes: st.stdout ? st.stdout.split(/\r?\n/) : [],
        };
      } else {
        result.localGit[key] = { dir: cfg.dir, missing: true };
      }
    })
  );

  const ver = await httpGet(HUB_URL + 'versions.txt');
  result.livePages.versions = ver.ok ? ver.body : { error: ver.error || `HTTP ${ver.status}` };

  if (includeHttp) {
    const endpoints = ['', 'photo/', 'vector/', 'light/', 'cad/', 'sw.js', 'manifest.webmanifest'];
    const checks = await Promise.all(
      endpoints.map(async (ep) => {
        const r = await httpGet(HUB_URL + ep);
        return [ep || '/', r.ok ? `HTTP ${r.status}` : `ERR ${r.status || r.error}`];
      })
    );
    result.livePages.endpoints = Object.fromEntries(checks);
  }

  return { content: [{ type: 'text', text: JSON.stringify(result, null, 2) }] };
}

async function handleBuildLogs(args = {}) {
  const cfg = REPOS[args.app];
  if (!cfg) {
    return { isError: true, content: [{ type: 'text', text: `Unknown app: ${args.app}` }] };
  }
  let runId = args.run_id ? String(args.run_id).trim() : '';
  if (!runId) {
    const latest = await runCmd('gh', ['run', 'list', '-R', cfg.gh, '-L', '1', '--json', 'databaseId', '--jq', '.[0].databaseId']);
    if (!latest.ok || !latest.stdout) {
      return { isError: true, content: [{ type: 'text', text: `Cannot find latest run for ${cfg.gh}: ${latest.stderr || latest.error}` }] };
    }
    runId = latest.stdout.trim();
  }

  const jobsRes = await runCmd('gh', ['api', `repos/${cfg.gh}/actions/runs/${runId}/jobs`]);
  let jobsSummary = [];
  if (jobsRes.ok && jobsRes.stdout) {
    try {
      const parsed = JSON.parse(jobsRes.stdout);
      jobsSummary = (parsed.jobs || []).map((j) => ({
        name: j.name,
        status: j.status,
        conclusion: j.conclusion,
        startedAt: j.started_at,
        completedAt: j.completed_at,
        steps: (j.steps || [])
          .filter((s) => s.status !== 'pending')
          .map((s) => `${s.number}. [${s.status}/${s.conclusion || '-'}] ${s.name}`),
      }));
    } catch (_) {}
  }

  const tailLines = Math.min(200, Math.max(10, Number(args.tail_lines) || 60));
  const failedOnly = args.failed_only !== false;
  let logTail = '';
  if (failedOnly) {
    const logRes = await runCmd('gh', ['run', 'view', runId, '-R', cfg.gh, '--log-failed'], { timeout: 30000 });
    const raw = logRes.ok ? logRes.stdout : logRes.stderr || logRes.error || '';
    const lines = raw.split(/\r?\n/);
    logTail = lines.slice(-tailLines).join('\n');
  }

  return {
    content: [
      {
        type: 'text',
        text: JSON.stringify(
          {
            repo: cfg.gh,
            runId,
            url: `https://github.com/${cfg.gh}/actions/runs/${runId}`,
            jobs: jobsSummary,
            failedLogTail: logTail || '(no failed logs or run still in progress)',
          },
          null,
          2
        ),
      },
    ],
  };
}

async function handleTrigger(args = {}) {
  const map = {
    hub_deploy: { cfg: REPOS.hub, extra: args.use_upstream_only ? ['-f', 'use_upstream_only=true'] : [] },
    photocraft_build: { cfg: REPOS.photocraft, extra: ['--ref', REPOS.photocraft.ref] },
    vectorcraft_build: { cfg: REPOS.vectorcraft, extra: ['--ref', REPOS.vectorcraft.ref] },
    lightcraft_build: { cfg: REPOS.lightcraft, extra: ['--ref', REPOS.lightcraft.ref] },
    cadcraft_build: { cfg: REPOS.cadcraft, extra: ['--ref', REPOS.cadcraft.ref] },
  };
  const entry = map[args.target];
  if (!entry) {
    return { isError: true, content: [{ type: 'text', text: `Unknown target: ${args.target}` }] };
  }
  const cmdArgs = ['workflow', 'run', entry.cfg.workflow, '-R', entry.cfg.gh, ...entry.extra];
  const res = await runCmd('gh', cmdArgs);
  if (!res.ok) {
    return { isError: true, content: [{ type: 'text', text: `Trigger failed: ${res.stderr || res.error}` }] };
  }
  return {
    content: [
      {
        type: 'text',
        text: `Triggered ${entry.cfg.workflow} on ${entry.cfg.gh}.\n${res.stdout || `https://github.com/${entry.cfg.gh}/actions`}`,
      },
    ],
  };
}

async function handleHandoff(args = {}) {
  const localHandoff = path.join(ROOT, 'HANDOFF_NEXT_SESSION.md');
  const docsHandoff = path.join(HUB_DIR, 'docs', 'HANDOFF.md');
  const handoffPath = fs.existsSync(localHandoff) ? localHandoff : docsHandoff;
  if (args.action === 'read') {
    if (!fs.existsSync(handoffPath)) {
      return { isError: true, content: [{ type: 'text', text: `File not found: ${handoffPath}` }] };
    }
    const text = fs.readFileSync(handoffPath, 'utf8');
    return { content: [{ type: 'text', text }] };
  }
  if (args.action === 'append') {
    const note = String(args.note || '').trim();
    if (!note) {
      return { isError: true, content: [{ type: 'text', text: 'note is required for append' }] };
    }
    const stamp = new Date().toISOString();
    const block = `\n\n---\n\n### Ghi chú bổ sung (${stamp})\n${note}\n`;
    fs.appendFileSync(handoffPath, block, 'utf8');
    return { content: [{ type: 'text', text: `Appended note to ${handoffPath} at ${stamp}.` }] };
  }
  return { isError: true, content: [{ type: 'text', text: `Unsupported action: ${args.action}` }] };
}

async function handleTabletUsb() {
  const adb = await runCmd('adb', ['devices', '-l']);
  const payload = {
    adbAvailable: adb.ok,
    adbOutput: adb.ok ? adb.stdout : adb.stderr || adb.error,
    chromeInspectUrl: 'chrome://inspect/#devices',
    hubProbeUrl: HUB_URL,
    tips: [
      'Trên Galaxy Tab S8: bật Tùy chọn nhà phát triển -> Gỡ lỗi USB -> cắm cáp vào PC -> mở chrome://inspect/#devices trên Chrome Windows.',
      'Hoặc mở trực tiếp ' + HUB_URL + ' trên Tab S8 và chạm/hover S Pen vào ô Kiểm tra S Pen.',
    ],
  };
  return { content: [{ type: 'text', text: JSON.stringify(payload, null, 2) }] };
}

async function callTool(name, args) {
  switch (name) {
    case 'artcraft_status':
      return handleStatus(args);
    case 'artcraft_build_logs':
      return handleBuildLogs(args);
    case 'artcraft_trigger':
      return handleTrigger(args);
    case 'artcraft_handoff':
      return handleHandoff(args);
    case 'artcraft_tablet_usb':
      return handleTabletUsb();
    default:
      return { isError: true, content: [{ type: 'text', text: `Unknown tool: ${name}` }] };
  }
}

/**
 * Xử lý một message JSON-RPC 2.0.
 * Trả về Promise<object | null>: object = phản hồi cần gửi,
 * null = notification (không có id) => không gửi gì.
 */
async function handleJsonRpc(msg) {
  if (!msg || typeof msg !== 'object') return null;
  const method = msg.method;
  if (msg.id === undefined) return null; // notification (e.g. notifications/initialized)

  if (method === 'initialize') {
    const clientVer = msg.params && msg.params.protocolVersion ? msg.params.protocolVersion : '2024-11-05';
    return {
      jsonrpc: '2.0',
      id: msg.id,
      result: {
        protocolVersion: clientVer,
        capabilities: { tools: {} },
        serverInfo: { name: SERVER_NAME, version: SERVER_VERSION },
      },
    };
  }

  if (method === 'ping') {
    return { jsonrpc: '2.0', id: msg.id, result: {} };
  }

  if (method === 'tools/list') {
    return { jsonrpc: '2.0', id: msg.id, result: { tools: TOOLS } };
  }

  if (method === 'tools/call') {
    const params = msg.params || {};
    try {
      const result = await callTool(params.name, params.arguments);
      return { jsonrpc: '2.0', id: msg.id, result };
    } catch (err) {
      return {
        jsonrpc: '2.0',
        id: msg.id,
        error: { code: -32603, message: String((err && err.message) || err) },
      };
    }
  }

  if (method === 'resources/list') {
    return { jsonrpc: '2.0', id: msg.id, result: { resources: [] } };
  }

  if (method === 'prompts/list') {
    return { jsonrpc: '2.0', id: msg.id, result: { prompts: [] } };
  }

  return {
    jsonrpc: '2.0',
    id: msg.id,
    error: { code: -32601, message: 'Method not found: ' + String(method) },
  };
}

/** Chế độ stdio MCP: newline-delimited JSON-RPC trên stdin/stdout. */
function startStdio() {
  process.on('uncaughtException', (err) => {
    process.stderr.write(`[${SERVER_NAME}] uncaught: ${err && err.stack ? err.stack : err}\n`);
  });
  process.on('unhandledRejection', (err) => {
    process.stderr.write(`[${SERVER_NAME}] rejection: ${err && err.stack ? err.stack : err}\n`);
  });

  const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity });
  let pending = 0;
  let inputClosed = false;

  function maybeExit() {
    if (inputClosed && pending === 0) process.exit(0);
  }

  function track(msg) {
    pending++;
    handleJsonRpc(msg)
      .then((res) => {
        if (res) process.stdout.write(JSON.stringify(res) + '\n');
      })
      .catch((err) => {
        if (msg && msg.id !== undefined) {
          process.stdout.write(
            JSON.stringify({
              jsonrpc: '2.0',
              id: msg.id,
              error: { code: -32603, message: String((err && err.message) || err) },
            }) + '\n'
          );
        }
      })
      .finally(() => {
        pending--;
        maybeExit();
      });
  }

  rl.on('line', (line) => {
    const t = line.trim();
    if (!t) return;
    let msg;
    try {
      msg = JSON.parse(t);
    } catch (_) {
      return;
    }
    if (Array.isArray(msg)) {
      msg.forEach((m) => track(m));
      return;
    }
    track(msg);
  });

  rl.on('close', () => {
    inputClosed = true;
    maybeExit();
  });
}

// Chạy trực tiếp bằng `node server.js` => stdio MCP (giữ nguyên 100% hành vi cũ).
if (require.main === module) {
  startStdio();
}

module.exports = {
  SERVER_NAME,
  SERVER_VERSION,
  HUB_URL,
  REPOS,
  TOOLS,
  callTool,
  handleJsonRpc,
};

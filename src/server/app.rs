//! Axum router + embedded UI.

use axum::{
    body::Body,
    extract::Request,
    http::{header, StatusCode},
    middleware::{self, Next},
    routing::{get, post, delete},
    Router,
};
use tower_http::services::ServeDir;

use crate::server::handlers::{
    credentials::{self as cred_handlers},
    inventory::{self as inv_handlers},
    scripts::{self as script_handlers},
    tasks::{self as task_handlers},
};
use crate::server::state::AppState;

/// Build the axum application with API routes and the embedded UI.
///
/// When `state.admin_token` is set, every API request must carry an
/// `Authorization: Bearer <token>` header. The UI pages themselves remain
/// unauthenticated (they call the API, which is where enforcement happens).
pub fn app(state: AppState) -> Router {
    // API routes — protected by auth middleware when a token is configured.
    let api = Router::new()
        // API: credentials
        .route("/api/credentials", get(cred_handlers::list).post(cred_handlers::create))
        .route(
            "/api/credentials/:id",
            delete(cred_handlers::delete),
        )
        // API: inventory hosts
        .route("/api/inventory/hosts", get(inv_handlers::list_hosts).post(inv_handlers::create_host))
        .route("/api/inventory/hosts/:id", delete(inv_handlers::delete_host))
        .route("/api/inventory/groups", get(inv_handlers::list_groups))
        // API: scripts
        .route("/api/scripts", get(script_handlers::list).post(script_handlers::create))
        .route("/api/scripts/:id", get(script_handlers::get).delete(script_handlers::delete))
        // API: tasks
        .route("/api/tasks/builtin", post(task_handlers::run_builtin))
        .route("/api/tasks/script", post(task_handlers::run_script))
        .route("/api/tasks", get(task_handlers::list_task_runs))
        .route("/api/tasks/:id", get(task_handlers::get_task_run))
        .with_state(state.clone());

    let api = if let Some(token) = state.admin_token.clone() {
        api.layer(middleware::from_fn(move |request: Request<Body>, next: Next| {
            let token = token.clone();
            async move {
                let Some(value) = request.headers().get(header::AUTHORIZATION) else {
                    return Err(StatusCode::UNAUTHORIZED);
                };
                let Ok(value) = value.to_str() else {
                    return Err(StatusCode::UNAUTHORIZED);
                };
                if value != format!("Bearer {token}") {
                    return Err(StatusCode::UNAUTHORIZED);
                }
                Ok(next.run(request).await)
            }
        }))
    } else {
        api
    };

    Router::new()
        .merge(api)
        // UI
        .route("/", get(ui_root))
        .route("/ui.js", get(ui_js))
        .nest_service("/static", ServeDir::new("frontend"))
        .with_state(state)
}

/// Serves the embedded single-page UI.
async fn ui_root() -> (axum::http::HeaderMap, String) {
    let mut headers = axum::http::HeaderMap::new();
    headers.insert(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8".parse().unwrap());
    (headers, FRONTEND_HTML.to_string())
}

/// Serves the embedded UI JavaScript.
async fn ui_js() -> (axum::http::HeaderMap, String) {
    let mut headers = axum::http::HeaderMap::new();
    headers.insert(axum::http::header::CONTENT_TYPE, "application/javascript; charset=utf-8".parse().unwrap());
    (headers, FRONTEND_JS.to_string())
}

/// Embedded HTML for the management UI.
const FRONTEND_HTML: &str = r##"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>remotex — agentless remote task runner</title>
<style>
  * { box-sizing: border-box; }
  body { font-family: system-ui, -apple-system, Segoe UI, Roboto, sans-serif; margin: 0; padding: 0; background: #f5f7fa; color: #1f2937; }
  header { background: #111827; color: #fff; padding: 1rem 1.5rem; }
  header h1 { margin: 0; font-size: 1.25rem; display: flex; align-items: center; gap: 0.5rem; }
  header .sub { opacity: 0.8; font-size: 0.85rem; }
  .container { max-width: 1100px; margin: 0 auto; padding: 1rem; }
  .grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 1rem; margin-bottom: 1rem; }
  .card { background: #fff; border-radius: 8px; padding: 1rem; box-shadow: 0 1px 3px rgba(0,0,0,0.08); border: 1px solid #e5e7eb; }
  .card h2 { font-size: 0.95rem; margin: 0 0 0.75rem; text-transform: uppercase; letter-spacing: 0.05em; color: #6b7280; }
  .section { display: flex; flex-direction: column; gap: 1rem; }
  label { font-size: 0.8rem; font-weight: 600; color: #4b5563; display: block; margin-bottom: 0.25rem; }
  input, select, textarea { width: 100%; padding: 0.5rem; border: 1px solid #d1d5db; border-radius: 6px; background: #fff; font-size: 0.9rem; }
  input:focus { outline: none; border-color: #2563eb; }
  button { background: #2563eb; color: #fff; border: none; padding: 0.55rem 1rem; border-radius: 6px; font-size: 0.9rem; cursor: pointer; font-weight: 600; }
  button:hover { background: #1d4ed8; }
  button.secondary { background: #f3f4f6; color: #374151; }
  button.secondary:hover { background: #e5e7eb; }
  button:disabled { opacity: 0.6; cursor: not-allowed; }
  .row { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 0.75rem; align-items: end; }
  table { width: 100%; border-collapse: collapse; font-size: 0.85rem; }
  th, td { text-align: left; padding: 0.5rem 0.6rem; border-bottom: 1px solid #e5e7eb; }
  th { font-weight: 700; color: #6b7280; font-size: 0.75rem; text-transform: uppercase; }
  tr:hover { background: #f9fafb; }
  .badge { display: inline-block; padding: 0.15rem 0.5rem; border-radius: 999px; font-size: 0.7rem; font-weight: 700; text-transform: uppercase; }
  .badge-ok { background: #dcfce7; color: #166534; }
  .badge-bad { background: #fee2e2; color: #991b1b; }
  .badge-pend { background: #e0e7ff; color: #3730a3; }
  .mono { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 0.8rem; white-space: pre-wrap; background: #f3f4f6; padding: 0.5rem; border-radius: 6px; max-height: 400px; overflow: auto; }
  .tag { background: #eef2ff; color: #3730a3; padding: 0.1rem 0.45rem; border-radius: 4px; font-size: 0.75rem; margin-right: 0.3rem; display: inline-block; }
  .nav { display: flex; gap: 1rem; margin-bottom: 1rem; flex-wrap: wrap; }
  .nav a { color: #2563eb; text-decoration: none; font-weight: 600; font-size: 0.9rem; }
  .nav a:hover { text-decoration: underline; }
  .alert { padding: 0.75rem; border-radius: 6px; margin-bottom: 1rem; font-size: 0.85rem; }
  .alert-error { background: #fef2f2; color: #991b1b; border: 1px solid #fecaca; }
  .alert-ok { background: #f0fdf4; color: #166534; border: 1px solid #bbf7d0; }
  .cred-kind { font-size: 0.75rem; color: #6b7280; }
  textarea { min-height: 120px; resize: vertical; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
  .hidden { display: none !important; }
  .grid-2 { grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); }
</style>
</head>
<body>
<header>
  <h1>🖥️ remotex</h1>
  <div class="sub">Agentless remote task runner &mdash; SSH (Linux) &bull; WinRM (Windows) &mdash; nothing installed on targets</div>
</header>
<div class="container">
  <div id="alert" class="alert hidden"></div>

  <nav class="nav">
    <a href="#" onclick="show('inventory')">Inventory</a>
    <a href="#" onclick="show('credentials')">Credentials</a>
    <a href="#" onclick="show('scripts')">Scripts</a>
    <a href="#" onclick="show('tasks')">Tasks</a>
  </nav>

  <!-- Inventory -->
  <section id="inventory">
    <div class="card">
      <h2>Managed hosts</h2>
      <div class="row">
        <input id="inv-hostname" placeholder="Hostname / IP">
        <input id="inv-port" type="number" placeholder="Port" value="22">
        <input id="inv-username" placeholder="Username">
        <select id="inv-transport"><option>ssh</option><option>winrm</option></select>
        <select id="inv-credential"><option value="">Select credential (optional)</option></select>
        <input id="inv-groups" placeholder="Groups (comma separated)">
        <button onclick="addHost()">Add host</button>
      </div>
      <table id="inv-table">
        <thead><tr><th>Hostname</th><th>Port</th><th>User</th><th>Transport</th><th>Credential</th><th>Groups</th><th>Actions</th></tr></thead>
        <tbody></tbody>
      </table>
    </div>
  </section>

  <!-- Credentials -->
  <section id="credentials" class="hidden">
    <div class="card">
      <h2>Stored credentials (encrypted at rest)</h2>
      <p class="cred-kind">Credentials are encrypted with AES-256-GCM using the <code>REMOTEX_MASTER_KEY</code> environment variable before being written to the database. Only IDs and names are exposed.</p>
      <div class="row">
        <input id="cred-name" placeholder="Credential name">
        <select id="cred-kind"><option>Password</option><option>PrivateKey</option></select>
        <input id="cred-password" placeholder="Password">
        <input id="cred-key-data" placeholder="Private key contents" class="hidden">
        <input id="cred-passphrase" placeholder="Key passphrase (optional)">
        <button onclick="addCredential()">Add credential</button>
      </div>
      <table id="cred-table">
        <thead><tr><th>Name</th><th>Kind</th><th>Created</th><th>Actions</th></tr></thead>
        <tbody></tbody>
      </table>
    </div>
  </section>

  <!-- Scripts -->
  <section id="scripts" class="hidden">
    <div class="card">
      <h2>Scripts</h2>
      <div class="row">
        <input id="script-name" placeholder="Script name">
        <select id="script-lang"><option>shell</option><option>powershell</option></select>
        <textarea id="script-content" placeholder="Script contents..."></textarea>
        <button onclick="addScript()">Add script</button>
      </div>
      <table id="script-table">
        <thead><tr><th>Name</th><th>Language</th><th>Created</th><th>Actions</th></tr></thead>
        <tbody></tbody>
      </table>
    </div>
  </section>

  <!-- Tasks -->
  <section id="tasks">
    <div class="card">
      <h2>Run a task</h2>
      <div class="row">
        <select id="task-mode"><option value="builtin">Built-in task</option><option value="script">Run script</option></select>
        <select id="builtin-type"><option value="ping">Ping / online status</option><option value="disk">Disk usage</option><option value="osinfo">OS &amp; VM config</option></select>
        <select id="script-select"><option value="">Select script</option></select>
        <select id="task-targets" multiple size="6"></select>
        <button onclick="runTask()">Run task</button>
      </div>
      <p class="cred-kind">Targets are resolved from inventory; credentials are decrypted in memory only (never logged).</p>
    </div>

    <div class="card grid-2">
      <h2>Task history</h2>
      <table id="task-table">
        <thead><tr><th>Task</th><th>Target(s)</th><th>Status</th><th>Created</th><th>Actions</th></tr></thead>
        <tbody></tbody>
      </table>
    </div>
  </section>
</div>

<script src="/ui.js"></script>
</body>
</html>"##;

/// Embedded JavaScript for the management UI.
const FRONTEND_JS: &str = r##"const API = '/api';
let state = { sections: {}, hosts: [], credentials: [], scripts: [], tasks: [], targets: [] };

function show(id) {
  document.querySelectorAll('section').forEach(s => s.classList.add('hidden'));
  document.getElementById(id).classList.remove('hidden');
  if (id === 'inventory') loadInventory();
  if (id === 'credentials') { loadCredentials(); renderCredentialKind(); }
  if (id === 'scripts') loadScripts();
  if (id === 'tasks') { loadTasks(); loadScripts(); loadInventory(); }
}

function alertShow(msg, kind) {
  const a = document.getElementById('alert');
  a.textContent = msg;
  a.className = 'alert ' + (kind === 'error' ? 'alert-error' : 'alert-ok');
  a.classList.remove('hidden');
}
function alertHide() { document.getElementById('alert').classList.add('hidden'); }

async function api(path, opts = {}) {
  const headers = { 'Content-Type': 'application/json', ...opts.headers };
  const res = await fetch(API + path, { ...opts, headers });
  if (!res.ok) {
    const txt = await res.text().catch(() => '');
    throw new Error(txt || res.status);
  }
  const ct = res.headers.get('content-type') || '';
  if (ct.includes('application/json')) return res.json();
  return null;
}

// ---------- Credentials ----------
function renderCredentialKind() {
  const kind = document.getElementById('cred-kind').value;
  const pw = document.getElementById('cred-password');
  const kd = document.getElementById('cred-key-data');
  if (kind === 'Password') {
    pw.classList.remove('hidden'); kd.classList.add('hidden');
  } else {
    pw.classList.add('hidden'); kd.classList.remove('hidden');
  }
}
document.getElementById('cred-kind').addEventListener('change', renderCredentialKind);

async function loadCredentials() {
  try {
    state.credentials = await api('/api/credentials');
    const sel = document.getElementById('inv-credential');
    sel.innerHTML = '<option value="">Select credential (optional)</option>';
    const tbody = document.querySelector('#cred-table tbody');
    tbody.innerHTML = '';
    for (const c of state.credentials) {
      const o = document.createElement('option'); o.value = c.id; o.textContent = c.name; sel.appendChild(o);
      const tr = document.createElement('tr');
      tr.innerHTML = `<td>${c.name}</td><td><span class="tag">${c.kind}</span></td><td>${new Date(c.created_at).toLocaleString()}</td><td><button class="secondary" onclick="deleteCredential('${c.id}')">Delete</button></td>`;
      tbody.appendChild(tr);
    }
  } catch (e) { alertShow('Failed to load credentials: ' + e, 'error'); }
}

async function addCredential() {
  const name = document.getElementById('cred-name').value;
  const kind = document.getElementById('cred-kind').value;
  const body = { name, kind };
  if (kind === 'Password') body.password = document.getElementById('cred-password').value;
  else { body.key_data = document.getElementById('cred-key-data').value; body.passphrase = document.getElementById('cred-passphrase').value || undefined; }
  try {
    await api('/api/credentials', { method: 'POST', body: JSON.stringify(body) });
    alertShow('Credential added (encrypted at rest)', 'ok');
    document.getElementById('cred-name').value = '';
    document.getElementById('cred-password').value = '';
    document.getElementById('cred-key-data').value = '';
    document.getElementById('cred-passphrase').value = '';
    loadCredentials();
  } catch (e) { alertShow('Failed to add credential: ' + e, 'error'); }
}

async function deleteCredential(id) {
  if (!confirm('Delete this credential? Hosts using it will lose authentication.')) return;
  try {
    await api('/api/credentials/' + id, { method: 'DELETE' });
    loadCredentials();
    loadInventory();
  } catch (e) { alertShow('Failed to delete credential: ' + e, 'error'); }
}

// ---------- Inventory ----------
async function loadInventory() {
  try {
    state.hosts = await api('/api/inventory/hosts');
    const tbody = document.querySelector('#inv-table tbody');
    tbody.innerHTML = '';
    const sel = document.getElementById('task-targets');
    sel.innerHTML = '';
    for (const h of state.hosts) {
      const groups = (h.groups || []).join(', ');
      const tr = document.createElement('tr');
      tr.innerHTML = `<td>${h.hostname}</td><td>${h.port}</td><td>${h.username}</td><td>${h.transport_kind}</td><td>${h.credential_id || '&mdash;'}</td><td>${groups}</td><td><button class="secondary" onclick="deleteHost('${h.id}')">Delete</button></td>`;
      tbody.appendChild(tr);
      const o = document.createElement('option'); o.value = h.id; o.textContent = `${h.hostname} (${h.transport_kind})`; sel.appendChild(o);
    }
  } catch (e) { alertShow('Failed to load inventory: ' + e, 'error'); }
}

async function addHost() {
  const body = {
    hostname: document.getElementById('inv-hostname').value,
    port: parseInt(document.getElementById('inv-port').value || '22'),
    username: document.getElementById('inv-username').value,
    transport_kind: document.getElementById('inv-transport').value,
    credential_id: document.getElementById('inv-credential').value || undefined,
    groups: document.getElementById('inv-groups').value.split(',').map(s => s.trim()).filter(Boolean),
  };
  try {
    await api('/api/inventory/hosts', { method: 'POST', body: JSON.stringify(body) });
    alertShow('Host added', 'ok');
    document.getElementById('inv-hostname').value = '';
    document.getElementById('inv-username').value = '';
    document.getElementById('inv-groups').value = '';
    loadInventory();
  } catch (e) { alertShow('Failed to add host: ' + e, 'error'); }
}

async function deleteHost(id) {
  if (!confirm('Remove this host from inventory?')) return;
  try {
    await api('/api/inventory/hosts/' + id, { method: 'DELETE' });
    loadInventory();
  } catch (e) { alertShow('Failed to delete host: ' + e, 'error'); }
}

// ---------- Scripts ----------
async function loadScripts() {
  try {
    state.scripts = await api('/api/scripts');
    const tbody = document.querySelector('#script-table tbody');
    tbody.innerHTML = '';
    const sel = document.getElementById('script-select');
    sel.innerHTML = '<option value="">Select script</option>';
    for (const s of state.scripts) {
      const o = document.createElement('option'); o.value = s.id; o.textContent = s.name; sel.appendChild(o);
      const tr = document.createElement('tr');
      tr.innerHTML = `<td>${s.name}</td><td><span class="tag">${s.language}</span></td><td>${new Date(s.created_at).toLocaleString()}</td><td><button class="secondary" onclick="deleteScript('${s.id}')">Delete</button></td>`;
      tbody.appendChild(tr);
    }
  } catch (e) { alertShow('Failed to load scripts: ' + e, 'error'); }
}

async function addScript() {
  const body = {
    name: document.getElementById('script-name').value,
    language: document.getElementById('script-lang').value,
    content: document.getElementById('script-content').value,
  };
  try {
    await api('/api/scripts', { method: 'POST', body: JSON.stringify(body) });
    alertShow('Script added', 'ok');
    document.getElementById('script-name').value = '';
    document.getElementById('script-content').value = '';
    loadScripts();
  } catch (e) { alertShow('Failed to add script: ' + e, 'error'); }
}

async function deleteScript(id) {
  if (!confirm('Delete this script?')) return;
  try {
    await api('/api/scripts/' + id, { method: 'DELETE' });
    loadScripts();
  } catch (e) { alertShow('Failed to delete script: ' + e, 'error'); }
}

// ---------- Tasks ----------
document.getElementById('task-mode').addEventListener('change', function() {
  const isScript = this.value === 'script';
  document.getElementById('builtin-type').classList.toggle('hidden', isScript);
  document.getElementById('script-select').classList.toggle('hidden', !isScript);
});

async function runTask() {
  const mode = document.getElementById('task-mode').value;
  const targetIds = Array.from(document.getElementById('task-targets').selectedOptions).map(o => o.value);
  if (targetIds.length === 0) { alertShow('Select at least one target host.', 'error'); return; }

  try {
    if (mode === 'builtin') {
      const taskType = document.getElementById('builtin-type').value;
      await api('/api/tasks/builtin', { method: 'POST', body: JSON.stringify({ task_type: taskType, target_hosts: targetIds }) });
    } else {
      const scriptId = document.getElementById('script-select').value;
      if (!scriptId) { alertShow('Select a script.', 'error'); return; }
      await api('/api/tasks/script', { method: 'POST', body: JSON.stringify({ script_id: scriptId, target_hosts: targetIds }) });
    }
    alertShow('Task started', 'ok');
    loadTasks();
  } catch (e) { alertShow('Failed to run task: ' + e, 'error'); }
}

async function loadTasks() {
  try {
    state.tasks = await api('/api/tasks');
    const tbody = document.querySelector('#task-table tbody');
    tbody.innerHTML = '';
    for (const t of state.tasks) {
      const targets = (t.target_hosts || []).join(', ');
      const statusClass = t.status === 'completed' ? 'badge-ok' : (t.status === 'failed' ? 'badge-bad' : 'badge-pend');
      const tr = document.createElement('tr');
      tr.innerHTML = `<td>${t.task_type} ${t.command || ''}</td><td>${targets}</td><td><span class="badge ${statusClass}">${t.status}</span></td><td>${new Date(t.created_at).toLocaleString()}</td><td><button class="secondary" onclick="viewTask('${t.id}')">View</button></td>`;
      tbody.appendChild(tr);
    }
  } catch (e) { alertShow('Failed to load tasks: ' + e, 'error'); }
}

async function viewTask(id) {
  try {
    const t = await api('/api/tasks/' + id);
    let body = '';
    if (t.result) {
      try {
        const parsed = JSON.parse(t.result);
        body = JSON.stringify(parsed, null, 2);
      } catch { body = t.result; }
    } else {
      body = '(no result yet)';
    }
    document.getElementById('alert').innerHTML = `<strong>Task ${t.id} (${t.status})</strong><pre class="mono">${escapeHtml(body)}</pre>`;
    document.getElementById('alert').className = 'alert alert-ok';
    document.getElementById('alert').classList.remove('hidden');
  } catch (e) { alertShow('Failed to load task result: ' + e, 'error'); }
}

function escapeHtml(s) { return String(s).replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":"&#39;"}[c])); }

show('inventory');
loadCredentials();
"##;

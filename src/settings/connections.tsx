import { useEffect, useRef, useState } from 'react';
import { api, files, links, on, type AgentInfo, type McpConfig, type McpInfo, type Skill } from '../ui/bridge';
import { Ic } from '../ui/icons';
import * as i18n from '../i18n/settings/connections';

const TEXT = i18n.TEXT;

type Kind = 'github' | 'mail' | 'url' | 'json';
const KINDS: { id: Kind; icon: string }[] = [{ id: 'github', icon: 'term' }, { id: 'mail', icon: 'mail' }, { id: 'url', icon: 'globe' }, { id: 'json', icon: 'doc' }];
const HELP: Partial<Record<Kind, string>> = { github: 'https://github.com/settings/personal-access-tokens/new', mail: 'https://mcp.zapier.com' };
const INSTALL: Record<string, string> = { claude: 'npm i -g @agentclientprotocol/claude-agent-acp', gemini: 'npm i -g @google/gemini-cli', codex: 'npm i -g @agentclientprotocol/codex-acp', opencode: 'npm i -g opencode-ai', openclaw: 'npm i -g openclaw', hermes: 'iex (irm https://hermesagent.com/install.ps1)' };

/** Reads pasted server settings: {"mcpServers": {...}}, {"name": {...}} or one server. */
function parseJson(text: string): [string, McpConfig][] {
  const v = JSON.parse(text);
  const map = v?.mcpServers ?? v;
  if (map && (map.command || map.url)) return [[map.name || 'mcp', map]];
  return Object.entries(map ?? {}).filter(([, c]) => c && typeof c === 'object') as [string, McpConfig][];
}

function hostName(url: string) {
  try { const h = new URL(url).hostname.replace(/^(www|mcp|api)\./, ''); return h.split('.')[0].replace(/^./, c => c.toUpperCase()); } catch { return 'MCP'; }
}

/** Settings ▸ Connections: MCP services, skills and the other agents MoonAgent can use. */
export function LinksTab({ L, flash }: { L: 'tr' | 'en'; flash: (t: string, bad?: boolean) => void }) {
  const T = TEXT[L];
  const [list, setList] = useState<McpInfo[]>([]);
  const [skills, setSkills] = useState<Skill[]>([]);
  const [agents, setAgents] = useState<AgentInfo[]>([]);
  const [kind, setKind] = useState<Kind | null>(null);
  const [val, setVal] = useState('');
  const [name, setName] = useState('');
  const [token, setToken] = useState('');
  const [err, setErr] = useState('');
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(true);
  // removing asks once more: a linked service holds a token or an address typed in once
  const [sure, setSure] = useState('');
  const drop = (name: string) => {
    if (sure !== name) { setSure(name); setTimeout(() => setSure(x => (x === name ? '' : x)), 2500); return; }
    setSure('');
    links.remove(name).then(() => links.list().then(setList), e => flash(String(e), true));
  };
  useEffect(() => { busyRef.current = list.some(m => m.state !== 'ready' && m.state !== 'off' && m.state !== 'error'); }, [list]);

  useEffect(() => {
    const load = () => links.list().then(l => { setList(l); return l; }).catch(() => [] as McpInfo[]);
    load();
    links.skills().then(setSkills).catch(() => {});
    api.agents().then(a => setAgents(a.filter(x => x.id !== 'moon' && x.id !== 'chatgpt'))).catch(() => {});
    const un = on('mcp-changed', load);
    // a server that is still connecting reports by itself, but a slow one is polled too, and
    // only while one is connecting
    const t = setInterval(() => { if (busyRef.current) load().then(l => { busyRef.current = l.some(m => m.state !== 'ready' && m.state !== 'off' && m.state !== 'error'); }); }, 4000);
    return () => { un.then(f => f()); clearInterval(t); };
  }, []);

  // npm fetches it, which may take a minute: one at a time
  const [putting, setPutting] = useState('');
  const install = (id: string) => {
    setPutting(id);
    api.agentInstall(id).then(() => api.agents(), e => { flash(String(e), true); return api.agents(); })
      .then(a => setAgents(a.filter(x => x.id !== 'moon' && x.id !== 'chatgpt'))).catch(() => {}).finally(() => setPutting(''));
  };

  const pick = (k: Kind) => { setKind(kind === k ? null : k); setVal(''); setName(''); setToken(''); setErr(''); };

  const submit = async () => {
    setErr('');
    let add: [string, McpConfig][] = [];
    const v = val.trim();
    if (kind === 'github') {
      if (!v) return;
      add = [['GitHub', { url: 'https://api.githubcopilot.com/mcp/', headers: { Authorization: 'Bearer ' + v } }]];
    } else if (kind === 'mail' || kind === 'url') {
      if (!/^https:\/\//i.test(v)) { setErr(T.badUrl); return; }
      const n = kind === 'mail' && /zapier\.com/i.test(v) ? 'Zapier' : name.trim() || hostName(v);
      add = [[n, { url: v, ...(token.trim() ? { headers: { Authorization: 'Bearer ' + token.trim() } } : {}) }]];
    } else if (kind === 'json') {
      try { add = parseJson(v); } catch (e) { setErr(T.badJson + String(e).replace(/^SyntaxError: /, '')); return; }
      if (!add.length) { setErr(T.badJson + '{}'); return; }
    }
    setBusy(true);
    try {
      for (const [n, c] of add) await links.save(n, c);
      setKind(null); setVal(''); setToken(''); setName('');
      setList(await links.list());
    } catch (e) { setErr(String(e)); }
    setBusy(false);
  };

  const status = (m: McpInfo) => m.state === 'ready' ? T.ready(m.tools.length) : m.state === 'off' ? T.off : m.state === 'error' ? `${T.error}: ${m.error}` : T.connecting;
  const dot = (m: McpInfo) => m.state === 'ready' ? 'on' : m.state === 'error' ? 'blood' : m.state === 'off' ? 'off' : 'new';
  const steps = kind === 'github' ? T.githubSteps : kind === 'mail' ? T.mailSteps : kind === 'url' ? T.urlSteps : T.jsonSteps;

  const addSkill = async () => {
    const p = await files.pickFolder();
    if (!p) return;
    try { await links.importSkill(p); setSkills(await links.skills()); flash(T.skillAdded); } catch (e) { flash(String(e), true); }
  };

  return <>
    <p className="lead">{T.lead}</p>
    <div className="grp">{T.add}</div>
    <div className="lk-tiles">
      {KINDS.map(k => (
        <button key={k.id} aria-pressed={kind === k.id} className={'lk-tile' + (kind === k.id ? ' on' : '')} onClick={() => pick(k.id)}>
          <b><Ic n={k.icon} sw={1.8} size={15} />{T[k.id]}</b>
          <small>{T[`${k.id}Sub` as const]}</small>
        </button>
      ))}
    </div>
    {kind && (
      <div className="lk-form">
        <ol>{steps.map((s, i) => <li key={i}>{s}</li>)}</ol>
        {HELP[kind] && <div><button className="btn ghost sm" onClick={() => api.open(HELP[kind]!)}><Ic n="ext" sw={1.8} size={13} />{kind === 'github' ? T.githubHelp : T.mailHelp}</button></div>}
        {kind === 'url' && <input className="inp" placeholder={T.name} value={name} onChange={e => setName(e.target.value)} />}
        {kind === 'json'
          ? <textarea className="inp" spellCheck={false} placeholder={'{\n  "mcpServers": {\n    "memory": { "command": "npx", "args": ["-y", "@modelcontextprotocol/server-memory"] }\n  }\n}'} value={val} onChange={e => setVal(e.target.value)} />
          : <input className="inp" type={kind === 'url' ? 'text' : 'password'} spellCheck={false} placeholder={kind === 'github' ? T.githubPh : kind === 'mail' ? T.mailPh : 'https://…/mcp'} value={val} onChange={e => setVal(e.target.value)} onKeyDown={e => e.key === 'Enter' && submit()} autoFocus />}
        {kind === 'url' && <input className="inp" type="password" placeholder={T.token} value={token} onChange={e => setToken(e.target.value)} />}
        <div className="row">
          <button className="btn sm" disabled={busy || !val.trim()} onClick={submit}><Ic n="link" sw={1.8} size={14} />{T.connect}</button>
          {err && <span className="lk-err">{err}</span>}
        </div>
      </div>
    )}

    <div className="grp">{T.linked}</div>
    {!list.length && <p className="muted">{T.none}</p>}
    {list.map(m => (
      <div className="prov lk-srv" key={m.name} title={m.state === 'ready' ? m.tools.join(', ') : m.error || undefined}>
        <span className={'dotc ' + dot(m)} />
        <b>{m.name}</b>
        <span className="lk-st">{status(m)}</span>
        <span className="sp" />
        {m.state === 'error' && <button className="btn ghost sm" onClick={() => links.toggle(m.name, true).catch(e => flash(String(e), true))}>{T.retry}</button>}
        <button className={'sw' + (m.state !== 'off' ? ' on' : '')} role="switch" aria-checked={m.state !== 'off'} aria-label={m.name} onClick={() => links.toggle(m.name, m.state === 'off').then(() => links.list().then(setList), e => flash(String(e), true))} />
        <button className={'x' + (sure === m.name ? ' sure' : '')} aria-label={sure === m.name ? T.sure : T.remove} title={T.remove} onClick={() => drop(m.name)}>{sure === m.name ? T.sure : <Ic n="trash" sw={1.8} size={14} />}</button>
      </div>
    ))}
    <p className="msub muted"><Ic n="shield" sw={1.8} size={12} /> {T.safe}</p>

    <div className="grp">{T.skills}</div>
    <p className="msub muted">{T.skillsSub}</p>
    <div className="facts">
      {!skills.length && <p className="muted">{T.noSkills}</p>}
      {skills.map(s => <div className="fact" key={s.path}><Ic n="sparkle" sw={1.8} size={13} /><span><b>{s.name}</b>{s.description && ' · ' + s.description}</span><button className="x" title={s.path} onClick={() => files.reveal(s.path)}><Ic n="folder" sw={1.8} size={13} /></button></div>)}
    </div>
    <div className="row lk-row">
      <button className="btn ghost sm" onClick={addSkill}><Ic n="folder" sw={1.8} size={14} />{T.addSkill}</button>
      <button className="btn ghost sm" onClick={() => links.skillsFolder()}><Ic n="ext" sw={1.8} size={14} />{T.openSkills}</button>
    </div>

    <div className="grp">{T.agents}</div>
    <p className="msub muted">{T.agentsSub}</p>
    {agents.map(a => (
      <div className="prov" key={a.id}>
        <span className={'dotc ' + (a.installed ? 'on' : 'off')} />
        <b>{a.name}</b>
        <span className="lk-st">{a.installed ? T.installed : T.notInstalled}</span>
        <span className="sp" />
        {!a.installed && INSTALL[a.id]?.startsWith('npm ') && <button className="btn sm" disabled={!!putting} onClick={() => install(a.id)}><Ic n="down" sw={1.8} size={13} />{putting === a.id ? T.installing : T.install}</button>}
        {!a.installed && INSTALL[a.id] && <button className="btn ghost sm" title={INSTALL[a.id]} onClick={() => navigator.clipboard.writeText(INSTALL[a.id]).then(() => flash(T.copied))}><Ic n="copy" sw={1.8} size={13} />{T.copy}</button>}
      </div>
    ))}
  </>;
}

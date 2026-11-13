// T27 gateway dashboard: self-contained floating container in shell.overlay
// (frame-wide layer, replaceRisk none) -- NOT in the shared composer strip.
// Presentation only: the stream is law-encoded at write time (specs/mcp
// policy + log contract); this panel filters and renders.
window.__ModuleLoader__.load({
  id: '@local/t27-gateway',
  factory(require) {
    const React = require('react');
    const h = React.createElement;

    const TOKEN = 'var(--dsw-alias-color-text-secondary, inherit)';
    const DENYC = 'var(--dsw-alias-color-status-danger, #c0392b)';
    const CTRL = { fontSize: 11, padding: '2px 6px',
      background: 'var(--dsw-alias-color-background-primary, transparent)',
      color: 'inherit', border: '1px solid var(--dsw-alias-color-border, transparent)',
      borderRadius: 4, cursor: 'pointer' };
    const PANEL = { position: 'fixed', left: '50%', transform: 'translateX(-50%)', bottom: 44, zIndex: 60, width: 460,
      maxWidth: 'calc(100vw - 24px)', maxHeight: '55vh', overflowY: 'auto', boxSizing: 'border-box',
      border: '1px solid var(--dsw-alias-color-border, transparent)',
      borderRadius: 8, padding: '8px 10px',
      background: 'var(--dsw-alias-color-background-secondary, #2a2a2e)',
      fontFamily: 'inherit', boxShadow: '0 8px 24px rgba(0,0,0,0.35)' };

    function GatewayDashboard() {
      const [collapsed, setCollapsed] = React.useState(false);
      const panelRef = React.useRef(null);
      const [events, setEvents] = React.useState([]);
      const [meta, setMeta] = React.useState({ host: 'local', policy: 3 });
      const [live, setLive] = React.useState(true);
      const [tool, setTool] = React.useState('');
      const [status, setStatus] = React.useState('');
      const [text, setText] = React.useState('');
      const [detail, setDetail] = React.useState(null);
      const [error, setError] = React.useState('');

      React.useEffect(() => {
        const frame = document.querySelector('.M-qPJq_frame');
        if (!frame) return undefined;
        if (collapsed) { frame.style.paddingBottom = ''; return undefined; }
        const apply = () => {
          const h = panelRef.current ? panelRef.current.offsetHeight : 0;
          frame.style.paddingBottom = (h + 16) + 'px';
        };
        apply();
        let ro = null;
        if (typeof ResizeObserver !== 'undefined' && panelRef.current) {
          ro = new ResizeObserver(apply);
          ro.observe(panelRef.current);
        }
        return () => { if (ro) ro.disconnect(); frame.style.paddingBottom = ''; };
      }, [collapsed]);

      React.useEffect(() => {
        if (collapsed || !live) return undefined;
        const tick = () => {
          fetch('/api/t27-gateway/audit').then(r => {
            if (!r.ok) throw new Error('HTTP ' + r.status);
            return r.json();
          }).then(d => {
            setEvents(d.events || []);
            setMeta({ host: d.host || 'local', policy: d.policy || 3 });
            setError('');
          }).catch(e => setError(String(e.message || e)));
        };
        tick();
        const t = setInterval(tick, 10000);
        return () => clearInterval(t);
      }, [collapsed, live]);

      const filtered = events.filter(e =>
        (!tool || e.component === tool) &&
        (!status || String(e.status) === status) &&
        (!text || (e.line || '').indexOf(text) !== -1));

      if (collapsed) {
        return h('button', { onClick: () => setCollapsed(false),
          title: 'Open T27 gateway dashboard',
          style: { position: 'fixed', left: '50%', transform: 'translateX(-50%)', bottom: 12, zIndex: 60, ...CTRL } },
          'T27 gateway');
      }

      const sel = { ...CTRL };
      const inp = { ...CTRL, flex: '1 1 120px', minWidth: 110 };

      return h('div', { ref: panelRef, role: 'region', 'aria-label': 'T27 gateway dashboard', style: PANEL },
        h('div', { style: { display: 'flex', justifyContent: 'space-between',
          alignItems: 'baseline', marginBottom: 6 } },
          h('strong', { style: { fontSize: 12 } }, 'T27 gateway'),
          h('span', { style: { fontSize: 11, opacity: 0.7 } },
            `${filtered.length}/${events.length} · host:${meta.host} · policy v${meta.policy}`),
          h('button', { onClick: () => setCollapsed(true), title: 'Collapse',
            style: { ...CTRL, marginLeft: 6 } }, '–')),
        error && h('div', { style: { fontSize: 11, color: DENYC, marginBottom: 4 } },
          'fetch error: ' + error),
        h('div', { style: { display: 'flex', gap: 6, marginBottom: 6,
          flexWrap: 'wrap', alignItems: 'center' } },
          h('select', { value: tool, onChange: e => setTool(e.target.value), style: sel },
            h('option', { value: '' }, 'all tools'),
            ['gateway.status', 'dsh.status', 'cdp.observe', 'gateway.metrics',
             'gateway.health', 'gateway.policy.audit', 'gateway.config.get',
             'gateway.routes.list', 'gateway.version', 'gateway.logs.head']
              .map(n => h('option', { value: n }, n))),
          h('select', { value: status, onChange: e => setStatus(e.target.value), style: sel },
            h('option', { value: '' }, 'all statuses'),
            h('option', { value: '0' }, 'ALLOW'),
            h('option', { value: '1' }, 'DENY')),
          h('input', { value: text, placeholder: 'filter text…',
            onChange: e => setText(e.target.value), style: inp }),
          h('button', { onClick: () => setLive(!live), title: 'live tail refreshes every 10s',
            style: { ...CTRL } }, live ? 'live ⏸' : 'paused ▶')),
        h('div', { style: { maxHeight: 168, overflowY: 'auto' } },
          filtered.length === 0
            ? h('div', { style: { fontSize: 11, opacity: 0.6, padding: '4px 0' } },
                error ? 'no events (fetch failed — see error above)'
                      : 'no matching gateway calls')
            : filtered.slice(-40).map((e, k) => h('div', { key: (e.line || '') + k,
              onClick: () => setDetail(e), style: {
                display: 'flex', gap: 8, fontSize: 11, lineHeight: '16px', cursor: 'pointer',
                color: TOKEN, borderBottom: '1px dotted var(--dsw-alias-color-border, transparent)' } },
            h('span', { style: { flex: '0 0 auto', opacity: 0.7 } }, e.component),
            h('span', { style: { flex: '0 0 auto', opacity: 0.7 } }, e.scope || ''),
            h('span', { style: { flex: '0 0 auto', fontWeight: e.status === 1 ? 600 : 400,
              color: e.status === 1 ? DENYC : 'inherit' } }, e.status === 1 ? 'DENY' : 'ALLOW')))),
        detail && h('div', { style: { marginTop: 6, fontSize: 11, whiteSpace: 'pre-wrap',
          background: 'var(--dsw-alias-color-background-primary, transparent)',
          padding: 6, borderRadius: 6 } },
          h('div', {}, 'detail:'),
          h('div', {}, detail.line)));
    }

    return {
      inject: ['slots'],
      apply(ctx) {
        ctx.slots.inject('shell.overlay', () => ctx.slots.register({
          name: 'shell.overlay', id: 't27-gateway-dashboard', order: 6, label: 'T27 gateway',
        }, GatewayDashboard));
      },
    };
  },
});

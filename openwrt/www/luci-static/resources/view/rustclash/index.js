'use strict';
'require view';
'require uci';
'require fs';

return view.extend({
	load: function() {
		return uci.load('rustclash');
	},

	render: function() {
		const port = Number(uci.get('rustclash', 'config', 'web_port') || 9090);
		const url = new URL('http://' + window.location.hostname);
		url.port = String(port);
		const status = E('p', { role: 'status' }, '正在检测…');
		const message = E('p', { role: 'alert' });
		const run = async (action) => {
			const r = await fs.exec('/etc/init.d/rustclash', [action]);
			if (r.code !== 0) throw new Error('请检查服务和 LuCI 管理权限');
			return r.stdout.trim();
		};
		const check = async () => {
			try {
				const r = JSON.parse(await run('check_network'));
				const dns = { off: '未接管', configured: '已配置，未验证 Fake-IP', mapped: '已验证 Fake-IP', failed: '配置异常', conflict: '配置冲突，请检查实例目录、已有文件或全局上游' };
				status.textContent = [
					'核心进程 ' + (r.core === 'running' ? '运行中' : '未运行'),
					'DNS ' + (dns[r.dns] || '未知'),
					'透明代理 ' + (r.redirect === 'installed' ? '已安装规则' : '未安装规则'),
					'模式 ' + (r.mode || 'off'),
					'本机代理 ' + (r.router_output ? '开启' : '关闭'),
					'透明 UDP ' + (r.udp_tproxy ? '开启' : '关闭')
				].join('　·　');
			} catch (_) { status.textContent = '无法读取服务状态，请检查 LuCI 权限'; }
		};
		const login = async function() {
			this.disabled = true;
			message.textContent = '';
			try {
				const ticket = await run('luci_ticket');
				if (!/^[a-f0-9-]{36}$/.test(ticket)) throw new Error('无效凭据');
				const form = E('form', { action: url.origin + '/luci-login', method: 'post' }, [
					E('input', { type: 'hidden', name: 'ticket', value: ticket })
				]);
				document.body.appendChild(form);
				form.submit();
				form.remove();
			} catch (_) {
				message.textContent = '无法签发临时凭据，请确认核心运行中且当前账号有管理权限。';
			} finally { this.disabled = false; }
		};
		check();
		return E('div', { 'class': 'cbi-map' }, [
			E('h2', {}, 'RustClash'), status,
			E('p', {}, '进入面板后可在运行状态中检测出口联网。临时会话有效期 30 分钟，到期或刷新后请从这里重新进入。'),
			E('p', {}, '面板使用 HTTP，请仅在可信局域网中使用。'),
			E('div', { style: 'display:flex;gap:8px;flex-wrap:wrap' }, [
				E('button', { type: 'button', 'class': 'cbi-button cbi-button-action', click: login }, '使用 LuCI 身份进入面板'),
				E('button', { type: 'button', 'class': 'cbi-button', click: check }, '重新检测'),
				E('a', { 'class': 'cbi-button', href: url.href, target: '_blank', rel: 'noopener noreferrer' }, '独立登录')
			]), message
		]);
	},

	handleSaveApply: null,
	handleSave: null,
	handleReset: null
});

'use strict';
'require view';
'require uci';

return view.extend({
	load: function() {
		return uci.load('rustclash').catch(function() { return null; });
	},

	render: function() {
		var port = uci.get('rustclash', 'config', 'web_port') || '9090';
		var url = 'http://' + window.location.hostname + ':' + port + '/';

		return E('div', { 'class': 'cbi-map' }, [
			E('div', {
				'style': 'display:flex;align-items:center;justify-content:space-between;flex-wrap:wrap;gap:8px;margin-bottom:10px;'
			}, [
				E('h2', { 'style': 'margin:0;' }, 'RustClash'),
				E('div', { 'style': 'display:flex;gap:8px;' }, [
					E('a', {
						'class': 'cbi-button cbi-button-action',
						'href': url,
						'target': '_blank',
						'rel': 'noopener noreferrer'
					}, '新窗口打开控制面板'),
					E('a', {
						'class': 'cbi-button',
						'href': 'https://github.com/longwudf/rustclash',
						'target': '_blank',
						'rel': 'noopener noreferrer'
					}, 'GitHub 仓库')
				])
			]),
			E('p', {}, '管理用户名为 admin，首次启动后请通过 SSH 查看 /etc/rustclash/admin.token。仅在可信网络中使用 HTTP。'),
			window.location.protocol === 'https:' ? E('p', {}, '请点击上方按钮在新窗口打开面板。') : E('iframe', {
				'src': url,
				'style': 'width:100%;height:calc(100vh - 150px);min-height:680px;border:1px solid #e2e8f0;border-radius:8px;background:#fff;'
			})
		]);
	},

	handleSaveApply: null,
	handleSave: null,
	handleReset: null
});

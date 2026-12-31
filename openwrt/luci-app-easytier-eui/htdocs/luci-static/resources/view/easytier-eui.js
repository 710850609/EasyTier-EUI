'use strict';
'require view';
'require ui';

return view.extend({
	render: function() {
		var errorEl = E('div', {
			'class': 'eui-embedded-error',
			'role': 'alert',
			'style': 'display: none; position: absolute; top: 0; right: 0; bottom: 0; left: 0; align-items: center; justify-content: center; padding: 24px; text-align: center; color: #666; font-size: 14px; pointer-events: none;'
		}, _('EasyTier-EUI 服务暂不可用，请检查服务是否已启动。'));

		var iframeEl = E('iframe', {
			'class': 'eui-embedded-frame',
			'title': _('EasyTier-EUI'),
			'style': 'width: 100%; height: calc(100vh - 90px); min-height: 520px; border: 0; display: block;'
		});

		var hideError = function() {
			errorEl.style.display = 'none';
		};
		var showError = function() {
			errorEl.style.display = 'flex';
		};
		var checkLoaded = function() {
			try {
				var doc = iframeEl.contentDocument || (iframeEl.contentWindow && iframeEl.contentWindow.document);
				if (doc && doc.getElementById('app')) {
					hideError();
					return;
				}
			} catch (e) {
				// 无法访问 iframe 文档时不误报
				hideError();
				return;
			}
			showError();
		};

		iframeEl.addEventListener('load', checkLoaded);
		iframeEl.addEventListener('error', showError);
		iframeEl.src = '/cgi-bin/easytier-eui/';

		return E('div', { 'class': 'cbi-map', 'style': 'margin: 0; padding: 0;' }, [
			E('div', { 'class': 'cbi-section', 'style': 'padding: 0; margin: 0; position: relative;' }, [
				iframeEl,
				errorEl
			])
		]);
	},

	handleSaveApply: null,
	handleSave: null,
	handleReset: null
});

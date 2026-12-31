'use strict';
'require view';
'require ui';
'require fs';

function parseUciConfig(text) {
	var cfg = {
		port: '15666'
	};
	String(text || '').split(/\r?\n/).forEach(function(line) {
		var m = line.match(/^\s*option\s+port\s+['"]?([^'"\s]+)['"]?/);
		if (m)
			cfg.port = m[1];
	});
	return cfg;
}

return view.extend({
	load: function() {
		return fs.read('/etc/config/easytier-eui').catch(function() { return ''; });
	},

	render: function(data) {
		var cfg = parseUciConfig(data);
		var port = String(cfg.port || '15666');
		var extUrl = 'http://' + window.location.hostname + ':' + port + '/';
		var cgiUrl = '/cgi-bin/easytier-eui/';

		var openBtn = E('button', {
			'class': 'btn cbi-button cbi-button-apply',
			'type': 'button',
			'title': extUrl,
			'click': function(ev) {
				ev.preventDefault();
				window.open(extUrl, '_blank', 'noopener');
			}
		}, _('Open in new tab'));

		var iframeEl = E('iframe', {
			'class': 'eui-embedded-frame',
			'src': cgiUrl,
			'title': _('EasyTier-EUI'),
			'style': 'width: 100%; height: calc(100vh - 150px); min-height: 520px; border: 0; display: block;'
		});

		return E('div', { 'class': 'cbi-map' }, [
			E('div', {
				'class': 'cbi-map-title-row',
				'style': 'display: flex; justify-content: space-between; align-items: center; margin-bottom: 10px;'
			}, [
				E('h2', { 'style': 'margin: 0;' }, _('EasyTier-EUI')),
				openBtn
			]),
			E('div', { 'class': 'cbi-section', 'style': 'padding: 0; margin: 0;' }, [
				iframeEl
			])
		]);
	},

	handleSaveApply: null,
	handleSave: null,
	handleReset: null
});

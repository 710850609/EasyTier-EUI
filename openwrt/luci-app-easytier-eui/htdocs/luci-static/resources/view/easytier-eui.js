'use strict';
'require view';
'require ui';
'require fs';
'require poll';

function parseUciConfig(text) {
	var cfg = {
		enabled: '1',
		host: '0.0.0.0',
		port: '15666',
		log_level: 'warn'
	};
	String(text || '').split(/\r?\n/).forEach(function(line) {
		var m = line.match(/^\s*option\s+(enabled|host|port|log_level)\s+['"]?([^'"\s]+)['"]?/);
		if (m)
			cfg[m[1]] = m[2];
	});
	return cfg;
}

function serviceRunning(res) {
	return !!(res && res.code === 0);
}

function formatStatusText(running) {
	return running ? _('Running') : _('Stopped');
}

return view.extend({
	load: function() {
		return Promise.all([
			fs.read('/etc/config/easytier-eui').catch(function() { return ''; }),
			fs.exec('/etc/init.d/easytier-eui', ['running']).catch(function() {
				return { code: 1, stdout: '', stderr: '' };
			})
		]);
	},

	render: function(data) {
		var cfg = parseUciConfig(data[0]);
		var running = serviceRunning(data[1]);
		var statusEl = E('span', {}, formatStatusText(running));
		var port = String(cfg.port || '15666');
		var url = 'http://' + window.location.hostname + ':' + port + '/';
		var cgiUrl = '/cgi-bin/easytier-eui/';

		poll.add(function() {
			return fs.exec('/etc/init.d/easytier-eui', ['running']).then(function(res) {
				statusEl.textContent = formatStatusText(serviceRunning(res));
			}).catch(function() {
				statusEl.textContent = formatStatusText(false);
			});
		}, 5);

		var iframeEl = E('iframe', {
			'class': 'eui-embedded-frame',
			'src': cgiUrl,
			'title': _('EasyTier-EUI'),
			'style': 'width: 100%; height: 75vh; border: 0; display: block;'
		});

		return E('div', { 'class': 'cbi-map' }, [
			E('h2', {}, _('EasyTier-EUI')),
			E('div', { 'class': 'cbi-map-descr' },
				_('EasyTier-EUI is managed by the procd service and an embedded web UI; this page embeds it via same-origin CGI and opens the standalone UI in a new tab.')),
			E('div', { 'class': 'cbi-section' }, [
				E('table', { 'class': 'table' }, [
					E('tr', { 'class': 'tr' }, [
						E('td', { 'class': 'td left', 'width': '33%' }, _('Service status')),
						E('td', { 'class': 'td left' }, statusEl)
					]),
					E('tr', { 'class': 'tr' }, [
						E('td', { 'class': 'td left' }, _('Web UI address')),
						E('td', { 'class': 'td left' }, E('code', {}, url))
					]),
					E('tr', { 'class': 'tr' }, [
						E('td', { 'class': 'td left' }, _('Listen host / port')),
						E('td', { 'class': 'td left' }, cfg.host + ':' + port)
					]),
					E('tr', { 'class': 'tr' }, [
						E('td', { 'class': 'td left' }, _('Log level')),
						E('td', { 'class': 'td left' }, cfg.log_level)
					])
				]),
				E('div', { 'class': 'cbi-section-node' }, [
					E('button', {
						'class': 'btn cbi-button cbi-button-apply',
						'type': 'button',
						'click': function(ev) {
							ev.preventDefault();
							window.open(url, '_blank', 'noopener');
						}
					}, _('Open EasyTier-EUI in new tab')),
					E('p', { 'class': 'cbi-map-descr' },
						_('Networking configuration is stored by EasyTier-EUI itself. Change enabled/host/port/log_level in /etc/config/easytier-eui and restart the service.'))
				])
			]),
			E('div', { 'class': 'cbi-section' }, [
				iframeEl
			])
		]);
	},

	handleSaveApply: null,
	handleSave: null,
	handleReset: null
});

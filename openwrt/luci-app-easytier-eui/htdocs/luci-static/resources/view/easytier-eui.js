'use strict';
'require view';
'require ui';

return view.extend({
	render: function() {
		var iframeEl = E('iframe', {
			'class': 'eui-embedded-frame',
			'src': '/cgi-bin/easytier-eui/',
			'title': _('EasyTier-EUI'),
			'style': 'width: 100%; height: calc(100vh - 90px); min-height: 520px; border: 0; display: block;'
		});

		return E('div', { 'class': 'cbi-map', 'style': 'margin: 0; padding: 0;' }, [
			E('div', { 'class': 'cbi-section', 'style': 'padding: 0; margin: 0;' }, [
				iframeEl
			])
		]);
	},

	handleSaveApply: null,
	handleSave: null,
	handleReset: null
});

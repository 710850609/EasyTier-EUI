#!/bin/sh
# uhttpd CGI entry for same-origin embedded EasyTier-EUI.
# URL prefix: /cgi-bin/easytier-eui (no .cgi suffix); PATH_INFO carries
# the internal route (/assets/..., /api/...).
export EUI_HOME=/opt/easytier-eui
export EUI_CGI_PROXY_SOCKET="/var/run/easytier-eui.sock"
exec /opt/easytier-eui/eui cgi-proxy

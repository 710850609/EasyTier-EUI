#!/bin/sh
# iStore auto-configuration hook for EasyTier-EUI.
# iStore passes the selected data-disk path in ISTORE_CONF_DIR; the service
# keeps its runtime data under /opt/easytier-eui (or the configured EUI_HOME).

[ -n "$ISTORE_CONF_DIR" ] || exit 1

ENABLED=1
[ -z "$ISTORE_DONT_START" ] || ENABLED=0

uci -q batch <<-EOF >/dev/null || exit 1
	set easytier-eui.main.enabled='$ENABLED'
	commit easytier-eui
EOF

if [ "$ENABLED" = "1" ]; then
	/etc/init.d/easytier-eui restart
else
	/etc/init.d/easytier-eui stop
fi

exit 0

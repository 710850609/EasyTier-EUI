# SPDX-License-Identifier: GPL-3.0-only
#
# EasyTier-EUI LuCI client-side JS view package (all architectures).
# Only menu/acl metadata and a JS view; no Lua, no luci-compat, no init/config.

include $(TOPDIR)/rules.mk

# Keep in sync with repository version.env (final version generated from EUI_APP_VERSION / EUI_ET_VERSION / EUI_PRERELEASE).
PKG_VERSION:=$(if $(EUI_PKG_VERSION),$(EUI_PKG_VERSION),2.7.020701)
PKG_RELEASE:=$(if $(EUI_PKG_RELEASE),$(EUI_PKG_RELEASE),957009)

LUCI_TITLE:=EasyTier-EUI Web UI launcher
LUCI_DESCRIPTION:=LuCI status page and launcher for the EasyTier-EUI Web UI
LUCI_DEPENDS:=+luci-base +eui
LUCI_PKGARCH:=all
PKG_LICENSE:=GPL-3.0-only
PKG_MAINTAINER:=EasyTier-EUI <https://github.com/710850609/EasyTier-EUI>

ifneq ($(wildcard $(TOPDIR)/feeds/luci/luci.mk),)
include $(TOPDIR)/feeds/luci/luci.mk
else
include ../../luci.mk
endif

# call BuildPackage - OpenWrt buildroot signature

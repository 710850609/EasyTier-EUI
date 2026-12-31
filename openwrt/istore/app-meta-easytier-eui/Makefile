# SPDX-License-Identifier: GPL-3.0-only
#
# iStore software-center metadata package for EasyTier-EUI.
# Owns META_* metadata, software-center icon and config.sh only; it does not
# install app manifests, registration links or runtime assets (those belong to
# eui / luci-app-easytier-eui).

include $(TOPDIR)/rules.mk

# Keep in sync with repository version.env (final version generated from EUI_APP_VERSION / EUI_ET_VERSION / EUI_PRERELEASE).
PKG_VERSION:=$(if $(EUI_PKG_VERSION),$(EUI_PKG_VERSION),2.7.020701)
PKG_RELEASE:=$(if $(EUI_PKG_RELEASE),$(EUI_PKG_RELEASE),957009)

META_TITLE:=EasyTier-EUI
META_TITLE.en:=EasyTier-EUI
META_DEPENDS:=+eui +luci-app-easytier-eui
META_DESCRIPTION:=EasyTier 异地组网 Web 管理界面
META_DESCRIPTION.en:=Web UI and service backend for EasyTier mesh VPN
META_AUTHOR:=EasyTier-EUI
META_ARCH:=x86_64 aarch64
META_TAGS:=net vpn
META_LUCI_ENTRY:=/cgi-bin/luci/admin/services/easytier-eui
META_WEBSITE:=https://github.com/710850609/EasyTier-EUI
META_TUTORIAL:=
META_AUTOCONF:=enable
META_UCI:=easytier-eui

include ../../meta.mk

# call BuildPackage - OpenWrt buildroot signature

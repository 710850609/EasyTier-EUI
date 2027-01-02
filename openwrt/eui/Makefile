# SPDX-License-Identifier: GPL-3.0-only
#
# EasyTier-EUI headless backend package (Rust `eui`, embedded frontend).
# Sole owner of /etc/init.d/easytier-eui and /etc/config/easytier-eui.

include $(TOPDIR)/rules.mk

PKG_NAME:=eui
# Keep in sync with repository version.env (final version generated from EUI_APP_VERSION / EUI_ET_VERSION / EUI_PRERELEASE).
# EUI_PKG_VERSION / EUI_PKG_RELEASE are package-scoped CI overrides; never
# override global PKG_VERSION on the OpenWrt make command line because it also
# changes feeds packages (e.g. lang/rust) and breaks the build.
PKG_VERSION:=$(if $(EUI_PKG_VERSION),$(EUI_PKG_VERSION),2.7.020701)
PKG_RELEASE:=$(if $(EUI_PKG_RELEASE),$(EUI_PKG_RELEASE),957009)

# Local SDK smoke builds can point EUI_LOCAL_SOURCE_DIR at the repository root
# (with frontend/dist built) instead of fetching a tagged archive.
EUI_LOCAL_SOURCE_DIR?=
EUI_FRONTEND_DIST?=
EUI_ET_VERSION?=2.7.1
# Default bundle easytier-core/easytier-cli into /opt/easytier-eui/core.
# Set EUI_BUNDLE_CORE=0 to build the slim package that depends on external
# easytier-core (init falls back to /usr/bin symlinks).
EUI_BUNDLE_CORE?=1
# Existing directory containing easytier-core / easytier-cli for bundled builds.
# CI prepares it from the EasyTier release matching EUI_ET_VERSION.
EUI_ET_CORE_DIR?=
# CI-only override: use an eui binary cross-compiled by the workflow with the
# same Rust source/toolchain instead of bootstrapping rust/host from source
# inside every SDK job. Real buildroot/SDK source builds leave this empty and
# use the standard rust/host + rust-package.mk path below.
EUI_PREBUILT_EUI?=

ifeq ($(strip $(EUI_BUNDLE_CORE)),0)
  EUI_CORE_DEPENDS:=+easytier-core
else
  EUI_CORE_DEPENDS:=
endif

ifeq ($(strip $(EUI_LOCAL_SOURCE_DIR)),)
PKG_SOURCE_PROTO:=git
PKG_SOURCE_URL:=https://github.com/710850609/EasyTier-EUI.git
PKG_SOURCE_VERSION:=v$(PKG_VERSION)-$(PKG_RELEASE)
PKG_MIRROR_HASH:=skip
endif

PKG_LICENSE:=GPL-3.0-only
PKG_LICENSE_FILES:=LICENSE
PKG_MAINTAINER:=EasyTier-EUI <https://github.com/710850609/EasyTier-EUI>

ifeq ($(strip $(EUI_PREBUILT_EUI)),)
PKG_BUILD_DEPENDS:=rust/host
endif
PKG_BUILD_PARALLEL:=1

include $(INCLUDE_DIR)/package.mk

ifeq ($(strip $(EUI_PREBUILT_EUI)),)
RUST_PACKAGE_MK:=$(firstword $(wildcard \
	$(TOPDIR)/feeds/packages/lang/rust/rust-package.mk \
	$(CURDIR)/../../lang/rust/rust-package.mk))
ifeq ($(strip $(RUST_PACKAGE_MK)),)
  $(error rust-package.mk not found; enable the packages feed (lang/rust))
endif
include $(RUST_PACKAGE_MK)

RUST_PKG_FEATURES:=serve,cgi-proxy,embed-frontend
CARGO_PKG_ARGS+=--no-default-features
CARGO_PKG_VARS+= \
	EUI_BUILD_VERSION=$(PKG_VERSION)-$(PKG_RELEASE) \
	EUI_ET_VERSION=$(EUI_ET_VERSION) \
	EUI_FRONTEND_DIST=$(PKG_BUILD_DIR)/frontend/dist \
	EUI_REQUIRE_FRONTEND_EMBED=1
else
ifeq ($(wildcard $(EUI_PREBUILT_EUI)),)
  $(error EUI_PREBUILT_EUI does not exist: $(EUI_PREBUILT_EUI))
endif
endif

define Package/eui
  SECTION:=net
  CATEGORY:=Network
  SUBMENU:=VPN
  TITLE:=EasyTier-EUI headless backend (Rust, embedded frontend)
  URL:=https://github.com/710850609/EasyTier-EUI
  DEPENDS:=@(aarch64||arm||i386||loongarch64||mips||mips64||mips64el||mipsel||powerpc||powerpc64||riscv64||x86_64) +libc $(EUI_CORE_DEPENDS)
  PROVIDES:=easytier-eui
endef

define Package/eui/description
  EasyTier-EUI headless HTTP backend written in Rust with an embedded web UI.
  Uses the Process backend (easytier-core / easytier-cli) and does not bundle
  FFI libraries. Bundles easytier-core/easytier-cli by default; set
  EUI_BUNDLE_CORE=0 to use the external easytier-core package instead.
endef

define Package/eui/conffiles
/etc/config/easytier-eui
endef

define Package/eui/postinst
#!/bin/sh
[ -n "$${IPKG_INSTROOT}" ] || {
	[ -x /etc/init.d/easytier-eui ] && /etc/init.d/easytier-eui enable
	# Protect /cgi-bin/easytier-eui with uhttpd Basic Auth (system root password).
	if command -v uci >/dev/null 2>&1; then
		if [ -z "$$(uci -q get uhttpd.main.config)" ]; then
			uci -q delete uhttpd.easytier_eui
			uci set uhttpd.easytier_eui='httpauth'
			uci set uhttpd.easytier_eui.prefix='/cgi-bin/easytier-eui'
			uci set uhttpd.easytier_eui.username='root'
			uci set uhttpd.easytier_eui.password='$$p$$root'
			uci -q del_list uhttpd.main.httpauth='easytier_eui'
			uci add_list uhttpd.main.httpauth='easytier_eui'
			uci commit uhttpd
			[ -x /etc/init.d/uhttpd ] && /etc/init.d/uhttpd restart
		else
			echo "WARN: uhttpd.main.config is customized; add '/cgi-bin/easytier-eui:root:\$$p\$$root' to it manually." >&2
		fi
	fi
}
exit 0
endef

define Package/eui/prerm
#!/bin/sh
[ -n "$${IPKG_INSTROOT}" ] || {
	if [ -x /etc/init.d/easytier-eui ]; then
		/etc/init.d/easytier-eui stop
	elif [ -x /opt/easytier-eui/eui ]; then
		EUI_HOME=/opt/easytier-eui /opt/easytier-eui/eui stop-all || true
	fi
	if [ -x /opt/easytier-eui/eui ]; then
		EUI_HOME=/opt/easytier-eui /opt/easytier-eui/eui openwrt-cleanup || true
	fi
	if command -v uci >/dev/null 2>&1; then
		uci -q del_list uhttpd.main.httpauth='easytier_eui'
		uci -q delete uhttpd.easytier_eui
		uci commit uhttpd
		[ -x /etc/init.d/uhttpd ] && /etc/init.d/uhttpd restart
	fi
}
exit 0
endef

define Build/Prepare
	rm -rf $(PKG_BUILD_DIR)
	mkdir -p $(PKG_BUILD_DIR)
ifneq ($(strip $(EUI_LOCAL_SOURCE_DIR)),)
	$(CP) "$(EUI_LOCAL_SOURCE_DIR)/rust/Cargo.toml" $(PKG_BUILD_DIR)/
	$(CP) "$(EUI_LOCAL_SOURCE_DIR)/rust/Cargo.lock" $(PKG_BUILD_DIR)/
	$(CP) "$(EUI_LOCAL_SOURCE_DIR)/rust/apps" $(PKG_BUILD_DIR)/
	$(CP) "$(EUI_LOCAL_SOURCE_DIR)/rust/crates" $(PKG_BUILD_DIR)/
else
	$(call Build/Prepare/Default)
endif
ifneq ($(strip $(EUI_FRONTEND_DIST)),)
	rm -rf $(PKG_BUILD_DIR)/frontend/dist
	mkdir -p $(PKG_BUILD_DIR)/frontend
	$(CP) $(EUI_FRONTEND_DIST) $(PKG_BUILD_DIR)/frontend/dist
endif
endef

ifeq ($(strip $(EUI_PREBUILT_EUI)),)
define Build/Compile
	$(call Build/Compile/Cargo,rust/apps/eui)
endef
else
define Build/Prepare
	rm -rf $(PKG_BUILD_DIR)
	mkdir -p $(PKG_BUILD_DIR)
endef

define Build/Compile
	mkdir -p $(PKG_INSTALL_DIR)/bin
	$(INSTALL_BIN) "$(EUI_PREBUILT_EUI)" $(PKG_INSTALL_DIR)/bin/eui
endef
endif

define Package/eui/install
	$(INSTALL_DIR) $(1)/opt/easytier-eui/core
	$(INSTALL_DIR) $(1)/opt/easytier-eui/data
	$(INSTALL_DIR) $(1)/opt/easytier-eui/logs
	$(INSTALL_DIR) $(1)/opt/easytier-eui/config
	$(INSTALL_BIN) $(PKG_INSTALL_DIR)/bin/eui $(1)/opt/easytier-eui/eui
	@if [ "$(strip $(EUI_BUNDLE_CORE))" != "0" ]; then \
		test -n "$(strip $(EUI_ET_CORE_DIR))" || { \
			echo "ERROR: EUI_BUNDLE_CORE=$(EUI_BUNDLE_CORE) requires EUI_ET_CORE_DIR (or set EUI_BUNDLE_CORE=0)" >&2; \
			exit 1; \
		}; \
		test -f "$(EUI_ET_CORE_DIR)/easytier-core" || { echo "ERROR: missing $(EUI_ET_CORE_DIR)/easytier-core" >&2; exit 1; }; \
		test -f "$(EUI_ET_CORE_DIR)/easytier-cli" || { echo "ERROR: missing $(EUI_ET_CORE_DIR)/easytier-cli" >&2; exit 1; }; \
		$(INSTALL_BIN) "$(EUI_ET_CORE_DIR)/easytier-core" $(1)/opt/easytier-eui/core/easytier-core; \
		$(INSTALL_BIN) "$(EUI_ET_CORE_DIR)/easytier-cli" $(1)/opt/easytier-eui/core/easytier-cli; \
	fi
	$(INSTALL_DIR) $(1)/etc/init.d
	$(INSTALL_BIN) ./files/easytier-eui.init $(1)/etc/init.d/easytier-eui
	$(INSTALL_DIR) $(1)/www/cgi-bin
	$(INSTALL_BIN) ./files/easytier-eui.cgi $(1)/www/cgi-bin/easytier-eui
	$(INSTALL_DIR) $(1)/etc/config
	$(INSTALL_CONF) ./files/easytier-eui.config $(1)/etc/config/easytier-eui
endef

$(eval $(call BuildPackage,eui))

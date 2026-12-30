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
# CI-only override: use an eui binary cross-compiled by the workflow with the
# same Rust source/toolchain instead of bootstrapping rust/host from source
# inside every SDK job. Real buildroot/SDK source builds leave this empty and
# use the standard rust/host + rust-package.mk path below.
EUI_PREBUILT_EUI?=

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

RUST_PKG_FEATURES:=serve,embed-frontend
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
  DEPENDS:=@(aarch64||arm||i386||loongarch64||mips||mips64||mips64el||mipsel||powerpc||powerpc64||riscv64||x86_64) +libc
  PROVIDES:=easytier-eui
endef

define Package/eui/description
  EasyTier-EUI headless HTTP backend written in Rust with an embedded web UI.
  Uses the external easytier-core / easytier-cli Process backend and does not
  bundle FFI libraries.
endef

define Package/eui/conffiles
/etc/config/easytier-eui
endef

define Package/eui/postinst
#!/bin/sh
[ -n "$${IPKG_INSTROOT}" ] || {
	[ -x /etc/init.d/easytier-eui ] && /etc/init.d/easytier-eui enable
}
exit 0
endef

define Package/eui/prerm
#!/bin/sh
[ -n "$${IPKG_INSTROOT}" ] || {
	[ -x /etc/init.d/easytier-eui ] && /etc/init.d/easytier-eui stop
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
	$(INSTALL_DIR) $(1)/etc/init.d
	$(INSTALL_BIN) ./files/easytier-eui.init $(1)/etc/init.d/easytier-eui
	$(INSTALL_DIR) $(1)/etc/config
	$(INSTALL_CONF) ./files/easytier-eui.config $(1)/etc/config/easytier-eui
endef

$(eval $(call BuildPackage,eui))

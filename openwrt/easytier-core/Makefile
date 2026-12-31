# SPDX-License-Identifier: GPL-3.0-only
#
# Optional EasyTier core/cli source package for OpenWrt / ImmortalWrt.
# Builds /usr/bin/easytier-core and /usr/bin/easytier-cli from upstream source
# at the unified EUI_ET_VERSION. If the target feed already provides a
# compatible easytier-core package, prefer that instead.

include $(TOPDIR)/rules.mk

# Keep in sync with repository version.env (EUI_ET_VERSION).
PKG_NAME:=easytier-core
PKG_VERSION:=2.7.1
PKG_RELEASE:=1

PKG_SOURCE_PROTO:=git
PKG_SOURCE_URL:=https://github.com/EasyTier/EasyTier.git
PKG_SOURCE_VERSION:=v$(PKG_VERSION)
PKG_MIRROR_HASH:=skip

PKG_LICENSE:=Apache-2.0
PKG_LICENSE_FILES:=LICENSE
PKG_MAINTAINER:=EasyTier-EUI <https://github.com/710850609/EasyTier-EUI>

PKG_BUILD_DEPENDS:=rust/host protobuf/host
PKG_BUILD_PARALLEL:=1

include $(INCLUDE_DIR)/package.mk

RUST_PACKAGE_MK:=$(firstword $(wildcard \
	$(TOPDIR)/feeds/packages/lang/rust/rust-package.mk \
	$(CURDIR)/../../lang/rust/rust-package.mk))
ifeq ($(strip $(RUST_PACKAGE_MK)),)
  $(error rust-package.mk not found; enable the packages feed (lang/rust))
endif
include $(RUST_PACKAGE_MK)

# Build the two binaries from the `easytier` crate with its default feature set
# (cli + management + tun + ...). Upstream 2.7.x declares rust-version 1.95;
# ensure the selected feed's rust/host toolchain satisfies it.

define Package/easytier-core
  SECTION:=net
  CATEGORY:=Network
  SUBMENU:=VPN
  TITLE:=EasyTier core and CLI
  URL:=https://github.com/EasyTier/EasyTier
  DEPENDS:=@(aarch64||arm||i386||loongarch64||mips||mips64||mips64el||mipsel||powerpc||powerpc64||riscv64||x86_64) +libc
endef

define Package/easytier-core/description
  EasyTier mesh VPN core and command line client built from upstream source.
endef

define Build/Compile
	$(call Build/Compile/Cargo,easytier)
endef

define Package/easytier-core/install
	$(INSTALL_DIR) $(1)/usr/bin
	$(INSTALL_BIN) $(PKG_INSTALL_DIR)/bin/easytier-core $(1)/usr/bin/easytier-core
	$(INSTALL_BIN) $(PKG_INSTALL_DIR)/bin/easytier-cli $(1)/usr/bin/easytier-cli
endef

$(eval $(call BuildPackage,easytier-core))

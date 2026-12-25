#!/bin/bash

# 统一版本配置：优先读取环境变量，其次读取仓库根目录 version.env；
# 未提供时仍沿用原有自动解析逻辑（build.sh / 旧版工作流兼容）。
load_unified_version_defaults() {
    local key value
    if [ -f "./version.env" ]; then
        while IFS='=' read -r key value || [ -n "${key:-}" ]; do
            case "$key" in
                ''|\#*) continue ;;
            esac
            key="${key//[[:space:]]/}"
            value="${value%\"}"
            value="${value#\"}"
            value="${value%\'}"
            value="${value#\'}"
            case "$key" in
                EUI_ET_VERSION)
                    if [ -z "${EUI_ET_VERSION:-}" ]; then EUI_ET_VERSION="$value"; fi
                    ;;
                EUI_BUILD_VERSION)
                    if [ -z "${EUI_BUILD_VERSION:-}" ]; then EUI_BUILD_VERSION="$value"; fi
                    ;;
                EUI_ET_REF)
                    if [ -z "${EUI_ET_REF:-}" ]; then EUI_ET_REF="$value"; fi
                    ;;
            esac
        done < ./version.env
    fi
}

load_unified_version_defaults

et_version() {
    local github_api_proxy="https://gh.felicity.ac.cn/"
    github_api_proxy=''
    local min_et_version='2.7.1'
    local fetch_url="${github_api_proxy}https://api.github.com/repos/EasyTier/EasyTier/releases/latest"

    # 检查 jq 是否存在
    if ! command -v jq &> /dev/null; then
        echo "错误：需要安装 jq" >&2
        exit 1
    fi

    # 带超时和重试的 curl，保存错误输出
    local latest_release
    local curl_error
    latest_release=$(curl -fsSL --max-time 15 --retry 1 "${fetch_url}" 2>&1)
    curl_exit_code=$?

    if [ -z "$latest_release" ] || [ $curl_exit_code -ne 0 ]; then
        echo "错误：获取最新 EasyTier 版本信息失败" >&2
        echo "  URL: ${fetch_url}" >&2
        echo "  curl 退出码: ${curl_exit_code}" >&2
        if [ -n "$latest_release" ]; then
            echo "  错误信息: ${latest_release}" >&2
        else
            echo "  错误信息: 服务器无响应或返回空内容" >&2
        fi
        echo "  请检查网络连接或稍后重试" >&2
        ET_VER="$min_et_version"
#        exit 1
    fi

    # 提取版本号
    local et_version
    et_version=$(echo "$latest_release" | jq -r .tag_name | sed 's/^v//')

    if [ -z "${et_version}" ]; then
        echo "获取最新 EasyTier 版本号失败，版本信息：${latest_release}" >&2
        exit 1
    fi

    # 语义化版本比较（修正核心问题）
    version_ge() {
    # $1 >= $2 ?
    # 用 sort -V 排序后取第一行，如果第一行是 $2，说明 $2 <= $1
        [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | head -n1)" = "$2" ]
    }

    if ! version_ge "$et_version" "$min_et_version"; then
        echo "EasyTier release 版本 ${et_version} 过低，使用最低构建版本 ${min_et_version}" >&2
        et_version="$min_et_version"
    fi

    # 通过全局变量"返回"值
    ET_VER="$et_version"
}

app_info() {
  # 转换版本号
  local et_version=$ET_VER
  local et_version_raw
  if [ -f "./version-util.sh" ]; then
      chmod +x "version-util.sh"
      et_version_raw=$(./version-util.sh -x "$et_version")
  else
      echo "错误：version-util.sh 不存在" >&2
      exit 1
  fi

#  echo "转换 easytier 版本 ${et_version} 为 ${et_version_raw}" >&2
  ET_VER_RAW="$et_version_raw"

  CHANGE_LOG_FILE="CHANGELOG.md"
  CHANGE_VER=$(awk '/^## / {print $2; exit}' "${CHANGE_LOG_FILE}")
  if [[ -z "${CHANGE_VER}" ]]; then
    # 如果第一个出现的版本号为空，则取第二个版本号
    CHANGE_VER=$(awk '/^## / {c++; if(c==2) {print $2; exit}}' "${CHANGE_LOG_FILE}")
  fi

  prerelease='true'
  if git ls-remote --tags origin "refs/tags/$CHANGE_VER*" | grep -q .; then
    echo "存在 $CHANGE_VER 开头的 tag"
  else
    echo "不存在 $CHANGE_VER 开头的 tag"
    prerelease='false'
  fi
  if [ -n "${FIXED_BUILD_VER:-}" ]; then
    version="$FIXED_BUILD_VER"
  else
    version="${CHANGE_VER}.${et_version_raw}"
    if [ "$prerelease" = "true" ]; then
      # 追加修订号 r：分钟级时间戳取后 6 位（实测 999999 可过、8 位报错，保守限制在 6 位内）
      version="${version}-$(( $(date +%s) / 60 % 1000000 ))"
    fi
  fi

#    awk -v ver="$CHANGE_VER" '
#          $0 ~ "^## " ver { found=1; next }
#          found && $0 ~ "^## " { exit }
#          found { print }
#        ' "${CHANGE_LOG_FILE}" > release_notes.txt
  release_notes=$(awk '/^## /{if(p) exit; p=1; next} p' "${CHANGE_LOG_FILE}")

  BUILD_VER="${version}"
  CHANGE_NOTES="${release_notes}"
  PRE_RELEASE="${prerelease}"
#  rm -f release_notes.txt
}

# et 版本
ET_VER="$1"
# 构建版本
BUILD_VER="$2"
# 变更说明
CHANGE_NOTES="$3"
# 是否稳定版本
PRE_RELEASE="$4"

if [ -z "${ET_VER:-}" ] || [ "${ET_VER}" = "unknown" ]; then
    if [ -n "${EUI_ET_VERSION:-}" ]; then
        ET_VER="$EUI_ET_VERSION"
        echo "使用统一 ET 版本配置: ${ET_VER}"
    else
        # 获取 et 版本号
        et_version
    fi
fi

FIXED_BUILD_VER=""
if [ -z "${BUILD_VER:-}" ] || [ "${BUILD_VER}" = "unknown" ]; then
    if [ -n "${EUI_BUILD_VERSION:-}" ]; then
        FIXED_BUILD_VER="$EUI_BUILD_VERSION"
        echo "使用统一应用版本配置: ${FIXED_BUILD_VER}"
    fi
else
    FIXED_BUILD_VER="$BUILD_VER"
fi

# 解析发布说明并生成最终版本
app_info
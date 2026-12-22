# RepublicSex 分流示例

这些可选规则沿用 `hghub` 文件名，兼容已有配置。规则只影响所匹配域名的网络路由。账号信任范围及目标地址检查见[安全与本地数据](../security.md)。

## 覆盖范围

规则文件取自 2026 年 11 月 7 日的域名清单，包含 5 条域名后缀规则和 3 条精确域名规则。

| 匹配方式 | 域名 | 用途 |
| --- | --- | --- |
| 后缀 | `huangguoai.com`、`huangguoai.ai` | [两个固定站点](../../app/src-tauri/src/lines.rs) |
| 精确 | `huangguoai.pages.dev` | 镜像地址发布页及其脚本 |
| 后缀 | `drleao.cn`、`hzjvlo.cn`、`xxbgwypx.cc` | 历史媒体和镜像样本，服务方可更换域名 |
| 精确 | `api.github.com`、`github.com` | 版本信息和项目页面，也会匹配其他程序对相同域名的访问 |

[自动切换逻辑](../../app/src-tauri/src/failover.rs)中的备用站点 `hg.45678.eu.org`、`hg1.45678.eu.org` 和 `sp1.45678.eu.org` 未包含在这组静态规则中。动态镜像、封面、播放清单、分片及重定向还可能使用其他域名。如果只有部分资源加载失败，请对照本机代理日志检查实际命中情况。

## Mihomo

使用 [hghub.list](hghub.list)，这是 `classical` 行为、`text` 格式的规则集合。将 `rules` 目录放在 Mihomo 配置目录中，合并以下配置，并把 `PROXY` 替换成已有代理组名。规则应放在其他兜底规则之前。

```yaml
rule-providers:
  hghub:
    type: file
    behavior: classical
    format: text
    path: ./rules/hghub.list

rules:
  - RULE-SET,hghub,PROXY
```

也可通过 HTTP 托管该文件后使用 `type: http`，填写实际 `url` 和更新周期。`.list` 不包含策略名，不要直接作为完整的 `rules:` 配置粘贴。

## sing-box

使用 [hghub.json](hghub.json)，源规则集版本为 2，适用于 sing-box 1.10 及以上。将目录放在配置目录中，合并到现有 `route`，并把 `proxy` 替换成实际出站标签，放在兜底规则之前。

```json
{
  "route": {
    "rule_set": [
      {
        "type": "local",
        "tag": "hghub",
        "format": "source",
        "path": "./rules/hghub.json"
      }
    ],
    "rules": [
      {
        "rule_set": ["hghub"],
        "action": "route",
        "outbound": "proxy"
      }
    ]
  }
}
```

以上路由动作写法适用于 sing-box 1.11 及以上。1.10 使用相同源规则集时，删除路由项中的 `"action": "route"`。

需要二进制规则集时可使用已编译的 [hghub.srs](hghub.srs)，将配置的 `format` 改为 `binary`、`path` 改为 `./rules/hghub.srs`。修改 JSON 后，在仓库的 `docs/` 目录执行以下命令重新编译规则。

```sh
sing-box rule-set compile --output rules/hghub.srs rules/hghub.json
```

## IP/CIDR 与本地协议

`198.18.0.0/15` 是应用为兼容代理而允许的 FakeIP 地址池，不是上游服务专用网段。不能用它替代域名规则，也不要把共享 CDN 的 DNS 解析结果当作固定专用 CIDR。

`hg://localhost`、`hg.localhost`、`ipc.localhost`、`tauri.localhost` 是 WebView 内部协议。`localhost:1420` 是开发服务器，`127.0.0.1:7897` 是代理配置示例。它们均未加入远端代理规则。安全测试中的内网地址、示例域名，以及依赖下载、配置 schema、文档链接也未纳入。

如果代理日志只显示 IP，请先核对域名嗅探、FakeIP 映射恢复或应用使用系统 HTTP 代理的配置；无法恢复域名时，这份域名规则可能无法匹配。

格式参考：[Mihomo 规则集合](https://wiki.metacubex.one/config/rule-providers/)、[sing-box 源规则集](https://sing-box.sagernet.org/configuration/rule-set/source-format/)、[sing-box 路由迁移说明](https://sing-box.sagernet.org/migration/)。

## 历史验证

原清单曾使用 Mihomo v1.19.32 的 `-t` 和 sing-box v1.14.3 的 `check` 检查导入配置，确认 `.list` 与 `.json` 的 8 条目标一致，并对 sing-box 源规则及编译后的 `.srs` 完成 42 项正反匹配检查。

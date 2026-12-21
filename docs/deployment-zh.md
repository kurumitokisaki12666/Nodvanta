# 部署、升级与备份（1.1.1）

升级前请阅读 [0.9.0 密钥备份、TOTP 与配置](status-0.9.0.md) · [三网城市群验证表、20 包滚动口径与路线降级说明](sanwang-clusters.md) · [v1.1.1 UI 参考站借鉴对照表](ui-references-v1.1.1.md)。

当前版本 `1.1.1` 已包含：内嵌前端单二进制、GitHub Actions CI（含容器健康检查）与 linux `amd64`/`arm64` musl 静态二进制 Release、一键安装脚本、账号安全（改密/会话吊销/审计日志/CLI 重置密码/反代真实 IP 提取）、在线 JSON/YAML 导出导入、全量指标与分级降采样图表、19 套 `≤150km` 近城跨城三网城市群套餐与双栈（IPv4/IPv6）原生 ICMP/ICMPv6/TCP 探测、卡片内三网 1 小时真实 Sparkline、按节点回程追踪与 9 项 IP 解锁、内置 6 张原创 1920×1080 高清壁纸图库（默认不启用）与 `wallpapers/` 本地目录自动扫描、本周期流量矫正与配额预测、剩余价值与资产账本、离线防抖/出口 IP 变更告警与维护窗口抑制、HTTP/TCP/Ping/DNS/SSL 服务检测（含 IPv4/IPv6 SSRF 防护与 CSV 导出）。

## 公开状态页与隐私边界（`/status`）

- 公开状态页可在后台 **服务检测** 页面一键开关（默认开启），仅展示勾选「公开」的节点与服务检测；未公开节点在 `/api/v1/public/status` 与 `/api/v1/public/nodes/{id}/sparkline` 中均不可见（趋势接口返回 `404`）。
- 公开接口**永不暴露** IP、hostname、备注、价格与令牌；系统/架构（`public_show_os`）、服务商（`public_show_provider`）、到期倒计时（`public_show_expiry`）支持管理员独立开关。

## 磁盘统计口径说明

- Linux/Unix 下 Agent 通过 `statvfs(2)` 计算 `total = f_blocks * f_frsize`、`used = (f_blocks - f_bfree) * f_frsize`（与 `df -B1` 一致，不把 ext4 5% root 保留块计入已用）。
- 对 `/dev/*` 符号链接做规范化去重，并排除 `tmpfs`、`overlay`、`squashfs`、`fuse.*`、`nfs*`、`cifs`、`/dev/loop*`、`/boot`、`/boot/*`、`/snap/*`、`/var/lib/docker/*` 等虚拟/重复挂载点。

## 一键安装（Linux systemd）

安装脚本会自动识别 `amd64`/`arm64` 架构、从 GitHub Releases 下载对应静态二进制与 `SHA256SUMS.txt`、校验哈希、创建 `nodvanta` 系统用户、写入 `/etc/nodvanta/*.env`（0600 权限）并配置受限 systemd 服务：

### 服务端（Server）

```sh
curl -fsSL https://raw.githubusercontent.com/kurumitokisaki12666/Nodvanta/main/scripts/install-server.sh | \
  sudo env NODVANTA_ADMIN_PASSWORD='replace-with-a-unique-password' sh
```

### 客户端（Agent）

在面板添加节点后直接复制页面给出的生产安装命令（不要使用 `cargo run`）：

```sh
curl -fsSL https://raw.githubusercontent.com/kurumitokisaki12666/Nodvanta/main/scripts/install-agent.sh | \
  sudo env NODVANTA_SERVER='https://monitor.example.org' \
           NODVANTA_NODE_ID='my-vps-01' \
           NODVANTA_NODE_TOKEN='paste-the-node-token' sh
```

### 已有 Agent 升级开启三网 ICMP 权限（`CAP_NET_RAW`）

`v0.8.1+` 默认使用原生 ICMP Echo 探测三网（不依赖系统 `ping` 命令，仍以非 root 专用用户 `nodvanta` 运行）。新装脚本已自动写入 `CAP_NET_RAW`；**已有节点升级后**执行以下命令补齐权限并重启：

```sh
sudo mkdir -p /etc/systemd/system/nodvanta-agent.service.d
printf '[Service]\nAmbientCapabilities=CAP_NET_RAW\nCapabilityBoundingSet=CAP_NET_RAW\n' | \
  sudo tee /etc/systemd/system/nodvanta-agent.service.d/icmp.conf
sudo systemctl daemon-reload && sudo systemctl restart nodvanta-agent
```

若以 Docker 容器运行 Agent，启动参数需加 `--cap-add NET_RAW`。若未授予 `CAP_NET_RAW`，Agent 启动日志会明确提示权限不足，状态页显示「—」且后台标注不可用原因，不会误报 100% 丢包。默认三网目标变更前必须同时验证 **单网 ASN 归属** 与 **境外节点 ICMP 可达性**。

## 管理员密码重置（无邮件找回）

Nodvanta **不提供邮件找回密码**，界面也不保留假找回入口。如忘记管理员密码，在服务端宿主机上停止服务后执行 CLI 重置命令（会同时吊销全部活跃会话并写入审计日志）：

```sh
sudo systemctl stop nodvanta-server
sudo -u nodvanta env DATABASE_URL='sqlite:///var/lib/nodvanta/nodvanta.db?mode=rwc' \
  NODVANTA_ADMIN_PASSWORD='new-strong-password-12-plus' \
  /usr/local/bin/nodvanta-server --reset-admin-password
sudo systemctl start nodvanta-server
```

Docker 环境可执行：

```sh
docker compose run --rm -e NODVANTA_ADMIN_PASSWORD='new-strong-password-12-plus' server --reset-admin-password
```

## 在线导出 / 导入

在面板 **Backup** 页面可在线导出或导入 JSON 配置包（包含节点列表、元数据与面板配置）：
- **绝不导出明文令牌、密码哈希或会话**；
- 导入到新实例后，新建节点默认无有效令牌（`token_hash = NULL`），页面会列出需轮换令牌的节点，轮换后重新配置 Agent 即可上线。

## 从源码构建单文件

要求 Rust stable、Node.js 24、npm 以及平台 C/C++ 编译工具链。必须先构建前端；缺少 `web/dist/index.html` 时 Rust 构建会明确失败。修改前端后需重新构建 Web 和 Rust，运行时不读取磁盘上的前端目录。

```sh
(cd web && npm ci && npm run build)
cargo build --locked --release -p nodvanta-server -p nodvanta-agent
```

`target/release/nodvanta-server` 内含前端。可单独复制到运行目录；运行时数据仍需持久化，SQLite 不在二进制内。Agent 是独立程序，不能用容器中的 agent 代替宿主机指标采集。

## Linux systemd（手工安装，未在 Linux 实测）

1. 将为目标架构构建的 server 安装到 `/usr/local/bin/nodvanta-server`，权限 0755；确认 GPL 许可证和对应源码随分发可获取。
2. 创建不可登录的系统用户和组 `nodvanta`；创建 `/etc/nodvanta`，权限 0700。
3. 将 `deploy/server.env.example` 复制为 `/etc/nodvanta/server.env`，root 所有、0600，添加首次管理员密码。不要将真实环境文件提交 Git。
4. 将 `deploy/nodvanta-server.service` 安装至 `/etc/systemd/system/`；执行 `systemctl daemon-reload`、`systemctl enable --now nodvanta-server`。StateDirectory 自动创建持久化目录。
5. 仅回环 + SSH 隧道用法可将 secure cookie 设为 false；加 HTTPS 反代后改为 true 并重启。首次启动成功后删除环境文件内的初始密码并重启；改变该环境变量不会更改已有管理员密码。
6. `journalctl -u nodvanta-server` 查看启动错误。健康检查：`curl --fail http://127.0.0.1:8080/api/health`。

## TLS 与反向代理

默认监听 loopback。正式访问必须使用可信 HTTPS 反代，将同一域名的所有请求转发到 `127.0.0.1:8080`，并启用 `NODVANTA_SECURE_COOKIE=true`。不要公开裸 HTTP 端口。Secure Cookie 在 HTTP 页面不会发送，因此容器示例不能通过裸 HTTP 完成登录。

例如 Caddy 双栈（IPv4 + IPv6）反代配置（Caddy 默认监听 `0.0.0.0` 与 `[::]`，域名需同时配置 A 与 AAAA 记录）：

```caddyfile
monitor.example.org {
    reverse_proxy 127.0.0.1:8080 {
        header_up X-Real-IP {remote_host}
        header_up X-Forwarded-For {remote_host}
    }
}
```

Nginx 双栈反代示例：

```nginx
server {
    listen 80;
    listen [::]:80;
    server_name monitor.example.org;
    return 301 https://$host$request_uri;
}

server {
    listen 443 ssl http2;
    listen [::]:443 ssl http2;
    server_name monitor.example.org;

    ssl_certificate     /etc/letsencrypt/live/monitor.example.org/fullchain.pem;
    ssl_certificate_key /etc/letsencrypt/live/monitor.example.org/privkey.pem;

    location / {
        proxy_pass http://127.0.0.1:8080;
        proxy_set_header Host $host;
        proxy_set_header X-Real-IP $remote_addr;
        proxy_set_header X-Forwarded-For $proxy_add_x_forwarded_for;
        proxy_set_header X-Forwarded-Proto $scheme;
    }
}
```

### 面板双栈直听与 IPv6-only 节点接入

1. **面板监听**：默认仍为 `NODVANTA_BIND=127.0.0.1:8080`（推荐由 Nginx/Caddy 双栈反代）；如需服务端直接双栈监听，可设 `NODVANTA_BIND=[::]:8080`（服务端已启用 `IPV6_V6ONLY=false` 双栈绑定，非回环地址须同时配置 `NODVANTA_SECURE_COOKIE=true` 与前端 TLS）。
2. **纯 IPv6 节点安装**：由于 `github.com` 尚未提供原生 IPv6 AAAA，纯 IPv6 小鸡在运行一键安装脚本时可配合 `NODVANTA_GITHUB_PROXY`（支持 IPv6 的 GitHub 镜像）或使用面板域名（带 AAAA 记录）及带方括号的 IPv6 地址（如 `https://[2001:db8::1]:8443`）：

```sh
curl -fsSLg https://your-ipv6-gh-proxy.example/https://raw.githubusercontent.com/kurumitokisaki12666/Nodvanta/main/scripts/install-agent.sh | \
  sudo env NODVANTA_GITHUB_PROXY='https://your-ipv6-gh-proxy.example' \
           NODVANTA_SERVER='https://monitor.example.org' \
           NODVANTA_NODE_ID='v6-only-vps' \
           NODVANTA_NODE_TOKEN='paste-the-node-token' sh
```

3. **IPv6 三网默认探测目标**（均经 RIPEstat BGP ASN 与实时 ICMPv6 双重验证，无 Anycast 冒充）：
   - 电信 IPv6：`240e:1f:1::1`（`AS58543 CHINATELECOM-Guangdong-IDC`，广东）
   - 联通 IPv6：`2408:8663::2`（`AS4837 CHINA169-Backbone`，重庆）
   - 移动 IPv6：`2409:8088::a`（`AS24445 CMNET-V4henan-AS-AP`，河南）
   - 无 IPv6 连通性的节点自动将 IPv6 三网显示为 `—`（不会误报 100% 丢包）；纯 IPv6 节点同理将 IPv4 三网显示为 `—`。

当前限流按 socket peer IP，不信任转发头；反代后所有用户可能共用登录/请求限流桶，应在反代层额外限流。不要通过任意客户端头伪造来源。

## Docker Compose（已提供配置，容器运行未实测）

在仓库目录首次启动前设置 `NODVANTA_ADMIN_PASSWORD` 环境变量，再执行 `docker compose up -d --build`。Compose 从当前 shell 或项目 `.env` 文件插值；`.env` 必须加入本机忽略且权限收紧，绝不能提交。首次初始化成功后可取消该 shell 环境变量再重建容器，已初始化账户不需要该变量。默认启用 Secure Cookie；须在容器前提供可信 HTTPS 反代。仅在本机 loopback 测试且尚无 HTTPS 反代时，可临时设置 `NODVANTA_SECURE_COOKIE=false`，然后登录 `http://127.0.0.1:8080`；不得用于公网明文 HTTP。不要把 Docker bind 改成公网地址。

示例以 UID/GID 10001、只读根文件系统运行；命名卷挂载 `/data`，保存 SQLite 和所有 sidecar。只发布主机 `127.0.0.1:8080`，需要主机 HTTPS 反代。不要直接把端口改为公网暴露。`docker compose ps` 查看 health；`docker compose logs server` 查看日志。不要执行 `down -v`，它会删除数据卷。

## 升级、回滚与备份恢复

- 升级前停止服务并备份**整个数据目录**（包括 SQLite WAL/SHM sidecar），保留旧二进制/镜像、对应源码版本和环境配置，备份文件设为 0600。
- systemd：`systemctl stop nodvanta-server`，复制 `/var/lib/nodvanta/` 到受限备份目录；安装新二进制后启动并检查健康、登录、节点上报。
- Compose：`docker compose stop server` 后，用离线卷备份工具归档 `nodvanta-data` 实际卷（先通过 `docker volume ls` 确认项目名前缀），再部署新镜像；不要在运行中直接复制单个 DB 文件。
- 服务启动会自动执行 SQLx migration。迁移后旧二进制不保证兼容；回滚必须停止服务，恢复完整的升级前数据目录和旧二进制/镜像，保持所有者/权限一致。
- 恢复后先在隔离目录或独立卷启动，确认健康、登录和节点列表，再切换流量。恢复备份也会恢复旧会话和旧节点 token 状态，应按需要主动轮换节点 token。
- 数据库含管理员密码哈希、会话信息和节点数据，按敏感数据保护。此处是离线文件备份方案，不是应用级在线导入导出实现。

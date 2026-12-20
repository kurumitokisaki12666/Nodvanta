# 部署、升级与备份（0.0.3 / P0.2）

当前仍是早期版本。Windows 单文件验证不代表 Linux、容器或 128MB VPS 验收；请先在隔离环境测试。安装脚本、CI/Release、数据库在线导入导出仍未完成。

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

例如 Caddy 配置（域名必须替换为自己的真实域名，并配置 DNS）：

```caddyfile
monitor.example.org {
    reverse_proxy 127.0.0.1:8080
}
```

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

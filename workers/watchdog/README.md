# 可选的 Cloudflare Worker

独立于面板运行。每五分钟检查一次公开状态 API。无法访问、响应异常或存在 offline 节点时发送一次计数通知。持续故障会重复提醒。不会转发节点标识、地址或指标。Worker 运行时仍需访问公开 API。

在本目录执行以下命令，按提示填写值。生产环境使用 HTTPS。STATUS_URL 是完整的 https://你的域名/api/v1/public/status 路径。WEBHOOK_URL 接收 JSON 对象，字段为 text。也可以仅配置 Telegram 的两项参数。

```sh
npx wrangler login
npx wrangler secret put STATUS_URL
npx wrangler secret put WEBHOOK_URL
npx wrangler secret put TG_TOKEN
npx wrangler secret put TG_CHAT_ID
npx wrangler deploy
```

本地验证可使用临时 HTTP 服务，令 /status 返回 503，/hook 记录 POST 并返回 200。启动后在另一个终端触发。

```sh
npx wrangler dev --local --test-scheduled --port 18787 --var STATUS_URL:http://127.0.0.1:18788/status --var WEBHOOK_URL:http://127.0.0.1:18788/hook
curl http://127.0.0.1:18787/cdn-cgi/handler/scheduled
```

[Cloudflare Scheduled handler](https://developers.cloudflare.com/workers/runtime-apis/handlers/scheduled/)

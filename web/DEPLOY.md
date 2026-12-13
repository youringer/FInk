# 枫墨官网部署（Cloudflare）

域名：**`fink.148368.xyz`**，托管在 Cloudflare。**已部署上线**（2026-12-13）：
- 官网：https://fink.148368.xyz/
- 源码仓库：https://github.com/youringer/FInk
- Pages 项目：`fink-site`（HTTP 200 已验证）
- 镜像 Worker：`fink-mirror`（https://fink-mirror.blackfufuya.workers.dev）
- Worker 路由：`fink.148368.xyz/mirror/*` → `fink-mirror`
- Account ID：`377ce53231952fe904645fa83d7e8182`，Zone ID：`8bd453b598afc09b6a6927917a9a97ec`

站点文件在 `web/`：
- `index.html` — 首页
- `download.html` — 下载页（自动检测加速源）
- `docs/*.html` — 文档站
- `assets/style.css` — 共享样式
- `worker.js` — GitHub Release 镜像代理（供 fink-cdn 加速源）

## 方式一：Cloudflare Pages（推荐）

等用户提供 Cloudflare API Token 后，用 wrangler 部署：

```bash
# 设置 token（用户提供）
export CLOUDFLARE_API_TOKEN=<token>

# 部署（首次会创建项目）
cd E:/FInk
npx wrangler pages deploy web --project-name=fink-site --branch=main
```

部署后在 Cloudflare Dashboard → Pages → 项目 → Custom domains 添加 `fink.148368.xyz`。
或用 API 绑定域名（见下方）。

## 方式二：Cloudflare Workers（镜像代理）

`worker.js` 负责 `/mirror/*` 的 GitHub Release 代理，让 `https://fink.148368.xyz/mirror/<github-url>` 成为可用加速源：

```bash
export CLOUDFLARE_API_TOKEN=<token>
npx wrangler deploy web/worker.js --name fink-mirror
```

然后在 Pages 项目的路由里把 `fink.148368.xyz/mirror/*` 绑定到该 Worker，
或在 DNS 层用 Worker Routes。

## 用 API 绑定自定义域名（拿到 token 后执行）

```bash
# 查询 zone id
curl -s -H "Authorization: Bearer $CF_TOKEN" \
  "https://api.cloudflare.com/client/v4/zones?name=148368.xyz"

# Pages 项目绑定域名
curl -s -X POST -H "Authorization: Bearer $CF_TOKEN" \
  -H "Content-Type: application/json" \
  "https://api.cloudflare.com/client/v4/projects/fink-site/domains" \
  -d '{"name":"fink.148368.xyz"}'
```

具体 ID 与 account id 等用户提供 token 后动态获取，不写死在仓库。

## 加速源一致性

下载页 JS 的 `MIRRORS` 与 Rust `fink-updater` 的 `default_mirrors()` 保持一致：
1. fink-cdn（本站 /mirror/）
2. v4.gh-proxy.org
3. gh-proxy.org
4. GitHub 直连

新增或调整线路时，两处都要同步。

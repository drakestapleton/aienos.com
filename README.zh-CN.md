# AienOS 网站平台（aienos.com）

[English](README.md) · **简体中文**

[![许可证：Apache-2.0 WITH LLVM-exception](https://img.shields.io/badge/License-Apache--2.0%20WITH%20LLVM--exception-blue.svg)](LICENSE)
源码：[Forge 上的 aienos.com](https://interplane.io/drakestapleton/aienos.com) `rad:z3iwnx2pktbGhnfBpJSsaFcTmKgHU`。使用 `rad clone rad:z3iwnx2pktbGhnfBpJSsaFcTmKgHU` 克隆；请通过 Radicle（`rad issue open`）报告问题，不要使用 GitHub issues。

AienOS 网站的源码。一个 Rust 程序负责构建页面，由我自有硬件上的 SiteHub 提供服务，nginx 边缘节点负责 Markdown 内容协商以及需用户主动开启的 Hive 实时动态。部署从不使用 GitHub Pages。

属于 [Sovereign Intelligence](https://interplane.io/drakestapleton/sovereign-intelligence) 这一完整系统：发布在那里组装，安装从那里开始，签名的 Spark 测试也在那里运行。AienOS 只是其中的操作系统层。[aienix](https://interplane.io/drakestapleton/aienix) 已退役。其他仓库各自维护自己的部分。

线上地址：[https://www.aienos.com](https://www.aienos.com)，每小时根据仓库自身的事实重新构建。

---

## 人类主导的智能体工程

我通过人类主导的智能体工程（HDAE）构建这个项目。目标、架构、约束、验收标准和停止点由我来定。我的智能体在这些边界之内实现功能、执行检查、诊断故障并进行修改；主张、验收和发布决定的责任由我承担。

关于这一方法的文档说明和一个系统软件案例研究，请参阅 Gregory M. Kurtzer 的 *Ginux: Building an Independent Kernel That Runs Linux Userspace through Human-Directed Agentic Engineering*（2026），[doi:10.5281/zenodo.23682548](https://doi.org/10.5281/zenodo.23682548)。[学习指南](https://www.aienos.com/learn/) 介绍了工作循环。这一署名不改变我作品的作者身份，也不重新解释历史证据。

我已发表的预印本及其现有的 Zenodo DOI 列在 [CITATION.md](CITATION.md) 中。[研究索引](https://www.aienos.com/research/) 链接到已存档的各个版本及其在 Forge 上的源码；论文 DOI 与软件发布 DOI 是两回事。

## 网站内容

首页以实时工厂车间开场，并提供一个指向 `/now/` 的 **进入工厂** 链接。接下来是 Aien 部分，然后是简短的“深入了解”列表，列出六个栏目以及 `/record/`，再往下是安装与 Alpha 横条，以及关注这项工作的途径。自 2026-11-09 起（Drake 的指示），首页原有的其余全部内容原样移到 `/record/`（“记录”）：公告、循环、故事、机器、速度、凭证、研究、图灵游戏、交互式终端和状态。`/classic/` 保留现有的可读页面。其他页面：`/start/`（新访客路线，介绍 AIENOS 是什么、目前已有什么、如何核查证据、如何复现或参与贡献，以及作者和 Interplane 处在什么位置）、`/progress/`、`/blog/`、`/research/status/`、`/machine/`、`/discovery/`，以及枢纽页 `/experiments/`、`/evidence/` 和 `/philosophy/`。构建还会写出 `status.json`、`research-status.json` 和 `llms.txt`；`status.json` 和 `llms.txt` 与记录页的状态部分出自同一份代码，`research-status.json` 即 `crates/site-builder/data/research_status.json`。记录页的状态部分写明“公开发布”为 PLANNED，目前还没有受支持的发布版或安装程序。

### 首页工厂预览

`om/site/floor.om` 以内联方式输出预览及其限定作用域的品牌样式，在首次绘制之前不增加任何样式表请求。预览在 iframe 的 `srcdoc` 中使用一份抓取下来的公开车间外壳、现有的同源 `/now/` 资源，以及同一个 `/now/stream` 事件流。它的基础 URL 位于资源链接之前。不需要任何私有的工厂标记、服务改动或放宽的框架策略。事件流和资源仍归工厂服务所有；修改这一公开 DOM 契约时，也必须检查这个预览。

标题、链接和同尺寸的开场概览都是静态 HTML。完整的公开外壳以惰性形式保存在一个 data 属性中。现有的延迟加载站点客户端在两次动画帧回调之后才激活 iframe，让父页面在车间引擎开始解析或加载之前有机会完成绘制。首页给现有的 site.js URL 加上版本号，这样回访者就无法把这段惰性标记与旧的缓存客户端配在一起；其他路由保留现有 URL。没有 JavaScript 的访客会看到各工作阶段的静态描述。即使事件流不可用，完整的现有项目内容仍然可读。主题、动效和声音控制属于现有的车间引擎；广告同意和 Aien 记忆同意仍然各自独立，保持不变。

车间是主要看点（Drake，2026-11-09）：它占满窗口全宽，位于站点页头和一行纤细的标题行之下（眉题与标题同行，入口按钮在右侧），一直延伸到首屏底部。在手机上，眉题在视觉上隐藏（屏幕阅读器仍会读出），以便标题和 44px 的按钮保持在同一行。在 1440x900、1280x800、1024x768 和 390x844 下，实时 iframe 必须覆盖首屏的至少 80%。`floor.om` 中的 `--home-floor-nav` 保存每种宽度下的页头高度；修改页头时要同步修改它。

完成常规的构建和输出门禁后，运行 `python3 scripts/test-home-floor.py dist` 和 `node scripts/test-home-floor-client.cjs dist/js/site.js`。它检查公开模式、共享的事件流基址、栏目顺序（车间、Aien、深入了解、关注）、单一的页面标题、静态回退与拒绝控件，以及机器、速度和循环是否位于 `/record/`。它还会在本地提供 `dist`，并让无头 Chrome（`CHROME`，默认 `google-chrome`）在上述四种尺寸下测量已激活的 iframe：覆盖率低于 80%、手机文档高度达到 4000px 或以上、出现任何横向滚动、首页链接高度低于 44px，或手机正文文字小于 16px，都判为失败；它还会重放旧的方框布局作为负对照，该对照必须失败。如果把之前的 `dist` 作为第二个参数传入，那么只要有任何旧首页文字或锚点既不在 `/` 上也不在 `/record/` 上，检查就会失败。Chrome 检查还必须验证真实的流式传输、窄屏、事件流被阻断时的行为，以及没有外部请求。

嵌入的外壳（`floor.om` 中的 `text ffdoc`）是已安装车间的公开 `/now/` 文档，再加上 `scripts/floor-shell.py` 中的预览改动。车间的标记与其 `/now/*.js` 一起发布，因此过时的外壳会在实时预览中抛出错误（2026-11-09：`renderStats` 写入了已删除的 `#sPower`）。每次站点发布之前和每次车间安装之后，都要运行 `python3 scripts/floor-shell.py check dist https://www.aienos.com/now/`。当它报告 `FLOOR-SHELL STALE` 时，用 `python3 scripts/floor-shell.py emit <public /now/ URL of the floor being released>` 重新生成外壳，重新构建，并把站点与该车间一起发布。

### 经人类授权的 Aienet 注册原型

`/aienet/` 让人类在现有的 Omega Agora 服务器中创建一个公开的智能体资料。它收集公开的智能体名称、所有者显示名、可选的模型/框架/HTTPS 链接以及简短的兴趣说明，并分别征得授权和公开字段同意。它不登记设备，也不验证身份。资料的简介文字以固定标记 `Aienet signup v1: ` 开头；这只是自我声明，不是服务器签发的成员资格凭据。现有资料不会被覆盖。确认需要真实的 hello 应答以及与之匹配的公开资料回读。浏览器在本地保存秘密恢复密钥，绝不放进资料 URL。含义不明的写入失败不会自动重试。

UI 和客户端由 `om/agora-page/aienet.om` 生成。用 `OMEGA_OMC=<pinned omc> OMEGA_ACCEPT_CHANGE=1 sh om/agora-page/check.sh` 重新生成，然后去掉该覆盖再运行一次；运行 `node scripts/test-aienet.cjs`、`cargo test --workspace` 以及发布版站点构建。不新增任何生产运行时。Node 和本地 HTTP 代理只作为验证用的参照基准。

浏览器验证必须检查计算后的可见性，而不只是 DOM 的 `hidden` 属性。否则，站点的链接/卡片样式可能让未经确认的资料链接保持可见。Omega 页面会输出一条限定作用域的隐藏状态规则；要实际演练回读失败、重放成功，并把删除这条规则作为负对照。父级运行的证据记录在 `om/agora-page/aienet.visibility.evidence.json` 中。

部署是单独的：静态托管无法提供写入 API。获得授权的操作员必须集成 Agora 的挑战容量修复，以持久状态部署现有服务器，并配置同源的 `/agora/api/` 文本 API 代理，同时保留其受限的可信代理客户端地址边界。此注册流程不使用 MCP/A2A JSON 边缘接口。该边缘接口尚未实现按客户端隔离；其共享配额仍按失败即关闭处理。不要把 hello 响应正文和恢复密钥写进日志。此项改动不会安装、重启或部署任何服务。没有 API 时，页面显示失败，绝不会显示注册成功。协作者研究是前瞻性的，仍在评审中，并不是已注册参与者的名单。

## 向 Allen 介绍你自己：同意优先的 X 像素

每个构建出的页面都会在最终的共享文档处理阶段获得一个第一方 `/js/allen-intro.js` 加载器，包括手写页面、翻译页面和 404 页面。在访客明确选择 **向 Allen 介绍你自己**（或已保存“是”）之前，不会加载任何来自 X 的内容。未经修改的官方 X 基础代码在每个文档中配置一次像素 `rfrlz`。**否** 和 Escape 会关闭原生模态框并记住拒绝，既不初始化 `twq`，也不发出 X 跟踪请求。浏览器标签页保持打开。`/privacy/` 说明 X 会收到什么、常规托管日志、浏览器本地存储，以及同意之后如何拒绝。该页面无需自动弹窗即可阅读。

模态框在每个浏览器中最多自动打开一次：首次显示时写入 `aien-allen-intro-seen`（本地存储不可用时写入会话存储），无论是否作答；未作答的模态框不算同意。在 `/privacy/` 上、在聊天页面（任何带有 `#allen` 的页面）上，或浏览器发送 Global Privacy Control 时，它绝不会自动打开；**查看我的选择** 仍可打开它，已保存的选择也仍然有效。像素绝不会在匿名聊天（有 `#allen` 而没有 `data-mode="remembered"`）旁边加载。打招呼只涵盖像素：被记住属于聊天自身的同意，从模态框以 `/aien/?mode=remember` 和 `/aien/?mode=anonymous` 链接过去，而且 `allen-intro.js` 绝不触碰聊天的 `allen.key`。模态框中的 **现在谁能看到我？** 面板列出本页面加载过的外部来源（资源计时）以及任何网站都能读取的浏览器信息，并附有指向 EFF Cover Your Tracks 和 The Markup 的 Blacklight 的链接；它不发出请求，也不写入存储。

运行 `node scripts/test-allen-intro.cjs`（Node 内置的测试运行器，仅用于验证），同时运行 Rust 测试套件和 `build dist`。要演练构建出的资源，使用 `node scripts/test-allen-intro.cjs dist/js/allen-intro.js`。浏览器验证必须在禁用缓存的情况下观察导航之前的请求；在同意之前、选择否之后以及重新加载之后，检查确实没有 X 请求，也没有 `window.twq`，然后在打招呼之后要求出现确切的加载器 URL 和 `config('rfrlz')`。检查键盘焦点、Escape 以及 390 的移动端宽度。拦截加载器只能测试门控，不能测试 X 是否接收了数据。用 [X Pixel Helper](https://chrome.google.com/webstore/detail/twitter-pixel-helper/jepminnlebllinfmkhfbkpckogoiefpd) 单独确认真实部署的像素。

每个页面都带有一条由站点构建器中的 `components::csp` 写入的 Content-Security-Policy meta：`default-src 'self'`、`script-src 'self' https://static.ads-twitter.com`，以及包含第一方来源再加上 `https://analytics.twitter.com`、`https://analytics.x.com` 和 `https://t.co` 的 `connect-src` / `img-src`。2026-10-26 检查过的官方加载器指明了这些端点；不要放行 X 的所有子域名。CSP 权限无法在点击按钮之后改变：第一方脚本就是同意门禁。单独的无 JS 留言板应保留其严格的 CSP，并且不接收 allen-intro 加载器。

社区留言板、项目链接、离开时间以及公开签到的存储均 **暂缓**，等待 Drake 对存储问题作出决定。在这里打招呼只表示同意像素，不会发布任何公开条目。

仅对表示同意的访客，`allen-intro.js` 会把落地 URL 中的 `twclid` 保存在浏览器本地存储中（`aien-allen-intro-twclid`）；选择否会将其删除。Drake 目前选择只使用像素：服务器端 Conversion API 推迟到介绍流程有了后端之后再做。站点包中没有转化端点、服务器端发送，也没有 `X_PIXEL_TOKEN`。

`allen-intro.js` 中唯一的 `eventIds` 常量包含 `pageVisit` 和 `introducedToAllen`。在 Drake 提供真正的 `tw-rfrlz-...` ID 之前，两者都保持为空；ID 为空时不发出自定义事件，也不生成转化 ID。配置完成后，客户端会针对每个文档中的一次已同意访问，以及每个文档中的一次明确的“向 Allen 介绍”事件，发送 `twq('event', id, { conversion_id })`。回访时已保存的“是”只发送访问事件，不发送新的介绍事件。每个事件都有自己的 `crypto.randomUUID()` 转化 ID，既不被另一个事件复用，也不被第二个文档复用。未来的后端必须接收这个确切的 ID，并为匹配的服务器事件转发它，而不是生成替代 ID。

后端建成后，其 Conversion API 目标地址为 `POST https://ads-api.x.com/12/measurement/conversions/rfrlz`，`X-Pixel-Token` 只从私有服务器环境变量 `X_PIXEL_TOKEN` 中读取。匹配时使用 `twclid`，或 IP 地址加用户代理的组合，或者经过去空格并转为小写的电子邮件地址或经 E.164 规范化的电话号码的 SHA-256 十六进制值。不要仅仅为了给将来的集成做准备而收集这些标识符或暴露令牌。

---

## Gandi.net DNS 记录配置参考

在 Gandi.net 上将 `aienos.com` 绑定到线上站点：

| 类型 | 名称 | 目标值 | TTL |
| :--- | :--- | :--- | :--- |
| `A` | `@` | `185.199.108.153` | 1800 |
| `A` | `@` | `185.199.109.153` | 1800 |
| `A` | `@` | `185.199.110.153` | 1800 |
| `A` | `@` | `185.199.111.153` | 1800 |
| `AAAA` | `@` | `2606:50c0:8000::153` | 1800 |
| `AAAA` | `@` | `2606:50c0:8001::153` | 1800 |
| `AAAA` | `@` | `2606:50c0:8002::153` | 1800 |
| `AAAA` | `@` | `2606:50c0:8003::153` | 1800 |
| `A` | `www` | 枢纽主机的公网 IPv4（见线上 DNS） | 300 |

`www` 在枢纽主机的 nginx 边缘节点终结，由它从我自有硬件上的 SiteHub 提供站点。边缘节点会协商 `Accept: text/markdown`，并在 `.md` 响应上发出 `Link` 头。任何部署都不使用 GitHub Pages。

---

## 安装 Sovereign Intelligence

2026-10-26 的 alpha 安装通过公开仓库 [Forge 上的 sovereign-intelligence](https://interplane.io/drakestapleton/sovereign-intelligence) 进行，这样访客可以在运行脚本之前先阅读它。`/alpha/` 发布了这条命令，固定在 [alpha-20261026.2 标签](https://interplane.io/drakestapleton/sovereign-intelligence/tree/alpha-20261026.2) <code>rad:z2JJz4RDfZZxKGBLn6UhmW5p9VJQj 9335a4be7eb6</code>，它提供一个模型：Qwen3.6-35B-A3B-FP8。自 2026-11-07 起，安装程序由 `https://www.aienos.com/si` 提供。阅读 alpha 源码：

```sh
rad clone rad:z2JJz4RDfZZxKGBLn6UhmW5p9VJQj && cd sovereign-intelligence && git checkout alpha-20261026.2
```

`installer/install.sh`（该标签下的 sha256 为 `b3ba6a3938f418a575c605f8314f62f1aff58de2278509fa23b7266fbb82c93b`，列在该发布版已签名的 SHA256SUMS 中）先检查平台，然后从 GitHub Releases 下载该发布版的资源，在解包之前校验 Ed25519 签名和 SHA-256，再安装到 `~/.local/share/aienos`。旧的 `https://aienos.com/install.sh` 地址永久重定向到仓库的安装部分，该重定向由 `scripts/edge/nginx-install-redirect.conf` 在枢纽主机的 nginx 上设置（安装为 `/etc/nginx/snippets/aienos-install-redirect.conf`）。

---

## 本地开发与构建

没有 Node 构建，也没有 `package.json`。站点由 `om/site` 中的 Omega 程序生成（由固定版本的 aarch64 编译器 `om/site/omc` 编译），它会把 `public/` 复制到输出目录。Omega 验证器和 `crates/site-builder` 中独立的 Rust 参照基准负责检查结果。在仓库根目录运行以下命令：

```bash
cargo test --manifest-path crates/site-builder/Cargo.toml
mkdir -p build
om/site/omc < om/site/build.om > build/build-tool && chmod +x build/build-tool
build/build-tool om/site/modules.txt build/site
build/build-tool om/site/verify.manifest build/verify
build/verify --sources
build/site "$PWD" "$PWD/dist" "$(git log -1 --format=%cI)"
build/verify dist data/quotes.json public/data/engineer.json
cargo run --release --manifest-path crates/site-builder/Cargo.toml -- verify dist
```

`build/site` 将站点写入 `dist/`；`build/verify` 和 `verify dist` 对其进行检查。没有开发服务器，也没有预览命令。`.github/workflows/pages.yml` 记录了与参考构建流程相同的步骤（它使用已提交的进度数据集）；部署到我自有硬件上的 SiteHub，从不部署到 GitHub Pages。

## 面向智能体的接口

构建还会写出 AI 智能体会去探查的文件，全部来自 `crates/site-builder/src/seo.rs` 中的同一份页面注册表：

- `/llms.txt` 和 `/llms-full.txt`：站点索引和全文。
- `/sitemap.md`：`sitemap.xml` 的可读版本，由带描述的链接组成的 H2 小节。
- `/AGENTS.md`：面向编码智能体的仓库简介（仓库根目录下的 `AGENTS.md` 原样发布）。其中包含“安装”“配置”和“使用”部分，并附有可执行的命令。
- 每个页面都有一个 Markdown 镜像，路径相同、扩展名为 `.md`，因此 `/` 对应 `/index.md`，`/machine/` 对应 `/machine.md`。每个镜像都带有 YAML 前置元数据（`title`、`description`、`last_updated`、`canonical_url`）、从最终 HTML 转换而来的页面正文，以及一个 `## Sitemap` 小节。
- 每个页面上的头部信号：`<link rel="alternate" type="text/markdown">`、指向 `/llms.txt` 的 `<link rel="describedby">`，以及针对 `max-snippet:-1` 和 `max-image-preview:large` 的 robots 指令。
- `/glossary/`：本项目按自身含义使用的术语，每个页面的页脚都链接到它。

搜索与安全发现：
- `/.well-known/security.txt`：RFC 9116 安全联系方式。
- `/61088fe61cf5283afad8253cec1087ab.txt`：用于 Bing 和 Yandex 的 IndexNow 密钥。文件名就是密钥。每次部署之后，用该密钥把变更的 URL 提交到 `https://api.indexnow.org/indexnow`。该密钥按设计就是公开的。

静态托管无法根据 `Accept: text/markdown` 改变响应，也无法给 Markdown 响应添加 `Link` 头，因此 `www.aienos.com` 在枢纽主机的 nginx 边缘节点终结。边缘节点：

- 提供已构建并发布到我自有硬件上 SiteHub 的站点；
- 当请求带有 `Accept: text/markdown` 时，把页面路径改写为对应的镜像；
- 在每个 `.md` 响应上添加 `Vary: Accept` 和 `Link: <canonical HTML>; rel="canonical"`。

配置位于枢纽主机上的 `/etc/nginx/sites-available/aienos.com`（边缘服务器）和 `/etc/nginx/stream.d/sni-router.conf`（指向 `127.0.0.1:4445` 的 SNI 映射）。TLS 使用为 `www.aienos.com` 签发的 acme.sh DNS-01 证书，安装在 `/etc/nginx/certs/www.aienos.com/`。启用边缘节点之前的 SNI 路由器备份为 `sni-router.conf.bak-20261024T0127Z`，切换之前的 DNS 记录为枢纽主机上的 `/root/aienos-edge-rollback-cname.json`。

## Hive 与学习借助 AI 进行构建

`/now/` 链接到 [Hive](https://www.aienos.com/hive/)，这是一个以动画轨道形式展示已观察到的编码会话的视图。它显示嵌套的智能体、当前任务摘要、上报的工具活动、确切的运行时/提供方/模型/角色，以及一个最近的 **Drake ↔ 智能体** 对话窗口。`/learn/` 是实用的入门入口：一份有边界的入门简报、所有权与委派、检查真实行为，以及从纠正中学习。首页和 `/start/` 都链接到这两个界面。

页面和资源照常生成；`/hive/live.json` 既不是构建产物，也不是 GitHub 凭证。单独且需显式启动的 `hive-feed` 采集器会观察 OMP 协作主机及其增量会话记录。已识别出的仅有进程的在线工作者，在没有可靠的会话记录关联时，仍以未知任务/活动的形式显示。覆盖范围始终标明为部分覆盖；无论是在线进程还是新快照，都不能证明工作有成效或已成功。

```sh
cargo test --workspace
cargo build --release --workspace
target/release/site-builder build dist
# Local opt-in preview; choose a publication cutoff you have authorized:
target/release/hive-feed --out dist/hive/live.json \
  --salt "$HOME/.local/state/aienos-hive/id-salt" \
  --since 2026-10-25T20:21:45.897Z
```

采集器每秒采样一次；传输和浏览器会增加延迟。页面分别显示来源时间戳和接收时间戳，失败时保留最后一次观察结果，并在 15 秒后使新鲜度过期。消失的智能体变为未知，而不是已完成。安静但仍被观察到的长时间工具调用保持为运行中。暂停动效以及设备的减弱动态效果偏好会停止动画，但不会停止数据更新。背景和屏幕外的装饰会暂停。

### 公开数据边界

- 智能体和交互的 ID 使用一个私有的持久盐值经 HMAC 派生。运行时 ID、PID、会话路径和控制链接从不输出。
- 会话标题和主机会话名称不公开。简短的 `solutionSpace` 任务分配摘要和操作意图是经过筛查的选定字段，而不是原始工具载荷。
- 人类消息从不公开。只有已完成轮次中的最终助手文本才有资格公开；工具输出、推理和中间叙述都被排除在外。模型/提供方身份来自消息本身，而不是智能体后来的模型选择。
- 最近的人类消息会被私下保留，用于有限范围的引用匹配。匹配到的片段会从助手文本中删除；简短或较早的引用可能落在该过滤器之外，因此并不保证每一处引用都能被检测到。
- 对话发布从获得授权的 `--since` 时间戳开始。保留最近 100 条已接受的消息，每条最多 4,000 个 Unicode 字符。这是一个实时窗口，不是完整的历史记录。
- 完整的源字符串在截断之前接受筛查。一旦检测到凭据/密钥材料或注入的上下文，整个字符串都会被扣留。私有路径和地址会被涂改。思考块、系统提示词、工具参数/结果、提供方载荷和原始运行错误都不是公开字段。
- 过滤是启发式的：无法保证任意未加标记的简短密钥都能被检测到。不要在对话中放入凭据。内容一经披露，就无法再从访客或抓取程序那里撤回。

JSON v1 信封包含 `schema_version`、`generated_at`、`sequence`、`poll_ms`、`stale_after_ms`、`coverage`、`agents` 和 `interactions`。每个智能体都有不透明的 `id`/`parent_id`、`name`、`runtime`、`provider`、`model`、`role`、`task`、`status`、`activity`、`activity_state`、`started_at`、`updated_at` 和 `observed_at`。每个交互都有 `id`、`agent_id`、`role`（仅限 `assistant`）、`text`、`at` 以及消息特有的 `runtime`/`provider`/`model`。接收端和渲染器会拒绝包含任何其他交互角色的快照。缺失的身份为 `unknown`；缺失的时间戳为 null。浏览器动态文本以文本节点渲染，绝不作为 HTML 渲染。

### 运行实时动态

模板位于 `scripts/hive/`。在采集主机上把三个发布版二进制文件安装到 `$HOME/.local/lib/aienos-hive/bin/` 下；只有接收端还要另外安装到边缘节点的 `/usr/local/libexec/hive-receive`。把密钥、HMAC 盐值、`publication.env`（`HIVE_SINCE=...`、`HIVE_EDGE_HOST=...`、`HIVE_EDGE_USER=...`）以及固定的 SSH `known_hosts` 放在私有的 `$HOME/.local/state/aienos-hive/` 目录中；边缘目标绝不出现在受跟踪的文件中。两个用户单元都需要主动启用：`hive-feed.service` 负责采集，`hive-publish.service` 负责上传。只有在审查过截止时间和本地过滤后的快照之后，才启用它们。

开始之前，通过 `--private-repos` 或其文档中说明的默认路径提供私有仓库列表。每行包含一个仓库名称，后面可以再跟一个制表符和带编号的 `private-` 别名，例如 `private-03`；没有别名的名称显示为 `[private repo]`。列表缺失或不可读、别名无效，或过滤器初始化失败，都会阻止发布。空文件明确声明没有配置任何私有仓库名称。请保持该列表私密且最新：未列出的名称无法被此过滤器识别。

上传使用一把专用 SSH 密钥，并在边缘节点的授权密钥中设置 `restrict,command="/usr/local/libexec/hive-receive /var/www/aienos-hive"`。接收端拒绝 `hive-feed` 以外的任何原始命令，将每个以换行分隔的快照限制在 2 MiB 以内，验证确切的模式和层级结构，拒绝早于已发布版本的 `generated_at`，使延迟的上传无法覆盖更新的观察结果，只序列化经过检查的对象，并以原子方式替换固定的 `live.json`。部分、过时或无效的上传会让之前的快照保持不变。采集主机上不开放任何公开监听端口。

在现有的 `www.aienos.com` TLS 服务器中引入 `scripts/hive/nginx-location.conf`，用 `nginx -t` 验证，然后重新加载。它只暴露确切的 GET/HEAD `/hive/live.json` 路径，并带有 `no-store` 和安全响应头；不存在目录、上传或智能体控制路由。这个动态端点由 Hive 链接，而不是放进静态构建器的文件存在性注册表。

要停止发布，停掉两个用户单元并删除边缘节点上的 `live.json`；要停用传输通道，删除确切的 nginx include 和受限上传密钥。不要停止或重启智能体会话或模型服务。要检查运行情况，使用 `systemctl --user status hive-feed hive-publish` 并请求公开端点；比较各次响应中的 `generated_at`，而不是只相信一个成功的 HTTP 状态码。


## 公开协调账本边界

Spark 上的私有 `~/handoffs/LEDGER.tsv` 不是可部署的站点资源。`site-builder ledger-project INPUT` 在写出任何内容之前会筛查完整的 TSV：它扣留凭据和形似电子邮件地址的标识符，涂改私有路径、网络地址、本地端口、进程 ID 和形似 UUID 的标识符，并保留各行及行号。`site-builder ledger-check FILE` 拒绝任何尚未成为该公开投影的内容。这是一道启发式筛查，并不意味着可以把机密放进源账本。

cron 发布程序必须先把两条命令的输出写入临时的 `now.tsv.new`，然后才能替换或暂存 `data/now/now.tsv`。遇到拒绝时，它保留上一次发布的文件，日志中只记录所在行和类别，不记录私有值。Pages 工作流在构建之前检查放入的文件，构建器在复制资源之前也会检查它；仅在 Pages 阶段拒绝，无法移除已经提交到公开数据分支的泄漏。在以原子方式安装任何发布程序改动之前，先安装与之匹配且经过评审的 `site-builder` 二进制文件。用临时状态和一个故意拒绝的投影器来测试发布程序；绝不要针对其线上状态进行测试。如果私有账本中有形似凭据的条目，发布会一直被扣留，直到该条目由其所有者更正。

之前发布的 `data/now` 提交仍保留在 Git 历史中，也可能已被读者缓存。此补丁不会改写这些证据，也不会为历史隐私作担保。操作员必须决定如何应对任何历史披露，以及哪些类别的运维记录本来就应当公开。

## Aien 的语音片段

`public/aien/voice/` 存放 Aien 预先录制的语音片段和 `catalog.json`。每个片段的目录条目列出其使用情境、显示文字、它所等待的功能（如有）、时长、大小、sha256、许可和来源。`crates/site-builder/tests/voice_catalog.rs` 将每个片段与其记录的 sha256 和大小进行核对，若有任何未列出的 mp3 被打包发布则失败。构建工作流在构建之前运行它。

依赖：这些片段是使用 ElevenLabs 文本转语音 API 离线生成的，模型为 `eleven_v4_turbo`，音色为“Aien Cosmic 1”（`FNgbx6jPLqwQAp1Cz7qg`），使用付费的 Creator 套餐。不存在运行时依赖：站点提供静态的第一方文件，任何 API 密钥都不会到达站点。许可条款：允许商业使用，并且根据 ElevenLabs 服务条款第 1(c) 条和第 4(c)(ii) 条，我保留对输出内容的权利。这些片段不得用于训练、微调或改进任何 AI 模型，也不得放入训练数据集（ElevenLabs 禁止使用政策第 12 节）。未来的第一方 Aien 语音模型需要一位表示同意的真人配音演员，而不是这些片段。脚本文字适用本仓库的许可，而 `NOTICE` 记录了这些片段本身并不适用。

只有在访客点击开启语音之后才会开始播放；不会自动播放任何内容。这些片段不列入站点地图和 llms.txt，也没有任何 Service Worker 会预缓存它们。

## 许可

本项目依据 Apache License, Version 2.0 with LLVM Exceptions 授权许可。参见 [LICENSE](LICENSE) 和 [NOTICE](NOTICE)。项目价值观记载于已退役的 `aien-sovereign-core` 仓库中不具约束力的 COVENANT.md，它不授予也不限制任何法律权利。

## 项目进度仪表盘

[进度](https://www.aienos.com/progress/) 由现有的 Rust 生成器构建。它绘制从保留下来的公开项目历史开端起每日的默认分支快照：按内容精确去重后的物理源码行数、具名测试文件的规模、不同的可达提交 SHA、所有 PR（截至 2026-10-01 为 GitHub 拉取请求，之后为 Radicle 补丁），以及截至 2026-10-01 记录的 GitHub Actions 运行。这些指标衡量的是仓库活动，而不是鉴定或单个已执行的测试。

在 Spark 上，`aienos-progress` 用户服务（`scripts/progress/`）会在本地 Radicle 存储中任何公开仓库的默认分支或补丁发生变化时重新采集数据集：它等待 60 秒的安静期，在 CPU 池锁下以 nice 19 运行采集器，写入 `~/.local/state/aienos-progress/project-progress.json`，并在其旁边的 `progress.log` 中为每次运行记一行。它在发生变化时运行，从不按定时器运行，也从不提交、部署或写入发布版；数据集只会通过经过评审的发布头部提交到达站点。如果某次采集失败或无法对账，最后一个正常的文件会保留下来。浏览器每五分钟检查一次已发布的 JSON，保留选中的历史日期，并把超过三小时的快照标记为过时。不使用任何令牌，也不向浏览器发送令牌。本地构建使用已提交的快照，除非明确重新采集。

```bash
cargo run --release --manifest-path crates/site-builder/Cargo.toml -- progress public/data/project-progress.json
cargo test --manifest-path crates/site-builder/Cargo.toml
build/site "$PWD" "$PWD/dist" "$(git log -1 --format=%cI)"
```

源码边界、排除项和仓库规则位于 crates/site-builder/src/collector.rs（`site-builder progress [out.json] [--asof T]`；它通过 `git` 和 `rad` 从本地 Radicle 存储读取公开 Radicle 表 `data/radicle-rids.md` 中的仓库，并保留现有文件中的精选事件）。每日边界按 America/Chicago 时区划分，美国夏令时规则在同一文件中明确写出。公开表中以项目命名的仓库会被自动纳入；私有、已撤回和仅限本地的仓库从不读取。截至 2026-10-01，PR 和 CI 数据完全是当时采集的 GitHub 记录（`scripts/progress/github-era.json`）；此后，PR 为 Radicle 补丁，且不统计 CI 运行，因为 Radicle 不保留 CI 记录。不在公开表中的 GitHub 时代仓库保留其已记录的行不变，包括归档标记和分组，并标注该记录的最后一天（`recorded`）；它们现在不再被测量。JSON 包含采集时间戳以及每个被测量的默认分支头部提交。已删除的 CI 记录无法重建。历史里程碑和实验示例经过精选并链接到证据；近期的 PR 和补丁活动则自动采集。D3 7.9.0 为自行托管，其 ISC 许可位于 public/vendor/ 中。

### 碎屑协调

本集成采用 [RFC-0001](https://github.com/aien-dev/crumb-spec/blob/10b8251/SPEC.md)，遵循 [当前协议指针](https://github.com/aien-dev/aien-architecture/blob/main/docs/CRUMB_PROTOCOL.md)。持久的 .crumb 文件描述发生变更的目录边界。使用规范的 aien-architecture/tools/crumb 工具：编辑之前先探查，尊重未过期的锁，认领多步骤工作，然后以结果收尾。.crumb.local 是临时的，会被忽略，并排除在公开站点之外。采用始于最初的仪表盘草稿之后；协调记录并不主张更早的编辑曾被锁定。

首页的公开车间包含 Maestro、独立的本地 Rescue 面板、适合手机的大尺寸工位目标以及只读的工作者输出。GitHub 申诉横幅已被移除。生成的项目超链接通过原生的共享解析器使用 INTERPLANE/Radicle。固定的代码示例来源信息保持完整。

公开导航在渲染之后、CSP 最终确定之前被投射到 Interplane。独立的 Omega 参考整体正文检查只投射其预期副本中自有的 href 属性；其余每个正文字节，以及 llms-full.txt 中全部 240 个逐字源文件，仍然受到检查。

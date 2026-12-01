# LangowanServer UI strings — 简体中文 (zh-CN)。
# 机器起草的翻译（尚待母语审校，tech_debt #9）。
# 每条消息一行；键必须与 en.ftl 完全一致（由单元测试和 CI 校验）。

app-title = LangowanServer
win-title = LangowanServer — 控制面板

tab-dashboard = 仪表板
tab-config = 配置
tab-install = 安装
tab-plugins = 插件
tab-about = 关于
tabs-disabled-tooltip = 此板块已规划但尚未实现 — 参见仓库中的 docs/tech_debt.md。
tabs-disabled-label = （已规划）

demo-banner = 演示模式 — 桌面后端未连接。下方显示的服务仅为示意。

dash-stack-line = Stack：{$name}
dash-no-stack-title = 尚未配置 Stack
dash-no-stack-hint = LangowanServer 未找到 stack 文件。请创建 langowanserver.toml 文件（参见仓库中的 examples/），或将环境变量 LANGOWANSERVER_STACK 指向一个 stack 文件。图形化安装面板计划在后续里程碑提供 — 参见 docs/tech_debt.md。
dash-services-title = 服务

card-state-label = 状态
card-pid-label = PID
card-ports-label = 端口
card-no-control-hint = 该服务已禁用，或在 stack 文件中没有进程定义，因此无法在此处控制。

port-free = 空闲
port-in-use = 占用中

state-stopped = 已停止
state-starting = 启动中
state-running = 运行中
state-stopping = 停止中
state-crashed = 已崩溃
state-unknown = 未知
state-disabled = 已禁用

kind-web-server = Web 服务器
kind-database = 数据库
kind-php-runtime = PHP 运行时
kind-cache = 缓存
kind-quick-app = 快速应用
kind-tool = 工具
kind-other = 其他

proto-tcp = TCP
proto-udp = UDP

btn-start = 启动
btn-stop = 停止
btn-restart = 重启

msg-action-failed = 操作失败：{$reason}
msg-already-running = {$id} 已在运行中。
msg-not-running = {$id} 未在运行。
msg-no-process = {$id} 在 stack 文件中没有进程定义。
msg-started = {$id} 已启动（PID {$pid}）。
msg-stopped = {$id} 已停止。
msg-restarted = {$id} 已重启。
msg-stack-error = 无法加载 stack 文件：{$reason}
msg-unsupported-action = 未知操作：{$action}
msg-no-service = stack 文件中没有服务 {$id}。

locale-label = 语言
locale-name-en = English
locale-name-id = Bahasa Indonesia
locale-name-es = Español
locale-name-fr = Français
locale-name-de = Deutsch
locale-name-pt-br = Português (Brasil)
locale-name-zh-cn = 简体中文
locale-name-ru = Русский
locale-name-ja = 日本語
locale-name-ko = 한국어
locale-name-ar = العربية
locale-name-hi = हिन्दी

footer-version = LangowanServer {$version}

about-title = 关于
about-about-heading = 关于本项目
about-license-heading = 许可证
about-donate-heading = 支持本项目
about-back = 返回仪表板

tray-show = 显示 LangowanServer
tray-quit = 退出

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = 服务活动
events-empty = 尚未记录任何服务操作。
card-deferred-hint = {$runtime} 的服务控制计划在 M5 里实现 —— 参见 docs/tech_debt.md（#21）。
msg-runtime-deferred = {$id} 使用运行时 {$runtime}，其服务控制计划在 M5 里实现（tech_debt #21）。
msg-not-installed = {$id} 尚未安装为操作系统服务 —— 请运行 CLI 命令：langowanserver service install {$id}。

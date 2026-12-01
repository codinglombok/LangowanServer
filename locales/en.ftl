# LangowanServer UI strings — English (default locale).
# Key convention: dash-separated fluent ids (Fluent has no dotted ids).
# One message per line, no multiline continuations (enforced by a unit test in
# crates/core/src/i18n.rs and by .github/scripts/check_i18n.sh in CI).

app-title = LangowanServer
win-title = LangowanServer — Dashboard

tab-dashboard = Dashboard
tab-config = Config
tab-install = Install
tab-plugins = Plugins
tab-about = About
tabs-disabled-tooltip = This section is planned but not implemented yet — see docs/tech_debt.md in the repository.
tabs-disabled-label = (planned)

demo-banner = Demo mode — the desktop backend is not connected. The services shown below are illustrative only.

dash-stack-line = Stack: {$name}
dash-no-stack-title = No stack configured
dash-no-stack-hint = LangowanServer found no stack file. Create a langowanserver.toml file (see examples/ in the repository) or point the LANGOWANSERVER_STACK environment variable at one. A graphical install panel is planned for a later milestone — see docs/tech_debt.md.
dash-services-title = Services

card-state-label = State
card-pid-label = PID
card-ports-label = Ports
card-no-control-hint = This service is disabled or has no process definition in the stack file, so it cannot be controlled here.

port-free = free
port-in-use = in use

state-stopped = stopped
state-starting = starting
state-running = running
state-stopping = stopping
state-crashed = crashed
state-unknown = unknown
state-disabled = disabled

kind-web-server = Web server
kind-database = Database
kind-php-runtime = PHP runtime
kind-cache = Cache
kind-quick-app = Quick app
kind-tool = Tool
kind-other = Other

proto-tcp = TCP
proto-udp = UDP

btn-start = Start
btn-stop = Stop
btn-restart = Restart

msg-action-failed = Action failed: {$reason}
msg-already-running = {$id} is already running.
msg-not-running = {$id} is not running.
msg-no-process = {$id} has no process definition in the stack file.
msg-started = {$id} started (PID {$pid}).
msg-stopped = {$id} stopped.
msg-restarted = {$id} restarted.
msg-stack-error = The stack file could not be loaded: {$reason}
msg-no-service = No service {$id} in the stack file.
msg-unsupported-action = Unknown action: {$action}

locale-label = Language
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

about-title = About
about-about-heading = About this project
about-license-heading = License
about-donate-heading = Support the project
about-back = Back to dashboard

tray-show = Show LangowanServer
tray-quit = Quit

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = Service activity
events-empty = No service actions recorded yet.
card-deferred-hint = Service control for {$runtime} is planned for milestone M5 — see docs/tech_debt.md (#21).
msg-runtime-deferred = {$id} uses runtime {$runtime}, whose service control is planned for milestone M5 (tech_debt #21).
msg-not-installed = {$id} is not installed as an OS service yet — run the CLI command: langowanserver service install {$id}.

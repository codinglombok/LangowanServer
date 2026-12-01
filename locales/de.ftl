# LangowanServer UI strings — Deutsch (de).
# Maschinell erstellte Übersetzung (muttersprachliche Prüfung ausstehend, tech_debt #9).
# Eine Nachricht pro Zeile; die Schlüssel müssen mit en.ftl übereinstimmen
# (geprüft durch Unit-Tests und CI).

app-title = LangowanServer
win-title = LangowanServer — Dashboard

tab-dashboard = Dashboard
tab-config = Konfiguration
tab-install = Installation
tab-plugins = Plugins
tab-about = Über
tabs-disabled-tooltip = Dieser Bereich ist geplant, aber noch nicht implementiert — siehe docs/tech_debt.md im Repository.
tabs-disabled-label = (geplant)

demo-banner = Demo-Modus — das Desktop-Backend ist nicht verbunden. Die unten angezeigten Dienste sind nur illustrativ.

dash-stack-line = Stack: {$name}
dash-no-stack-title = Kein Stack konfiguriert
dash-no-stack-hint = LangowanServer hat keine Stack-Datei gefunden. Erstellen Sie eine langowanserver.toml (siehe examples/ im Repository) oder setzen Sie die Umgebungsvariable LANGOWANSERVER_STACK darauf. Ein grafisches Installations-Panel ist für einen späteren Meilenstein geplant — siehe docs/tech_debt.md.
dash-services-title = Dienste

card-state-label = Status
card-pid-label = PID
card-ports-label = Ports
card-no-control-hint = Dieser Dienst ist deaktiviert oder hat keine Prozessdefinition in der Stack-Datei und kann daher hier nicht gesteuert werden.

port-free = frei
port-in-use = belegt

state-stopped = gestoppt
state-starting = startet
state-running = läuft
state-stopping = stoppt
state-crashed = abgestürzt
state-unknown = unbekannt
state-disabled = deaktiviert

kind-web-server = Webserver
kind-database = Datenbank
kind-php-runtime = PHP-Runtime
kind-cache = Cache
kind-quick-app = Schnell-App
kind-tool = Werkzeug
kind-other = Sonstige

proto-tcp = TCP
proto-udp = UDP

btn-start = Starten
btn-stop = Stoppen
btn-restart = Neu starten

msg-action-failed = Aktion fehlgeschlagen: {$reason}
msg-already-running = {$id} läuft bereits.
msg-not-running = {$id} läuft nicht.
msg-no-process = {$id} hat keine Prozessdefinition in der Stack-Datei.
msg-started = {$id} gestartet (PID {$pid}).
msg-stopped = {$id} gestoppt.
msg-restarted = {$id} neu gestartet.
msg-stack-error = Die Stack-Datei konnte nicht geladen werden: {$reason}
msg-unsupported-action = Unbekannte Aktion: {$action}
msg-no-service = Kein Dienst {$id} in der Stack-Datei.

locale-label = Sprache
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

about-title = Über
about-about-heading = Über dieses Projekt
about-license-heading = Lizenz
about-donate-heading = Projekt unterstützen
about-back = Zurück zum Dashboard

tray-show = LangowanServer anzeigen
tray-quit = Beenden

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = Dienstaktivität
events-empty = Noch keine Dienstaktionen aufgezeichnet.
card-deferred-hint = Die Dienststeuerung für {$runtime} ist für den Meilenstein M5 geplant — siehe docs/tech_debt.md (#21).
msg-runtime-deferred = {$id} verwendet die Laufzeitumgebung {$runtime}, deren Dienststeuerung für den Meilenstein M5 geplant ist (tech_debt #21).
msg-not-installed = {$id} ist noch nicht als Betriebssystemdienst installiert — führen Sie den CLI-Befehl aus: langowanserver service install {$id}.

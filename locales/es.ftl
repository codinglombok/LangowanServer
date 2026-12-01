# LangowanServer UI strings — Español (es).
# Machine-drafted translation (native review pending, tech_debt #9).
# Una línea por mensaje; las claves deben ser idénticas a en.ftl (verificado
# por pruebas unitarias y por CI).

app-title = LangowanServer
win-title = LangowanServer — Panel

tab-dashboard = Panel
tab-config = Configuración
tab-install = Instalación
tab-plugins = Complementos
tab-about = Acerca de
tabs-disabled-tooltip = Esta sección está planificada pero aún no está implementada — consulta docs/tech_debt.md en el repositorio.
tabs-disabled-label = (planificado)

demo-banner = Modo demostración: el backend de escritorio no está conectado. Los servicios mostrados abajo son solo ilustrativos.

dash-stack-line = Stack: {$name}
dash-no-stack-title = No hay ningún stack configurado
dash-no-stack-hint = LangowanServer no encontró un archivo de stack. Crea un archivo langowanserver.toml (consulta examples/ en el repositorio) o apunta la variable de entorno LANGOWANSERVER_STACK a uno. Un panel de instalación gráfico está planificado para un hito posterior — consulta docs/tech_debt.md.
dash-services-title = Servicios

card-state-label = Estado
card-pid-label = PID
card-ports-label = Puertos
card-no-control-hint = Este servicio está deshabilitado o no tiene definición de proceso en el archivo de stack, por lo que no se puede controlar aquí.

port-free = libre
port-in-use = en uso

state-stopped = detenido
state-starting = iniciando
state-running = en ejecución
state-stopping = deteniendo
state-crashed = falló
state-unknown = desconocido
state-disabled = deshabilitado

kind-web-server = Servidor web
kind-database = Base de datos
kind-php-runtime = Runtime PHP
kind-cache = Caché
kind-quick-app = Aplicación rápida
kind-tool = Herramienta
kind-other = Otro

proto-tcp = TCP
proto-udp = UDP

btn-start = Iniciar
btn-stop = Detener
btn-restart = Reiniciar

msg-action-failed = Acción fallida: {$reason}
msg-already-running = {$id} ya está en ejecución.
msg-not-running = {$id} no está en ejecución.
msg-no-process = {$id} no tiene definición de proceso en el archivo de stack.
msg-started = {$id} iniciado (PID {$pid}).
msg-stopped = {$id} detenido.
msg-restarted = {$id} reiniciado.
msg-stack-error = No se pudo cargar el archivo de stack: {$reason}
msg-unsupported-action = Acción desconocida: {$action}
msg-no-service = No existe el servicio {$id} en el archivo de stack.

locale-label = Idioma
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

about-title = Acerca de
about-about-heading = Acerca de este proyecto
about-license-heading = Licencia
about-donate-heading = Apoya el proyecto
about-back = Volver al panel

tray-show = Mostrar LangowanServer
tray-quit = Salir

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = Actividad de servicios
events-empty = Aún no hay acciones de servicio registradas.
card-deferred-hint = El control del servicio para {$runtime} está previsto para el hito M5 — consulte docs/tech_debt.md (#21).
msg-runtime-deferred = {$id} usa el runtime {$runtime}, cuyo control de servicio está previsto para el hito M5 (tech_debt #21).
msg-not-installed = {$id} aún no está instalado como servicio del sistema operativo — ejecute el comando CLI: langowanserver service install {$id}.

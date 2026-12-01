# LangowanServer UI strings — Русский (ru).
# Черновик перевода подготовлен автоматически (носитель языка ещё не проверял,
# tech_debt #9). Одно сообщение в строке; ключи должны совпадать с en.ftl
# (проверяется юнит-тестами и CI).

app-title = LangowanServer
win-title = LangowanServer — Дашборд

tab-dashboard = Дашборд
tab-config = Настройки
tab-install = Установка
tab-plugins = Плагины
tab-about = О программе
tabs-disabled-tooltip = Этот раздел запланирован, но ещё не реализован — см. docs/tech_debt.md в репозитории.
tabs-disabled-label = (планируется)

demo-banner = Демо-режим — десктопный бэкенд не подключён. Показанные ниже службы приведены только для примера.

dash-stack-line = Стек: {$name}
dash-no-stack-title = Стек не настроен
dash-no-stack-hint = LangowanServer не нашёл файл стека. Создайте файл langowanserver.toml (см. examples/ в репозитории) или укажите путь к нему в переменной окружения LANGOWANSERVER_STACK. Графическая панель установки запланирована на более поздний этап — см. docs/tech_debt.md.
dash-services-title = Службы

card-state-label = Состояние
card-pid-label = PID
card-ports-label = Порты
card-no-control-hint = Эта служба отключена или не имеет описания процесса в файле стека, поэтому управлять ею отсюда нельзя.

port-free = свободен
port-in-use = занят

state-stopped = остановлена
state-starting = запускается
state-running = работает
state-stopping = останавливается
state-crashed = аварийно завершена
state-unknown = неизвестно
state-disabled = отключена

kind-web-server = Веб-сервер
kind-database = База данных
kind-php-runtime = PHP-среда
kind-cache = Кэш
kind-quick-app = Быстрое приложение
kind-tool = Инструмент
kind-other = Другое

proto-tcp = TCP
proto-udp = UDP

btn-start = Запустить
btn-stop = Остановить
btn-restart = Перезапустить

msg-action-failed = Действие не удалось: {$reason}
msg-already-running = {$id} уже запущен.
msg-not-running = {$id} не запущен.
msg-no-process = {$id} не имеет описания процесса в файле стека.
msg-started = {$id} запущен (PID {$pid}).
msg-stopped = {$id} остановлен.
msg-restarted = {$id} перезапущен.
msg-stack-error = Не удалось загрузить файл стека: {$reason}
msg-unsupported-action = Неизвестное действие: {$action}
msg-no-service = Служба {$id} отсутствует в файле стека.

locale-label = Язык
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

about-title = О программе
about-about-heading = Об этом проекте
about-license-heading = Лицензия
about-donate-heading = Поддержать проект
about-back = Назад к дашборду

tray-show = Показать LangowanServer
tray-quit = Выход

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = Активность служб
events-empty = Действия со службами пока не записаны.
card-deferred-hint = Управление службой для {$runtime} запланировано на этап M5 — см. docs/tech_debt.md (#21).
msg-runtime-deferred = {$id} использует среду {$runtime}, управление службой которой запланировано на этап M5 (tech_debt #21).
msg-not-installed = {$id} ещё не установлен как служба ОС — выполните команду CLI: langowanserver service install {$id}.

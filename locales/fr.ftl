# LangowanServer UI strings — Français (fr).
# Traduction rédigée automatiquement (relecture native en attente, tech_debt #9).
# Un message par ligne ; les clés doivent être identiques à en.ftl
# (vérifié par les tests unitaires et par la CI).

app-title = LangowanServer
win-title = LangowanServer — Tableau de bord

tab-dashboard = Tableau de bord
tab-config = Configuration
tab-install = Installation
tab-plugins = Plugins
tab-about = À propos
tabs-disabled-tooltip = Cette section est planifiée mais pas encore implémentée — voir docs/tech_debt.md dans le dépôt.
tabs-disabled-label = (planifié)

demo-banner = Mode démo — le backend de bureau n'est pas connecté. Les services affichés ci-dessous sont illustratifs seulement.

dash-stack-line = Stack : {$name}
dash-no-stack-title = Aucun stack configuré
dash-no-stack-hint = LangowanServer n'a trouvé aucun fichier de stack. Créez un fichier langowanserver.toml (voir examples/ dans le dépôt) ou pointez la variable d'environnement LANGOWANSERVER_STACK vers l'un d'eux. Un panneau d'installation graphique est planifié pour un jalon ultérieur — voir docs/tech_debt.md.
dash-services-title = Services

card-state-label = État
card-pid-label = PID
card-ports-label = Ports
card-no-control-hint = Ce service est désactivé ou n'a pas de définition de processus dans le fichier de stack ; il ne peut donc pas être contrôlé ici.

port-free = libre
port-in-use = utilisé

state-stopped = arrêté
state-starting = démarrage
state-running = en cours
state-stopping = arrêt en cours
state-crashed = planté
state-unknown = inconnu
state-disabled = désactivé

kind-web-server = Serveur web
kind-database = Base de données
kind-php-runtime = Runtime PHP
kind-cache = Cache
kind-quick-app = Application rapide
kind-tool = Outil
kind-other = Autre

proto-tcp = TCP
proto-udp = UDP

btn-start = Démarrer
btn-stop = Arrêter
btn-restart = Redémarrer

msg-action-failed = Échec de l'action : {$reason}
msg-already-running = {$id} est déjà en cours d'exécution.
msg-not-running = {$id} n'est pas en cours d'exécution.
msg-no-process = {$id} n'a pas de définition de processus dans le fichier de stack.
msg-started = {$id} démarré (PID {$pid}).
msg-stopped = {$id} arrêté.
msg-restarted = {$id} redémarré.
msg-stack-error = Impossible de charger le fichier de stack : {$reason}
msg-unsupported-action = Action inconnue : {$action}
msg-no-service = Aucun service {$id} dans le fichier de stack.

locale-label = Langue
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

about-title = À propos
about-about-heading = À propos de ce projet
about-license-heading = Licence
about-donate-heading = Soutenir le projet
about-back = Retour au tableau de bord

tray-show = Afficher LangowanServer
tray-quit = Quitter

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = Activité des services
events-empty = Aucune action de service enregistrée pour le moment.
card-deferred-hint = Le contrôle du service pour {$runtime} est prévu pour le jalon M5 — voir docs/tech_debt.md (#21).
msg-runtime-deferred = {$id} utilise le runtime {$runtime}, dont le contrôle de service est prévu pour le jalon M5 (tech_debt #21).
msg-not-installed = {$id} n'est pas encore installé comme service du système d'exploitation — exécutez la commande CLI : langowanserver service install {$id}.

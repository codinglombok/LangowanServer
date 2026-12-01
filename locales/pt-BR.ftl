# LangowanServer UI strings — Português do Brasil (pt-BR).
# Tradução redigida por máquina (revisão nativa pendente, tech_debt #9).
# Uma mensagem por linha; as chaves devem ser idênticas às de en.ftl
# (verificado por testes unitários e CI).

app-title = LangowanServer
win-title = LangowanServer — Painel

tab-dashboard = Painel
tab-config = Configuração
tab-install = Instalação
tab-plugins = Plugins
tab-about = Sobre
tabs-disabled-tooltip = Esta seção está planejada, mas ainda não implementada — veja docs/tech_debt.md no repositório.
tabs-disabled-label = (planejado)

demo-banner = Modo demonstração — o backend do desktop não está conectado. Os serviços exibidos abaixo são apenas ilustrativos.

dash-stack-line = Stack: {$name}
dash-no-stack-title = Nenhum stack configurado
dash-no-stack-hint = O LangowanServer não encontrou um arquivo de stack. Crie um arquivo langowanserver.toml (veja examples/ no repositório) ou aponte a variável de ambiente LANGOWANSERVER_STACK para um. Um painel de instalação gráfico está planejado para um marco futuro — veja docs/tech_debt.md.
dash-services-title = Serviços

card-state-label = Estado
card-pid-label = PID
card-ports-label = Portas
card-no-control-hint = Este serviço está desabilitado ou não tem definição de processo no arquivo de stack, portanto não pode ser controlado aqui.

port-free = livre
port-in-use = em uso

state-stopped = parado
state-starting = iniciando
state-running = em execução
state-stopping = parando
state-crashed = travou
state-unknown = desconhecido
state-disabled = desabilitado

kind-web-server = Servidor web
kind-database = Banco de dados
kind-php-runtime = Runtime PHP
kind-cache = Cache
kind-quick-app = Aplicativo rápido
kind-tool = Ferramenta
kind-other = Outro

proto-tcp = TCP
proto-udp = UDP

btn-start = Iniciar
btn-stop = Parar
btn-restart = Reiniciar

msg-action-failed = Ação falhou: {$reason}
msg-already-running = {$id} já está em execução.
msg-not-running = {$id} não está em execução.
msg-no-process = {$id} não tem definição de processo no arquivo de stack.
msg-started = {$id} iniciado (PID {$pid}).
msg-stopped = {$id} parado.
msg-restarted = {$id} reiniciado.
msg-stack-error = Não foi possível carregar o arquivo de stack: {$reason}
msg-unsupported-action = Ação desconhecida: {$action}
msg-no-service = Não há serviço {$id} no arquivo de stack.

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

about-title = Sobre
about-about-heading = Sobre este projeto
about-license-heading = Licença
about-donate-heading = Apoie o projeto
about-back = Voltar ao painel

tray-show = Mostrar LangowanServer
tray-quit = Sair

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = Atividade de serviços
events-empty = Nenhuma ação de serviço registrada ainda.
card-deferred-hint = O controle de serviço para {$runtime} está planejado para o marco M5 — consulte docs/tech_debt.md (#21).
msg-runtime-deferred = {$id} usa o runtime {$runtime}, cujo controle de serviço está planejado para o marco M5 (tech_debt #21).
msg-not-installed = {$id} ainda não está instalado como serviço do sistema operacional — execute o comando da CLI: langowanserver service install {$id}.

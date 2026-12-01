# LangowanServer UI strings — 한국어 (ko).
# 기계 초안 번역(모국어 검토 대기 중, tech_debt #9).
# 한 줄에 하나의 메시지. 키는 en.ftl과 동일해야 합니다(단위 테스트와 CI로 검증).

app-title = LangowanServer
win-title = LangowanServer — 대시보드

tab-dashboard = 대시보드
tab-config = 설정
tab-install = 설치
tab-plugins = 플러그인
tab-about = 정보
tabs-disabled-tooltip = 이 섹션은 계획되었으나 아직 구현되지 않았습니다 — 저장소의 docs/tech_debt.md를 참고하세요.
tabs-disabled-label = (계획됨)

demo-banner = 데모 모드 — 데스크톱 백엔드에 연결되어 있지 않습니다. 아래 표시된 서비스는 예시일 뿐입니다.

dash-stack-line = 스택: {$name}
dash-no-stack-title = 구성된 스택이 없습니다
dash-no-stack-hint = LangowanServer가 스택 파일을 찾지 못했습니다. langowanserver.toml 파일을 만들거나(저장소의 examples/ 참고) 환경 변수 LANGOWANSERVER_STACK를 파일로 지정하세요. 그래픽 설치 패널은 이후 마일스톤에 계획되어 있습니다 — docs/tech_debt.md를 참고하세요.
dash-services-title = 서비스

card-state-label = 상태
card-pid-label = PID
card-ports-label = 포트
card-no-control-hint = 이 서비스는 비활성화되었거나 스택 파일에 프로세스 정의가 없어 여기서 제어할 수 없습니다.

port-free = 사용 가능
port-in-use = 사용 중

state-stopped = 중지됨
state-starting = 시작 중
state-running = 실행 중
state-stopping = 중지 중
state-crashed = 크래시됨
state-unknown = 알 수 없음
state-disabled = 비활성화됨

kind-web-server = 웹 서버
kind-database = 데이터베이스
kind-php-runtime = PHP 런타임
kind-cache = 캐시
kind-quick-app = 퀵 앱
kind-tool = 도구
kind-other = 기타

proto-tcp = TCP
proto-udp = UDP

btn-start = 시작
btn-stop = 중지
btn-restart = 다시 시작

msg-action-failed = 작업 실패: {$reason}
msg-already-running = {$id}이(가) 이미 실행 중입니다.
msg-not-running = {$id}이(가) 실행 중이 아닙니다.
msg-no-process = {$id}에 대한 프로세스 정의가 스택 파일에 없습니다.
msg-started = {$id} 시작됨 (PID {$pid}).
msg-stopped = {$id} 중지됨.
msg-restarted = {$id} 다시 시작됨.
msg-stack-error = 스택 파일을 불러올 수 없습니다: {$reason}
msg-unsupported-action = 알 수 없는 작업: {$action}
msg-no-service = 스택 파일에 {$id} 서비스가 없습니다.

locale-label = 언어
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

about-title = 정보
about-about-heading = 이 프로젝트 소개
about-license-heading = 라이선스
about-donate-heading = 프로젝트 지원
about-back = 대시보드로 돌아가기

tray-show = LangowanServer 표시
tray-quit = 종료

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = 서비스 활동
events-empty = 아직 기록된 서비스 작업이 없습니다.
card-deferred-hint = {$runtime}의 서비스 제어는 마일스톤 M5에서 계획되어 있습니다 — docs/tech_debt.md(#21)를 참조하세요.
msg-runtime-deferred = {$id}는 런타임 {$runtime}을(를) 사용하며, 해당 서비스 제어는 마일스톤 M5에서 계획되어 있습니다(tech_debt #21).
msg-not-installed = {$id}이(가) 아직 OS 서비스로 설치되지 않았습니다 — CLI 명령을 실행하세요: langowanserver service install {$id}.

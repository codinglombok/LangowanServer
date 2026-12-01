# LangowanServer UI strings — 日本語 (ja)。
# 機械起草の翻訳（母語話者によるレビューは未実施、tech_debt #9）。
# 1 メッセージ 1 行。キーは en.ftl と完全に一致すること（ユニットテストと CI で検証）。

app-title = LangowanServer
win-title = LangowanServer — ダッシュボード

tab-dashboard = ダッシュボード
tab-config = 設定
tab-install = インストール
tab-plugins = プラグイン
tab-about = 情報
tabs-disabled-tooltip = このセクションは計画中ですが、まだ実装されていません — リポジトリの docs/tech_debt.md を参照してください。
tabs-disabled-label = （計画中）

demo-banner = デモモード — デスクトップのバックエンドに接続されていません。以下のサービスは表示例です。

dash-stack-line = スタック: {$name}
dash-no-stack-title = スタックが未設定
dash-no-stack-hint = LangowanServer はスタックファイルを見つけられませんでした。langowanserver.toml を作成する（リポジトリの examples/ を参照）か、環境変数 LANGOWANSERVER_STACK にパスを指定してください。グラフィカルなインストールパネルは今後のマイルストーンで予定されています — docs/tech_debt.md を参照してください。
dash-services-title = サービス

card-state-label = 状態
card-pid-label = PID
card-ports-label = ポート
card-no-control-hint = このサービスは無効か、スタックファイルにプロセス定義がないため、ここから操作できません。

port-free = 空き
port-in-use = 使用中

state-stopped = 停止中
state-starting = 起動中
state-running = 実行中
state-stopping = 停止処理中
state-crashed = 異常終了
state-unknown = 不明
state-disabled = 無効

kind-web-server = Web サーバー
kind-database = データベース
kind-php-runtime = PHP ランタイム
kind-cache = キャッシュ
kind-quick-app = クイックアプリ
kind-tool = ツール
kind-other = その他

proto-tcp = TCP
proto-udp = UDP

btn-start = 開始
btn-stop = 停止
btn-restart = 再起動

msg-action-failed = 操作に失敗しました: {$reason}
msg-already-running = {$id} は既に実行中です。
msg-not-running = {$id} は実行されていません。
msg-no-process = {$id} にはスタックファイルにプロセス定義がありません。
msg-started = {$id} を開始しました（PID {$pid}）。
msg-stopped = {$id} を停止しました。
msg-restarted = {$id} を再起動しました。
msg-stack-error = スタックファイルを読み込めませんでした: {$reason}
msg-unsupported-action = 不明な操作: {$action}
msg-no-service = スタックファイルにサービス {$id} がありません。

locale-label = 言語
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

about-title = このアプリについて
about-about-heading = このプロジェクトについて
about-license-heading = ライセンス
about-donate-heading = プロジェクトを支援する
about-back = ダッシュボードに戻る

tray-show = LangowanServer を表示
tray-quit = 終了

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = サービスの操作
events-empty = サービス操作はまだ記録されていません。
card-deferred-hint = {$runtime} のサービス制御はマイルストーン M5 で計画されています — docs/tech_debt.md（#21）を参照してください。
msg-runtime-deferred = {$id} はランタイム {$runtime} を使用しており、そのサービス制御はマイルストーン M5 で計画されています（tech_debt #21）。
msg-not-installed = {$id} はまだ OS サービスとしてインストールされていません — CLI コマンドを実行してください: langowanserver service install {$id}。

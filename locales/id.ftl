# LangowanServer UI strings — Bahasa Indonesia (id).
# Satu pesan per baris; kunci harus identik dengan en.ftl
# (diperiksa oleh unit test di crates/core/src/i18n.rs dan CI).

app-title = LangowanServer
win-title = LangowanServer — Dasbor

tab-dashboard = Dasbor
tab-config = Konfigurasi
tab-install = Instalasi
tab-plugins = Plugin
tab-about = Tentang
tabs-disabled-tooltip = Bagian ini direncanakan tetapi belum diimplementasikan — lihat docs/tech_debt.md di repositori.
tabs-disabled-label = (direncanakan)

demo-banner = Mode demo — backend desktop tidak terhubung. Layanan yang ditampilkan di bawah hanya ilustrasi.

dash-stack-line = Stack: {$name}
dash-no-stack-title = Belum ada stack yang dikonfigurasi
dash-no-stack-hint = LangowanServer tidak menemukan file stack. Buat file langowanserver.toml (lihat contoh di examples/ di repositori) atau arahkan variabel lingkungan LANGOWANSERVER_STACK ke file tersebut. Panel instalasi grafis direncanakan untuk milestone berikutnya — lihat docs/tech_debt.md.
dash-services-title = Layanan

card-state-label = Status
card-pid-label = PID
card-ports-label = Port
card-no-control-hint = Layanan ini dinonaktifkan atau tidak memiliki definisi proses di file stack, sehingga tidak dapat dikendalikan di sini.

port-free = bebas
port-in-use = dipakai

state-stopped = berhenti
state-starting = memulai
state-running = berjalan
state-stopping = menghentikan
state-crashed = berhenti mendadak
state-unknown = tidak diketahui
state-disabled = dinonaktifkan

kind-web-server = Server web
kind-database = Basis data
kind-php-runtime = Runtime PHP
kind-cache = Cache
kind-quick-app = Aplikasi cepat
kind-tool = Alat
kind-other = Lainnya

proto-tcp = TCP
proto-udp = UDP

btn-start = Mulai
btn-stop = Hentikan
btn-restart = Mulai ulang

msg-action-failed = Tindakan gagal: {$reason}
msg-already-running = {$id} sudah berjalan.
msg-not-running = {$id} tidak sedang berjalan.
msg-no-process = {$id} tidak memiliki definisi proses di file stack.
msg-started = {$id} dimulai (PID {$pid}).
msg-stopped = {$id} dihentikan.
msg-restarted = {$id} dimulai ulang.
msg-stack-error = File stack tidak dapat dimuat: {$reason}
msg-no-service = Tidak ada layanan {$id} di file stack.
msg-unsupported-action = Tindakan tidak dikenal: {$action}

locale-label = Bahasa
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

about-title = Tentang
about-about-heading = Tentang proyek ini
about-license-heading = Lisensi
about-donate-heading = Dukung proyek ini
about-back = Kembali ke dasbor

tray-show = Tampilkan LangowanServer
tray-quit = Keluar

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = Aktivitas layanan
events-empty = Belum ada aksi layanan yang tercatat.
card-deferred-hint = Kontrol layanan untuk {$runtime} direncanakan untuk mileston M5 — lihat docs/tech_debt.md (#21).
msg-runtime-deferred = {$id} menggunakan runtime {$runtime}, yang kontrol layanannya direncanakan untuk mileston M5 (tech_debt #21).
msg-not-installed = {$id} belum terpasang sebagai layanan OS — jalankan perintah CLI: langowanserver service install {$id}.

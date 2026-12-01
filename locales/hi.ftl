# LangowanServer UI strings — हिन्दी (hi).
# मशीन-प्रारूप अनुवाद (मूल भाषा समीक्षा लंबित, tech_debt #9)।
# प्रति पंक्ति एक संदेश; कुंजियाँ en.ftl के समान होनी चाहिए
# (यूनिट टेस्ट और CI द्वारा सत्यापित)।

app-title = LangowanServer
win-title = LangowanServer — डैशबोर्ड

tab-dashboard = डैशबोर्ड
tab-config = कॉन्फ़िगरेशन
tab-install = इंस्टॉलेशन
tab-plugins = प्लगइन
tab-about = परिचय
tabs-disabled-tooltip = यह खंड योजना के अंतर्गत है पर अभी लागू नहीं किया गया है — रिपॉज़िटरी का docs/tech_debt.md देखें।
tabs-disabled-label = (योजना में)

demo-banner = डेमो मोड — डेस्कटॉप बैकएंड जुड़ा नहीं है। नीचे दिखाई गई सेवाएँ केवल उदाहरण हैं।

dash-stack-line = स्टैक: {$name}
dash-no-stack-title = कोई स्टैक कॉन्फ़िगर नहीं है
dash-no-stack-hint = LangowanServer को स्टैक फ़ाइल नहीं मिली। langowanserver.toml फ़ाइल बनाएँ (रिपॉज़िटरी के examples/ देखें) या LANGOWANSERVER_STACK पर्यावरण चर को उस पर इंगित करें। ग्राफ़िकल इंस्टॉल पैनल बाद के माइलस्टोन के लिए योजना में है — docs/tech_debt.md देखें।
dash-services-title = सेवाएँ

card-state-label = स्थिति
card-pid-label = PID
card-ports-label = पोर्ट
card-no-control-hint = यह सेवा अक्षम है या स्टैक फ़ाइल में इसकी प्रोसेस परिभाषा नहीं है, इसलिए इसे यहाँ नियंत्रित नहीं किया जा सकता।

port-free = मुक्त
port-in-use = उपयोग में

state-stopped = रुका हुआ
state-starting = शुरू हो रहा है
state-running = चल रहा है
state-stopping = बंद हो रहा है
state-crashed = क्रैश हुआ
state-unknown = अज्ञात
state-disabled = अक्षम

kind-web-server = वेब सर्वर
kind-database = डेटाबेस
kind-php-runtime = PHP रनटाइम
kind-cache = कैश
kind-quick-app = क्विक ऐप
kind-tool = उपकरण
kind-other = अन्य

proto-tcp = TCP
proto-udp = UDP

btn-start = प्रारंभ करें
btn-stop = रोकें
btn-restart = पुनः प्रारंभ

msg-action-failed = कार्रवाई विफल: {$reason}
msg-already-running = {$id} पहले से चल रहा है।
msg-not-running = {$id} चल नहीं रहा है।
msg-no-process = स्टैक फ़ाइल में {$id} की प्रोसेस परिभाषा नहीं है।
msg-started = {$id} प्रारंभ हुआ (PID {$pid})।
msg-stopped = {$id} रुक गया।
msg-restarted = {$id} पुनः प्रारंभ हुआ।
msg-stack-error = स्टैक फ़ाइल लोड नहीं हो सकी: {$reason}
msg-unsupported-action = अज्ञात कार्रवाई: {$action}
msg-no-service = स्टैक फ़ाइल में सेवा {$id} नहीं है।

locale-label = भाषा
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

about-title = परिचय
about-about-heading = इस परियोजना के बारे में
about-license-heading = लाइसेंस
about-donate-heading = परियोजना को समर्थन दें
about-back = डैशबोर्ड पर वापस जाएँ

tray-show = LangowanServer दिखाएँ
tray-quit = बाहर निकलें

# M2: service activity + deferred runtimes (postgresql/mongodb land in M5)
events-title = सेवा गतिविधि
events-empty = अभी कोई सेवा क्रियाएँ दर्ज नहीं हुई हैं।
card-deferred-hint = {$runtime} के लिए सेवा नियंत्रण माइलस्टोन M5 के लिए योजनाबद्ध है — docs/tech_debt.md (#21) देखें।
msg-runtime-deferred = {$id} रनटाइम {$runtime} का उपयोग करता है, जिसका सेवा नियंत्रण माइलस्टोन M5 के लिए योजनाबद्ध है (tech_debt #21)।
msg-not-installed = {$id} अभी ओएस सेवा के रूप में स्थापित नहीं है — CLI कमांड चलाएँ: langowanserver service install {$id}।

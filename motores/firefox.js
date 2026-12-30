// Preferências enxutas do Firefox ESR 115 (vão para o user.js do perfil).
// Sandbox, atualização e navegação segura ficam ligados.

// Menos processos. Sem fission, sites diferentes dividem um processo: economiza memória e perde
// isolamento entre sites; use só com poucos sites conhecidos.
user_pref("dom.ipc.processCount", 1);
user_pref("fission.autostart", false);
user_pref("dom.ipc.processPrelaunch.enabled", false);
user_pref("layers.gpu-process.enabled", false);
user_pref("network.process.enabled", false);
user_pref("media.rdd-process.enabled", false);

// Caches e páginas guardadas na memória.
user_pref("browser.sessionhistory.max_total_viewers", 0);
user_pref("browser.cache.memory.capacity", 32768);
user_pref("browser.newtab.preload", false);
user_pref("browser.tabs.unloadOnLowMemory", true);

// Coletor de lixo do JavaScript: devolve memória mais cedo, ao custo de um pouco de CPU.
// Sem javascript.options.mem.max: um teto fixo derruba páginas grandes.
user_pref("javascript.options.mem.nursery.max_kb", 4096);
user_pref("javascript.options.mem.gc_low_frequency_heap_growth", 120);
user_pref("javascript.options.mem.gc_high_frequency_small_heap_growth", 150);
user_pref("javascript.options.mem.gc_high_frequency_large_heap_growth", 120);
user_pref("javascript.options.mem.gc_max_empty_chunk_count", 2);

// Extras que não servem aqui.
user_pref("extensions.pocket.enabled", false);
user_pref("extensions.screenshots.disabled", true);
user_pref("extensions.getAddons.cache.enabled", false);
user_pref("extensions.htmlaboutaddons.recommendations.enabled", false);
user_pref("browser.newtabpage.activity-stream.feeds.topsites", false);
user_pref("browser.newtabpage.activity-stream.feeds.section.topstories", false);
user_pref("browser.newtabpage.enabled", false);
user_pref("ui.prefersReducedMotion", 1);

// Telemetria e estudos.
user_pref("toolkit.telemetry.enabled", false);
user_pref("toolkit.telemetry.unified", false);
user_pref("toolkit.telemetry.archive.enabled", false);
user_pref("datareporting.healthreport.uploadEnabled", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("app.shield.optoutstudies.enabled", false);
user_pref("app.normandy.enabled", false);
user_pref("browser.ping-centre.telemetry", false);

// Janela só com o site (userChrome.css), sem perder os botões de minimizar e fechar.
user_pref("toolkit.legacyUserProfileCustomizations.stylesheets", true);
user_pref("browser.tabs.inTitlebar", 0);

// Primeira execução em silêncio.
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);

// Nome de paciente digitado num campo não deve virar sugestão nem voltar depois de uma queda.
user_pref("browser.formfill.enable", false);
user_pref("extensions.formautofill.addresses.enabled", false);
user_pref("extensions.formautofill.creditCards.enabled", false);
user_pref("browser.sessionstore.privacy_level", 2);
user_pref("browser.sessionstore.resume_from_crash", false);

// Copiar laudo com formatação e imprimir pela caixa do Windows, mais leve.
user_pref("dom.events.asyncClipboard.clipboardItem", true);
user_pref("print.prefer_system_dialog", true);

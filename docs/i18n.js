// Client-side translations for the static GitHub Pages site.
(() => {
  "use strict";

  const languageConfig = {
    pt: { htmlLang: "pt-BR", locale: "pt_BR", code: "PT", name: "Português", flag: "🇧🇷" },
    es: { htmlLang: "es", locale: "es_ES", code: "ES", name: "Español", flag: "🇪🇸" },
    en: { htmlLang: "en", locale: "en_US", code: "EN", name: "English", flag: "🇺🇸" },
    fr: { htmlLang: "fr", locale: "fr_FR", code: "FR", name: "Français", flag: "🇫🇷" },
    ru: { htmlLang: "ru", locale: "ru_RU", code: "RU", name: "Русский", flag: "🇷🇺" },
    pl: { htmlLang: "pl", locale: "pl_PL", code: "PL", name: "Polski", flag: "🇵🇱" },
    ch: { htmlLang: "zh-CN", locale: "zh_CN", code: "中文", name: "中文", flag: "🇨🇳" },
  };

  const messages = {
    pt: {
      "meta.title": "clojure-native — Clojure compilado. Sem JVM.",
      "meta.description":
        "clojure-native compila um subconjunto documentado de Clojure em executáveis nativos autônomos — sem JVM em tempo de execução.",
      "a11y.skip": "Pular para o conteúdo",
      "a11y.mainNav": "Navegação principal",
      "a11y.footerNav": "Links do rodapé",
      "a11y.menuOpen": "Abrir menu",
      "a11y.menuClose": "Fechar menu",
      "a11y.home": "clojure-native — início",
      "a11y.heroVisual": "Exemplo de compilação de Clojure para um executável nativo",
      "a11y.proof": "Tecnologias e características principais",
      "a11y.requirements": "Requisitos",
      "language.label": "Idioma",
      "nav.project": "O projeto",
      "nav.pipeline": "Pipeline",
      "nav.features": "Recursos",
      "nav.benchmarks": "Benchmarks",
      "nav.http": "Servidor HTTP",
      "nav.start": "Começar",
      "nav.libraries": "Bibliotecas",
      "nav.github": "GitHub",
      "hero.eyebrow": "Compilação nativa experimental",
      "hero.titleHtml": "Clojure, <span class=\"accent\">compilado.</span> Sem JVM.",
      "hero.descriptionHtml":
        "<strong>clojure-native</strong> transforma um subconjunto documentado de Clojure em executáveis nativos autônomos, usando Rust, Cranelift e um runtime C compacto.",
      "hero.primaryCta": "Compilar o primeiro programa",
      "hero.source": "Ver código-fonte",
      "hero.codeComment": ";; código Clojure",
      "hero.status": "executável pronto · JVM 0%",
      "proof.noJvm": "Sem JVM em runtime",
      "proof.cranelift": "Codegen Cranelift",
      "proof.gc": "GC preciso",
      "proof.open": "Open source",
      "project.kicker": "Por que existe",
      "project.quoteHtml":
        "A expressividade de Clojure, explorando um caminho <span>inteiramente nativo.</span>",
      "project.binaryTitle": "Binário autônomo",
      "project.binaryBody":
        "O objeto gerado pelo Cranelift é linkado ao runtime C embutido. O programa final não depende da JVM para executar.",
      "project.scopeTitle": "Escopo explícito",
      "project.scopeBody":
        "Compatibilidade, limites e decisões arquiteturais são documentados como parte do produto — sem prometer uma implementação completa.",
      "project.runtimeTitle": "Runtime enxuto",
      "project.runtimeBody":
        "Valores tagueados, coleções persistentes e GC mark-sweep preciso em um runtime C compacto, single-thread e não móvel.",
      "project.labTitle": "Laboratório aberto",
      "project.labBody":
        "Implementação, testes de conformidade, benchmarks e ADRs vivem no mesmo repositório para tornar a evolução verificável.",
      "pipeline.kicker": "Do texto à máquina",
      "pipeline.title": "Um pipeline pequeno. Cada etapa visível.",
      "pipeline.lead":
        "A CLI reúne leitura, interpretação e compilação antecipada. No caminho nativo, o código atravessa quatro camadas bem definidas.",
      "pipeline.input": "Entrada",
      "pipeline.readerBody":
        "Transforma o fonte em forms com spans, macros de leitura, Unicode e diagnósticos determinísticos.",
      "pipeline.semantics": "Semântica",
      "pipeline.analyzerBody":
        "Expande as macros de core suportadas e resolve funções, closures, records, protocolos e controle de fluxo.",
      "pipeline.code": "Código",
      "pipeline.craneliftBody":
        "Emite código de máquina com fast paths nativos para fixnums e acesso direto à shadow stack de roots.",
      "pipeline.output": "Saída",
      "pipeline.linkerTitle": "Linker nativo",
      "pipeline.linkerBody":
        "Combina o objeto gerado com o runtime C e entrega um executável para a plataforma host.",
      "features.kicker": "O que já funciona",
      "features.title": "Mais do que um experimento de “hello world”.",
      "features.lead":
        "Um recorte crescente da linguagem, acompanhado por testes executáveis e documentação de compatibilidade.",
      "features.memoryTag": "Memória gerenciada",
      "features.memoryTitle": "GC preciso com shadow stack de roots",
      "features.memoryBody":
        "Mark-sweep não móvel e single-thread, com loads e stores de roots emitidos diretamente no código gerado.",
      "features.collectionsTag": "Dados imutáveis",
      "features.collectionsTitle": "Coleções persistentes de verdade",
      "features.collectionsBody":
        "Vetores em trie, mapas e sets híbridos com HAMT, estruturas ordenadas em árvore rubro-negra e operações transientes.",
      "features.languageTag": "Linguagem",
      "features.functionsTitle": "Funções & closures",
      "features.functionsBody":
        "Ordem superior, aridades fixas, múltiplas e variádicas, <code>apply</code>, <code>loop/recur</code>, destructuring e macros do usuário (<code>defmacro</code>) expandidas em build-time.",
      "features.abstractionsTag": "Abstrações",
      "features.protocolsTitle": "Protocols & records",
      "features.protocolsBody":
        "<code>defrecord</code>, <code>defprotocol</code>, <code>extend-protocol</code>, multimétodos e <code>try</code>/<code>catch</code>/<code>finally</code> nativos.",
      "features.coreTitle": "Core compilado",
      "features.coreBody":
        "Cerca de 105 funções, incluindo <code>map</code>, <code>reduce</code>, <code>group-by</code>, <code>format</code> e <code>atom</code>, além de <code>clojure.string</code>, <code>set</code> e <code>walk</code>.",
      "features.integrationTag": "Integração nativa",
      "features.integrationTitle": "Módulos e HTTP em memória",
      "features.integrationBody":
        "Namespaces multi-arquivo com :require e :refer, I/O nativo de arquivos e streams e servidor HTTP com roteamento e interceptors síncronos.",
      "features.dockerTag": "Distribuição",
      "features.dockerTitle": "Imagem Docker no GitHub",
      "features.dockerBodyHtml":
        "O compilador pronto para uso em <code>ghcr.io/ewertondcsilv/clojure-compiler</code>: CLI, GCC e runtime embutidos, testado no CI e publicado como <code>edge</code> a cada merge no master e com o nome de cada tag de release. Linux amd64; dispensa Rust e o checkout do código.",
      "benchmarks.kicker": "Desempenho verificável",
      "benchmarks.title": "Nativo e JVM, caso a caso.",
      "benchmarks.lead":
        "Compare os 98 programas com a mesma carga e checksums idênticos. Escolha a suíte e alterne entre tempo, CPU e memória sem sair da página.",
      "benchmarks.suiteLabel": "Suíte",
      "benchmarks.metricLabel": "Métrica",
      "benchmarks.suiteTabs": "Selecionar suíte",
      "benchmarks.metricTabs": "Selecionar métrica",
      "benchmarks.cormen": "Cormen / CLRS",
      "benchmarks.cracking": "Cracking",
      "benchmarks.exercism": "Exercism",
      "benchmarks.wall": "Tempo",
      "benchmarks.cpu": "CPU",
      "benchmarks.memory": "Memória",
      "benchmarks.summaryWall": "tempo total · nativo / JVM",
      "benchmarks.summaryCpu": "CPU total · nativo / JVM",
      "benchmarks.summaryMemory": "RSS mediano · nativo / JVM",
      "benchmarks.altWall":
        "Comparação de tempo da suíte {suite} entre o executável nativo e Clojure/JVM",
      "benchmarks.altCpu":
        "Comparação de CPU da suíte {suite} entre o executável nativo e Clojure/JVM",
      "benchmarks.altMemory":
        "Comparação de memória da suíte {suite} entre o executável nativo e Clojure/JVM",
      "benchmarks.captionWall":
        "Verde favorece o nativo; laranja favorece a JVM. A linha central marca a paridade e a escala é logarítmica.",
      "benchmarks.captionCpu":
        "A razão de CPU total usa a mesma linha de paridade: direita favorece o nativo, esquerda favorece a JVM.",
      "benchmarks.captionMemory":
        "Azul representa o nativo e roxo representa Clojure/JVM. Os pontos mostram RSS absoluto em MiB, em escala logarítmica.",
      "benchmarks.openReport": "Abrir relatório completo",
      "benchmarks.openCsv": "Ver CSV",
      "http.kicker": "Servidor HTTP",
      "http.title": "Um servidor Clojure real, nativo e na JVM.",
      "http.lead":
        "Além dos programas de benchmark, o compilador já executa um servidor HTTP: o exemplo de UI dirigida pelo servidor envia telas Flutter como mensagens Protocol Buffers. O mesmo server.clj roda compilado em nativo e na Clojure/JVM, sem mudar uma linha.",
      "http.step1Label": "Equivalência",
      "http.step1Title": "Mesmas respostas",
      "http.step1Body":
        "Antes de medir, um gate compara status, cabeçalhos e corpo byte a byte em todas as rotas e decodifica as telas com protoc.",
      "http.step2Label": "Isolamento",
      "http.step2Title": "Memória limitada",
      "http.step2Body":
        "Cada servidor roda no próprio scope systemd, com 1 GiB, sem swap e em núcleos fixos; o gerador de carga usa outros núcleos.",
      "http.step3Label": "Medição",
      "http.step3Title": "Rodadas pareadas",
      "http.step3Body":
        "Cinco rodadas de 30 s a 32 conexões em ordem alternada e uma varredura de 1 a 128 conexões. OOM, swap ou payload alterado invalidam a execução.",
      "http.step4Label": "Automação",
      "http.step4Title": "Um comando",
      "http.step4Body":
        "make http-benchmark-page-refresh mede, publica o CSV e gera os gráficos e os números desta página.",
      "http.resultsKicker": "Resultados parciais",
      "http.resultsTitle": "Menos CPU e memória. Cauda de latência ainda maior.",
      "http.resultsLead":
        "Medianas das rodadas válidas. Nos gráficos, verde favorece o nativo e laranja favorece a JVM.",
      "http.summaryCpu": "CPU por requisição · nativo / JVM",
      "http.summaryMemory": "pico de memória anônima · nativo / JVM",
      "http.summaryStartup": "até a primeira resposta Protobuf · nativo / JVM",
      "http.summaryThroughput": "requisições/s a 32 conexões · nativo / JVM",
      "http.altEfficiency":
        "Eficiência a 32 conexões: CPU por requisição, memória, startup, vazão e P99 do nativo e da JVM",
      "http.captionEfficiency":
        "Cada métrica tem a própria escala; o número à direita é a razão JVM/nativo.",
      "http.altThroughput":
        "Requisições por segundo do nativo e da JVM com 1, 8, 32 e 128 conexões",
      "http.captionThroughput": "Vazão por número de conexões simultâneas.",
      "http.altLatency": "Latência P99 do nativo e da JVM com 1, 8, 32 e 128 conexões",
      "http.captionLatency": "Latência P99 por número de conexões simultâneas.",
      "http.note":
        "O nativo usa uma thread e cerca de 82% menos CPU por requisição; a JVM usa 1,4 núcleo. O nativo lidera a vazão em todas as concorrências medidas, 289% acima da JVM com 32 conexões. Com 32 conexões, o P99 do nativo (0,5 ms) fica abaixo do da JVM (2,2 ms) em todas as rodadas. Resultados parciais: uma máquina (Ryzen 5 8600G), loopback, carga fechada com wrk e um único workload; não são uma promessa de custo em produção.",
      "http.openReport": "Abrir resultados e metodologia",
      "benchmarks.chartTitle": "{suite} · {metric}",
      "benchmarks.legendLabel": "Legenda do gráfico",
      "benchmarks.legendNativeFaster": "Nativo mais rápido",
      "benchmarks.legendJvmFaster": "JVM mais rápida",
      "benchmarks.legendNative": "Nativo",
      "benchmarks.legendJvm": "Clojure/JVM",
      "benchmarks.fullscreenOpen": "Exibir gráfico em tela cheia",
      "benchmarks.fullscreenClose": "Sair da tela cheia",
      "honesty.label": "Experimental por design",
      "honesty.bodyHtml":
        "<strong>Este projeto ainda não é um substituto para Clojure/JVM.</strong> Interop Java, regex, bignums, sequências lazy, concorrência e resolução geral de dependências continuam fora do caminho nativo. Fontes multi-arquivo e macros do usuário já são compiladas estaticamente.",
      "honesty.status": "v{release} · em evolução",
      "start.kicker": "Comece em minutos",
      "start.title": "Do clone ao binário nativo.",
      "start.lead":
        "Compile a CLI em modo release e transforme qualquer exemplo compatível em um executável autônomo para a sua plataforma host.",
      "start.cCompiler": "Compilador C",
      "code.terminal": "terminal",
      "code.copy": "copiar",
      "code.copied": "copiado",
      "code.select": "selecione o código",
      "code.step1": "# 1. Obtenha o projeto",
      "code.step2": "# 2. Compile a CLI",
      "code.step3": "# 3. Gere e execute um binário",
      "stats.kicker": "Evolução mensurável",
      "stats.title": "Compatibilidade testada, não presumida.",
      "stats.lead":
        "A matriz de conformidade registra recursos entregues, lacunas conhecidas e itens ainda em inventário — tudo verificável offline.",
      "stats.cases": "casos na matriz A–E",
      "stats.active": "ATIVOS",
      "stats.behaviors": "comportamentos implementados",
      "stats.benchmarks": "benchmarks de algoritmos",
      "stats.jvm": "no runtime do binário",
      "stats.note": "números documentados no repositório · versão {release}",
      "cta.title": "Explore. Compile. Contribua.",
      "cta.body":
        "O código, as especificações, os benchmarks e as decisões arquiteturais estão abertos. Veja o estado atual e ajude a construir o próximo passo.",
      "cta.button": "Abrir no GitHub",
      "footer.note": "Projeto experimental sob licenças MIT ou Apache-2.0 ·",
      "footer.docs": "Documentação",
      "footer.specs": "Especificações",
      "footer.benchmarks": "Benchmarks",
      "footer.issues": "Issues",
      "libs.metaTitle": "Bibliotecas compatíveis — clojure-native",
      "libs.metaDescription": "Quais bibliotecas Clojure de terceiros o clojure-native já compila do código-fonte para executáveis nativos com saída idêntica à JVM.",
      "libs.kicker": "Compêndio de bibliotecas externas",
      "libs.titleHtml": "Bibliotecas do ecossistema, <span class=\"accent\">compiladas para nativo.</span>",
      "libs.lead": "15 bibliotecas de terceiros compilam a partir do código-fonte upstream em executáveis nativos, e o programa smoke de cada uma imprime exatamente a mesma saída que na JVM.",
      "libs.statLibs": "bibliotecas com saída idêntica à JVM",
      "libs.statProjects": "projetos medidos no compêndio",
      "libs.statDiffs": "diferenças de saída frente ao Clojure 1.12.5 na JVM",
      "libs.tableKicker": "Suporte confirmado",
      "libs.tableTitle": "Do código-fonte upstream ao binário nativo.",
      "libs.tableLead": "Cada cartão é um programa smoke que requer os namespaces listados e imprime o resultado de chamadas reais à biblioteca. O clojure-native compila o programa junto com o código-fonte da biblioteca; a saída do binário é comparada byte a byte com a do mesmo programa na JVM.",
      "libs.colNamespaces": "Namespaces exercitados",
      "libs.colCommit": "Commit upstream",
      "libs.colBinary": "Binário",
      "libs.same": "idêntica à JVM",
      "libs.cat.unify": "Unificação",
      "libs.cat.formats": "Formatos de dados",
      "libs.cat.trees": "Árvores e zippers",
      "libs.cat.errors": "Tratamento de erros",
      "libs.cat.printing": "Pretty-printing",
      "libs.cat.text": "Texto e inflexões",
      "libs.cat.math": "Matemática",
      "libs.cat.regex": "Expressões regulares",
      "libs.cat.code": "Leitura de código",
      "libs.cat.validation": "Validação de dados",
      "libs.cat.testing": "Testes por propriedade",
      "libs.methodLabel": "Como medimos",
      "libs.methodBodyHtml": "<strong>Os 50 projetos do compêndio foram recompilados com o binário desta release.</strong> Cada build tem limite de 2 GiB de memória e 300 s; cada executável, 120 s. A referência é <code>clojure.main</code> na JVM com Clojure 1.12.5. Um smoke exercita a API principal da biblioteca; ele não substitui a suíte de testes completa dela. Funções que dependem de classes Java fora do interop suportado podem não compilar.",
      "libs.methodStatus": "50 builds · 15 aprovados",
      "libs.blockedKicker": "Ainda não compilam",
      "libs.blockedTitle": "35 projetos com um bloqueio identificado.",
      "libs.blockedLead": "O primeiro diagnóstico de cada build mostra o que falta: interop com classes do host, formas de deftype, macros que dependem do compilador da JVM ou funções do core ainda ausentes.",
      "libs.ctaLibraries": "Ver as 15 bibliotecas",
      "libs.codeComment": ";; smoke da biblioteca",
      "libs.visualStatus": "saída idêntica à JVM · 15 de 15",
      "libs.proofSource": "Código-fonte upstream",
      "libs.proofBytes": "Saída byte a byte",
      "libs.proofJvm": "Clojure 1.12.5 na JVM",
      "libs.proofProjects": "50 projetos medidos",
      "libs.statBlocked": "projetos com o bloqueio mapeado",
      "libs.group.host": "Interop com classes e métodos Java",
      "libs.group.macro": "Expansão de macros em tempo de build",
      "libs.group.types": "Tipos, protocolos e deftype",
      "libs.group.core": "Funções e símbolos ainda ausentes",
      "libs.group.reader": "Leitor e expressões regulares",
      "libs.group.optional": "Dependência opcional fora do source-path",
      "libs.ctaTitle": "Quer ver outra biblioteca aqui?",
      "libs.ctaBody": "Abra uma issue com o nome do projeto e o primeiro diagnóstico que o clojure-native emite ao compilá-lo.",
      "libs.ctaButton": "Abrir uma issue",
    },

    es: {
      "meta.title": "clojure-native — Clojure compilado. Sin JVM.",
      "meta.description":
        "clojure-native compila un subconjunto documentado de Clojure en ejecutables nativos autónomos, sin JVM en tiempo de ejecución.",
      "a11y.skip": "Saltar al contenido",
      "a11y.mainNav": "Navegación principal",
      "a11y.footerNav": "Enlaces del pie de página",
      "a11y.menuOpen": "Abrir menú",
      "a11y.menuClose": "Cerrar menú",
      "a11y.home": "clojure-native — inicio",
      "a11y.heroVisual": "Ejemplo de compilación de Clojure a un ejecutable nativo",
      "a11y.proof": "Tecnologías y características principales",
      "a11y.requirements": "Requisitos",
      "language.label": "Idioma",
      "nav.project": "El proyecto",
      "nav.pipeline": "Pipeline",
      "nav.features": "Funciones",
      "nav.benchmarks": "Benchmarks",
      "nav.http": "Servidor HTTP",
      "nav.start": "Empezar",
      "nav.libraries": "Bibliotecas",
      "nav.github": "GitHub",
      "hero.eyebrow": "Compilación nativa experimental",
      "hero.titleHtml": "Clojure, <span class=\"accent\">compilado.</span> Sin JVM.",
      "hero.descriptionHtml":
        "<strong>clojure-native</strong> transforma un subconjunto documentado de Clojure en ejecutables nativos autónomos con Rust, Cranelift y un runtime C compacto.",
      "hero.primaryCta": "Compilar el primer programa",
      "hero.source": "Ver código fuente",
      "hero.codeComment": ";; código Clojure",
      "hero.status": "ejecutable listo · JVM 0%",
      "proof.noJvm": "Sin JVM en runtime",
      "proof.cranelift": "Codegen Cranelift",
      "proof.gc": "GC preciso",
      "proof.open": "Código abierto",
      "project.kicker": "Por qué existe",
      "project.quoteHtml":
        "La expresividad de Clojure, explorando un camino <span>completamente nativo.</span>",
      "project.binaryTitle": "Binario autónomo",
      "project.binaryBody":
        "El objeto generado por Cranelift se enlaza con el runtime C integrado. El programa final no depende de la JVM para ejecutarse.",
      "project.scopeTitle": "Alcance explícito",
      "project.scopeBody":
        "La compatibilidad, los límites y las decisiones de arquitectura se documentan como parte del producto, sin prometer una implementación completa.",
      "project.runtimeTitle": "Runtime compacto",
      "project.runtimeBody":
        "Valores etiquetados, colecciones persistentes y GC mark-sweep preciso en un runtime C compacto, single-thread y no móvil.",
      "project.labTitle": "Laboratorio abierto",
      "project.labBody":
        "La implementación, las pruebas de conformidad, los benchmarks y los ADR conviven en el mismo repositorio para que la evolución sea verificable.",
      "pipeline.kicker": "Del texto a la máquina",
      "pipeline.title": "Un pipeline pequeño. Cada etapa visible.",
      "pipeline.lead":
        "La CLI reúne lectura, interpretación y compilación anticipada. En la ruta nativa, el código atraviesa cuatro capas bien definidas.",
      "pipeline.input": "Entrada",
      "pipeline.readerBody":
        "Convierte el código fuente en forms con spans, macros de lectura, Unicode y diagnósticos deterministas.",
      "pipeline.semantics": "Semántica",
      "pipeline.analyzerBody":
        "Expande las macros de core compatibles y resuelve funciones, closures, records, protocolos y control de flujo.",
      "pipeline.code": "Código",
      "pipeline.craneliftBody":
        "Emite código máquina con fast paths nativos para fixnums y acceso directo a la shadow stack de roots.",
      "pipeline.output": "Salida",
      "pipeline.linkerTitle": "Linker nativo",
      "pipeline.linkerBody":
        "Combina el objeto generado con el runtime C y entrega un ejecutable para la plataforma host.",
      "features.kicker": "Lo que ya funciona",
      "features.title": "Más que un experimento de “hello world”.",
      "features.lead":
        "Un subconjunto creciente del lenguaje acompañado de pruebas ejecutables y documentación de compatibilidad.",
      "features.memoryTag": "Memoria gestionada",
      "features.memoryTitle": "GC preciso con shadow stack de roots",
      "features.memoryBody":
        "Mark-sweep no móvil y single-thread, con cargas y escrituras de roots emitidas directamente en el código generado.",
      "features.collectionsTag": "Datos inmutables",
      "features.collectionsTitle": "Colecciones realmente persistentes",
      "features.collectionsBody":
        "Vectores en trie, mapas y sets híbridos con HAMT, estructuras ordenadas en árbol rojinegro y operaciones transitorias.",
      "features.languageTag": "Lenguaje",
      "features.functionsTitle": "Funciones y closures",
      "features.functionsBody":
        "Orden superior, aridades fijas, múltiples y variádicas, <code>apply</code>, <code>loop/recur</code>, destructuring y macros de usuario (<code>defmacro</code>) expandidas en tiempo de compilación.",
      "features.abstractionsTag": "Abstracciones",
      "features.protocolsTitle": "Protocols y records",
      "features.protocolsBody":
        "<code>defrecord</code>, <code>defprotocol</code>, <code>extend-protocol</code>, multimétodos y <code>try</code>/<code>catch</code>/<code>finally</code> nativos.",
      "features.coreTitle": "Core compilado",
      "features.coreBody":
        "Unas 105 funciones, entre ellas <code>map</code>, <code>reduce</code>, <code>group-by</code>, <code>format</code> y <code>atom</code>, además de <code>clojure.string</code>, <code>set</code> y <code>walk</code>.",
      "features.integrationTag": "Integración nativa",
      "features.integrationTitle": "Módulos y HTTP en memoria",
      "features.integrationBody":
        "Namespaces multiarchivo con :require y :refer, E/S nativa de archivos y streams y servidor HTTP con enrutamiento e interceptors síncronos.",
      "features.dockerTag": "Distribución",
      "features.dockerTitle": "Imagen Docker en GitHub",
      "features.dockerBodyHtml":
        "El compilador listo para usar en <code>ghcr.io/ewertondcsilv/clojure-compiler</code>: CLI, GCC y runtime incluidos, probado en CI y publicado como <code>edge</code> en cada merge a master y con el nombre de cada tag de release. Linux amd64; sin Rust ni checkout del código.",
      "benchmarks.kicker": "Rendimiento verificable",
      "benchmarks.title": "Nativo y JVM, caso por caso.",
      "benchmarks.lead":
        "Compara los 98 programas con la misma carga y checksums idénticos. Elige la suite y alterna entre tiempo, CPU y memoria sin salir de la página.",
      "benchmarks.suiteLabel": "Suite",
      "benchmarks.metricLabel": "Métrica",
      "benchmarks.suiteTabs": "Seleccionar suite",
      "benchmarks.metricTabs": "Seleccionar métrica",
      "benchmarks.cormen": "Cormen / CLRS",
      "benchmarks.cracking": "Cracking",
      "benchmarks.exercism": "Exercism",
      "benchmarks.wall": "Tiempo",
      "benchmarks.cpu": "CPU",
      "benchmarks.memory": "Memoria",
      "benchmarks.summaryWall": "tiempo total · nativo / JVM",
      "benchmarks.summaryCpu": "CPU total · nativo / JVM",
      "benchmarks.summaryMemory": "RSS mediano · nativo / JVM",
      "benchmarks.altWall":
        "Comparación de tiempo de la suite {suite} entre el ejecutable nativo y Clojure/JVM",
      "benchmarks.altCpu":
        "Comparación de CPU de la suite {suite} entre el ejecutable nativo y Clojure/JVM",
      "benchmarks.altMemory":
        "Comparación de memoria de la suite {suite} entre el ejecutable nativo y Clojure/JVM",
      "benchmarks.captionWall":
        "El verde favorece al nativo y el naranja a la JVM. La línea central marca la paridad y la escala es logarítmica.",
      "benchmarks.captionCpu":
        "La razón de CPU total usa la misma línea de paridad: la derecha favorece al nativo y la izquierda a la JVM.",
      "benchmarks.captionMemory":
        "Azul representa al nativo y morado a Clojure/JVM. Los puntos muestran RSS absoluto en MiB, en escala logarítmica.",
      "benchmarks.openReport": "Abrir informe completo",
      "benchmarks.openCsv": "Ver CSV",
      "http.kicker": "Servidor HTTP",
      "http.title": "Un servidor Clojure real, nativo y en la JVM.",
      "http.lead":
        "Además de los programas de benchmark, el compilador ya ejecuta un servidor HTTP: el ejemplo de UI dirigida por el servidor envía pantallas Flutter como mensajes Protocol Buffers. El mismo server.clj se ejecuta compilado a nativo y en Clojure/JVM, sin cambiar una línea.",
      "http.step1Label": "Equivalencia",
      "http.step1Title": "Mismas respuestas",
      "http.step1Body":
        "Antes de medir, un gate compara estado, cabeceras y cuerpo byte a byte en todas las rutas y decodifica las pantallas con protoc.",
      "http.step2Label": "Aislamiento",
      "http.step2Title": "Memoria limitada",
      "http.step2Body":
        "Cada servidor se ejecuta en su propio scope de systemd, con 1 GiB, sin swap y en núcleos fijos; el generador de carga usa otros núcleos.",
      "http.step3Label": "Medición",
      "http.step3Title": "Rondas emparejadas",
      "http.step3Body":
        "Cinco rondas de 30 s con 32 conexiones en orden alterno y un barrido de 1 a 128 conexiones. OOM, swap o un payload alterado invalidan la ejecución.",
      "http.step4Label": "Automatización",
      "http.step4Title": "Un comando",
      "http.step4Body":
        "make http-benchmark-page-refresh mide, publica el CSV y genera los gráficos y los números de esta página.",
      "http.resultsKicker": "Resultados parciales",
      "http.resultsTitle": "Menos CPU y memoria. Cola de latencia aún mayor.",
      "http.resultsLead":
        "Medianas de las rondas válidas. En los gráficos, el verde favorece al nativo y el naranja a la JVM.",
      "http.summaryCpu": "CPU por solicitud · nativo / JVM",
      "http.summaryMemory": "pico de memoria anónima · nativo / JVM",
      "http.summaryStartup": "hasta la primera respuesta Protobuf · nativo / JVM",
      "http.summaryThroughput": "solicitudes/s con 32 conexiones · nativo / JVM",
      "http.altEfficiency":
        "Eficiencia con 32 conexiones: CPU por solicitud, memoria, arranque, rendimiento y P99 del nativo y de la JVM",
      "http.captionEfficiency":
        "Cada métrica tiene su propia escala; el número de la derecha es la razón JVM/nativo.",
      "http.altThroughput":
        "Solicitudes por segundo del nativo y de la JVM con 1, 8, 32 y 128 conexiones",
      "http.captionThroughput": "Rendimiento según el número de conexiones simultáneas.",
      "http.altLatency":
        "Latencia P99 del nativo y de la JVM con 1, 8, 32 y 128 conexiones",
      "http.captionLatency": "Latencia P99 según el número de conexiones simultáneas.",
      "http.note":
        "El nativo usa un hilo y cerca de un 82% menos de CPU por solicitud; la JVM usa 1,4 núcleos. El nativo lidera el rendimiento en todas las concurrencias medidas, un 289% por encima de la JVM con 32 conexiones. Con 32 conexiones, el P99 del nativo (0,5 ms) queda por debajo del de la JVM (2,2 ms) en todas las rondas. Resultados parciales: una máquina (Ryzen 5 8600G), loopback, carga cerrada con wrk y una sola carga de trabajo; no son una promesa de costo en producción.",
      "http.openReport": "Abrir resultados y metodología",
      "benchmarks.chartTitle": "{suite} · {metric}",
      "benchmarks.legendLabel": "Leyenda del gráfico",
      "benchmarks.legendNativeFaster": "Nativo más rápido",
      "benchmarks.legendJvmFaster": "JVM más rápida",
      "benchmarks.legendNative": "Nativo",
      "benchmarks.legendJvm": "Clojure/JVM",
      "benchmarks.fullscreenOpen": "Mostrar gráfico a pantalla completa",
      "benchmarks.fullscreenClose": "Salir de pantalla completa",
      "honesty.label": "Experimental por diseño",
      "honesty.bodyHtml":
        "<strong>Este proyecto aún no sustituye a Clojure/JVM.</strong> La interoperabilidad Java, regex, bignums, secuencias lazy, concurrencia y la resolución general de dependencias siguen fuera de la ruta nativa. Las fuentes multiarchivo y las macros de usuario ya se compilan de forma estática.",
      "honesty.status": "v{release} · en evolución",
      "start.kicker": "Empieza en minutos",
      "start.title": "Del clon al binario nativo.",
      "start.lead":
        "Compila la CLI en modo release y convierte cualquier ejemplo compatible en un ejecutable autónomo para tu plataforma host.",
      "start.cCompiler": "Compilador C",
      "code.terminal": "terminal",
      "code.copy": "copiar",
      "code.copied": "copiado",
      "code.select": "selecciona el código",
      "code.step1": "# 1. Obtén el proyecto",
      "code.step2": "# 2. Compila la CLI",
      "code.step3": "# 3. Genera y ejecuta un binario",
      "stats.kicker": "Evolución medible",
      "stats.title": "Compatibilidad probada, no asumida.",
      "stats.lead":
        "La matriz de conformidad registra funciones entregadas, brechas conocidas y elementos aún en inventario; todo verificable sin conexión.",
      "stats.cases": "casos en la matriz A–E",
      "stats.active": "ACTIVOS",
      "stats.behaviors": "comportamientos implementados",
      "stats.benchmarks": "benchmarks de algoritmos",
      "stats.jvm": "en el runtime del binario",
      "stats.note": "cifras documentadas en el repositorio · versión {release}",
      "cta.title": "Explora. Compila. Contribuye.",
      "cta.body":
        "El código, las especificaciones, los benchmarks y las decisiones de arquitectura son abiertos. Consulta el estado actual y ayuda a construir el siguiente paso.",
      "cta.button": "Abrir en GitHub",
      "footer.note": "Proyecto experimental bajo licencias MIT o Apache-2.0 ·",
      "footer.docs": "Documentación",
      "footer.specs": "Especificaciones",
      "footer.benchmarks": "Benchmarks",
      "footer.issues": "Issues",
      "libs.metaTitle": "Bibliotecas compatibles — clojure-native",
      "libs.metaDescription": "Qué bibliotecas Clojure de terceros compila ya clojure-native desde el código fuente en ejecutables nativos con salida idéntica a la JVM.",
      "libs.kicker": "Compendio de bibliotecas externas",
      "libs.titleHtml": "Bibliotecas del ecosistema, <span class=\"accent\">compiladas a nativo.</span>",
      "libs.lead": "15 bibliotecas de terceros se compilan desde el código fuente upstream en ejecutables nativos, y el programa smoke de cada una imprime exactamente la misma salida que en la JVM.",
      "libs.statLibs": "bibliotecas con salida idéntica a la JVM",
      "libs.statProjects": "proyectos medidos en el compendio",
      "libs.statDiffs": "diferencias de salida frente a Clojure 1.12.5 en la JVM",
      "libs.tableKicker": "Soporte confirmado",
      "libs.tableTitle": "Del código fuente upstream al binario nativo.",
      "libs.tableLead": "Cada tarjeta es un programa smoke que requiere los namespaces indicados e imprime el resultado de llamadas reales a la biblioteca. clojure-native compila el programa junto con el código fuente de la biblioteca; la salida del binario se compara byte a byte con la del mismo programa en la JVM.",
      "libs.colNamespaces": "Namespaces ejercitados",
      "libs.colCommit": "Commit upstream",
      "libs.colBinary": "Binario",
      "libs.same": "idéntica a la JVM",
      "libs.cat.unify": "Unificación",
      "libs.cat.formats": "Formatos de datos",
      "libs.cat.trees": "Árboles y zippers",
      "libs.cat.errors": "Manejo de errores",
      "libs.cat.printing": "Pretty-printing",
      "libs.cat.text": "Texto e inflexiones",
      "libs.cat.math": "Matemáticas",
      "libs.cat.regex": "Expresiones regulares",
      "libs.cat.code": "Lectura de código",
      "libs.cat.validation": "Validación de datos",
      "libs.cat.testing": "Pruebas por propiedades",
      "libs.methodLabel": "Cómo medimos",
      "libs.methodBodyHtml": "<strong>Los 50 proyectos del compendio se recompilaron con el binario de esta release.</strong> Cada build tiene un límite de 2 GiB de memoria y 300 s; cada ejecutable, 120 s. La referencia es <code>clojure.main</code> en la JVM con Clojure 1.12.5. Un smoke ejercita la API principal de la biblioteca; no sustituye su suite de pruebas completa. Las funciones que dependen de clases Java fuera del interop soportado pueden no compilar.",
      "libs.methodStatus": "50 builds · 15 aprobados",
      "libs.blockedKicker": "Aún no compilan",
      "libs.blockedTitle": "35 proyectos con un bloqueo identificado.",
      "libs.blockedLead": "El primer diagnóstico de cada build muestra lo que falta: interop con clases del host, formas de deftype, macros que dependen del compilador de la JVM o funciones del core aún ausentes.",
      "libs.ctaLibraries": "Ver las 15 bibliotecas",
      "libs.codeComment": ";; smoke de la biblioteca",
      "libs.visualStatus": "salida idéntica a la JVM · 15 de 15",
      "libs.proofSource": "Código fuente upstream",
      "libs.proofBytes": "Salida byte a byte",
      "libs.proofJvm": "Clojure 1.12.5 en la JVM",
      "libs.proofProjects": "50 proyectos medidos",
      "libs.statBlocked": "proyectos con el bloqueo identificado",
      "libs.group.host": "Interop con clases y métodos Java",
      "libs.group.macro": "Expansión de macros en tiempo de build",
      "libs.group.types": "Tipos, protocolos y deftype",
      "libs.group.core": "Funciones y símbolos aún ausentes",
      "libs.group.reader": "Lector y expresiones regulares",
      "libs.group.optional": "Dependencia opcional fuera del source-path",
      "libs.ctaTitle": "¿Quieres ver otra biblioteca aquí?",
      "libs.ctaBody": "Abre una issue con el nombre del proyecto y el primer diagnóstico que emite clojure-native al compilarlo.",
      "libs.ctaButton": "Abrir una issue",
    },

    en: {
      "meta.title": "clojure-native — Clojure compiled. No JVM.",
      "meta.description":
        "clojure-native compiles a documented Clojure subset into standalone native executables, with no JVM at runtime.",
      "a11y.skip": "Skip to content",
      "a11y.mainNav": "Main navigation",
      "a11y.footerNav": "Footer links",
      "a11y.menuOpen": "Open menu",
      "a11y.menuClose": "Close menu",
      "a11y.home": "clojure-native — home",
      "a11y.heroVisual": "Example of compiling Clojure into a native executable",
      "a11y.proof": "Core technologies and features",
      "a11y.requirements": "Requirements",
      "language.label": "Language",
      "nav.project": "The project",
      "nav.pipeline": "Pipeline",
      "nav.features": "Features",
      "nav.benchmarks": "Benchmarks",
      "nav.http": "HTTP server",
      "nav.start": "Get started",
      "nav.libraries": "Libraries",
      "nav.github": "GitHub",
      "hero.eyebrow": "Experimental native compilation",
      "hero.titleHtml": "Clojure, <span class=\"accent\">compiled.</span> No JVM.",
      "hero.descriptionHtml":
        "<strong>clojure-native</strong> turns a documented Clojure subset into standalone native executables using Rust, Cranelift, and a compact C runtime.",
      "hero.primaryCta": "Compile your first program",
      "hero.source": "View source code",
      "hero.codeComment": ";; Clojure source",
      "hero.status": "executable ready · JVM 0%",
      "proof.noJvm": "No JVM at runtime",
      "proof.cranelift": "Cranelift codegen",
      "proof.gc": "Precise GC",
      "proof.open": "Open source",
      "project.kicker": "Why it exists",
      "project.quoteHtml":
        "Clojure's expressiveness, exploring a path that is <span>native all the way down.</span>",
      "project.binaryTitle": "Standalone binary",
      "project.binaryBody":
        "The object emitted by Cranelift is linked with the embedded C runtime. The final program does not depend on the JVM to run.",
      "project.scopeTitle": "Explicit scope",
      "project.scopeBody":
        "Compatibility, boundaries, and architecture decisions are documented as part of the product, without promising a complete implementation.",
      "project.runtimeTitle": "Lean runtime",
      "project.runtimeBody":
        "Tagged values, persistent collections, and precise mark-sweep GC in a compact, single-threaded, non-moving C runtime.",
      "project.labTitle": "Open laboratory",
      "project.labBody":
        "Implementation, conformance tests, benchmarks, and ADRs live in one repository so progress remains verifiable.",
      "pipeline.kicker": "From text to machine",
      "pipeline.title": "A small pipeline. Every stage visible.",
      "pipeline.lead":
        "The CLI brings together reading, interpretation, and ahead-of-time compilation. On the native path, code crosses four clearly defined layers.",
      "pipeline.input": "Input",
      "pipeline.readerBody":
        "Turns source into forms with spans, reader macros, Unicode support, and deterministic diagnostics.",
      "pipeline.semantics": "Semantics",
      "pipeline.analyzerBody":
        "Expands supported core macros and resolves functions, closures, records, protocols, and control flow.",
      "pipeline.code": "Code",
      "pipeline.craneliftBody":
        "Emits machine code with native fast paths for fixnums and direct access to the root shadow stack.",
      "pipeline.output": "Output",
      "pipeline.linkerTitle": "Native linker",
      "pipeline.linkerBody":
        "Combines the generated object with the C runtime and delivers an executable for the host platform.",
      "features.kicker": "What works today",
      "features.title": "More than a “hello world” experiment.",
      "features.lead":
        "A growing language subset backed by executable tests and compatibility documentation.",
      "features.memoryTag": "Managed memory",
      "features.memoryTitle": "Precise GC with a root shadow stack",
      "features.memoryBody":
        "Single-threaded, non-moving mark-sweep with root loads and stores emitted directly into generated code.",
      "features.collectionsTag": "Immutable data",
      "features.collectionsTitle": "Truly persistent collections",
      "features.collectionsBody":
        "Trie vectors, hybrid maps and sets with HAMT, ordered red-black-tree structures, and transient operations.",
      "features.languageTag": "Language",
      "features.functionsTitle": "Functions & closures",
      "features.functionsBody":
        "Higher order, fixed, multiple, and variadic arities, <code>apply</code>, <code>loop/recur</code>, destructuring, and user macros (<code>defmacro</code>) expanded at build time.",
      "features.abstractionsTag": "Abstractions",
      "features.protocolsTitle": "Protocols & records",
      "features.protocolsBody":
        "<code>defrecord</code>, <code>defprotocol</code>, <code>extend-protocol</code>, multimethods, and native <code>try</code>/<code>catch</code>/<code>finally</code>.",
      "features.coreTitle": "Compiled core",
      "features.coreBody":
        "About 105 functions including <code>map</code>, <code>reduce</code>, <code>group-by</code>, <code>format</code>, and <code>atom</code>, plus <code>clojure.string</code>, <code>set</code>, and <code>walk</code>.",
      "features.integrationTag": "Native integration",
      "features.integrationTitle": "Modules and in-memory HTTP",
      "features.integrationBody":
        "Multi-file namespaces with :require and :refer, native file and stream I/O, and an HTTP server with routing and synchronous interceptors.",
      "features.dockerTag": "Distribution",
      "features.dockerTitle": "Docker image on GitHub",
      "features.dockerBodyHtml":
        "The ready-to-use compiler at <code>ghcr.io/ewertondcsilv/clojure-compiler</code>: CLI, GCC and embedded runtime, tested in CI and published as <code>edge</code> on every master merge and under each release tag. Linux amd64; no Rust toolchain or source checkout needed.",
      "benchmarks.kicker": "Verifiable performance",
      "benchmarks.title": "Native and JVM, case by case.",
      "benchmarks.lead":
        "Compare all 98 programs under the same load with matching checksums. Choose a suite and switch between wall time, CPU, and memory without leaving the page.",
      "benchmarks.suiteLabel": "Suite",
      "benchmarks.metricLabel": "Metric",
      "benchmarks.suiteTabs": "Select benchmark suite",
      "benchmarks.metricTabs": "Select benchmark metric",
      "benchmarks.cormen": "Cormen / CLRS",
      "benchmarks.cracking": "Cracking",
      "benchmarks.exercism": "Exercism",
      "benchmarks.wall": "Wall time",
      "benchmarks.cpu": "CPU",
      "benchmarks.memory": "Memory",
      "benchmarks.summaryWall": "total wall time · native / JVM",
      "benchmarks.summaryCpu": "total CPU · native / JVM",
      "benchmarks.summaryMemory": "median RSS · native / JVM",
      "benchmarks.altWall":
        "Wall-time comparison for the {suite} suite between the native executable and Clojure/JVM",
      "benchmarks.altCpu":
        "CPU comparison for the {suite} suite between the native executable and Clojure/JVM",
      "benchmarks.altMemory":
        "Memory comparison for the {suite} suite between the native executable and Clojure/JVM",
      "benchmarks.captionWall":
        "Green favors native; orange favors the JVM. The center line marks parity and the scale is logarithmic.",
      "benchmarks.captionCpu":
        "Total CPU uses the same parity line: right favors native, while left favors the JVM.",
      "benchmarks.captionMemory":
        "Blue represents native and purple represents Clojure/JVM. Points show absolute RSS in MiB on a logarithmic scale.",
      "benchmarks.openReport": "Open full report",
      "benchmarks.openCsv": "View CSV",
      "http.kicker": "HTTP server",
      "http.title": "A real Clojure server, native and on the JVM.",
      "http.lead":
        "Beyond the benchmark programs, the compiler already runs an HTTP server: the server-driven UI example sends Flutter screens as Protocol Buffers messages. The same server.clj runs compiled natively and on Clojure/JVM without changing a line.",
      "http.step1Label": "Equivalence",
      "http.step1Title": "Same responses",
      "http.step1Body":
        "Before measuring, a gate compares status, headers and body byte for byte on every route and decodes the screens with protoc.",
      "http.step2Label": "Isolation",
      "http.step2Title": "Bounded memory",
      "http.step2Body":
        "Each server runs in its own systemd scope with 1 GiB, no swap and pinned cores; the load generator uses other cores.",
      "http.step3Label": "Measurement",
      "http.step3Title": "Paired rounds",
      "http.step3Body":
        "Five 30 s rounds at 32 connections in alternating order and a sweep from 1 to 128 connections. An OOM, swap or changed payload invalidates the run.",
      "http.step4Label": "Automation",
      "http.step4Title": "One command",
      "http.step4Body":
        "make http-benchmark-page-refresh measures, publishes the CSV and generates the charts and numbers on this page.",
      "http.resultsKicker": "Partial results",
      "http.resultsTitle": "Less CPU and memory. A longer latency tail.",
      "http.resultsLead":
        "Medians of the valid rounds. In the charts, green favours native and orange favours the JVM.",
      "http.summaryCpu": "CPU per request · native / JVM",
      "http.summaryMemory": "peak anonymous memory · native / JVM",
      "http.summaryStartup": "to the first Protobuf response · native / JVM",
      "http.summaryThroughput": "requests/s at 32 connections · native / JVM",
      "http.altEfficiency":
        "Efficiency at 32 connections: CPU per request, memory, startup, throughput and P99 of native and JVM",
      "http.captionEfficiency":
        "Each metric has its own scale; the number on the right is the JVM/native ratio.",
      "http.altThroughput":
        "Requests per second of native and JVM at 1, 8, 32 and 128 connections",
      "http.captionThroughput": "Throughput by number of concurrent connections.",
      "http.altLatency": "P99 latency of native and JVM at 1, 8, 32 and 128 connections",
      "http.captionLatency": "P99 latency by number of concurrent connections.",
      "http.note":
        "The native server uses one thread and about 82% less CPU per request; the JVM uses 1.4 cores. Native leads throughput at every measured concurrency, 289% above the JVM at 32 connections. At 32 connections the native P99 (0.5 ms) is below the JVM's (2.2 ms) in every round. Partial results: one machine (Ryzen 5 8600G), loopback, closed-loop load with wrk and a single workload; they are not a promise of production cost.",
      "http.openReport": "Open results and methodology",
      "benchmarks.chartTitle": "{suite} · {metric}",
      "benchmarks.legendLabel": "Chart legend",
      "benchmarks.legendNativeFaster": "Native faster",
      "benchmarks.legendJvmFaster": "JVM faster",
      "benchmarks.legendNative": "Native",
      "benchmarks.legendJvm": "Clojure/JVM",
      "benchmarks.fullscreenOpen": "View chart in fullscreen",
      "benchmarks.fullscreenClose": "Exit fullscreen",
      "honesty.label": "Experimental by design",
      "honesty.bodyHtml":
        "<strong>This project is not yet a replacement for Clojure/JVM.</strong> Java interop, regex, bignums, lazy sequences, concurrency, and general dependency resolution remain outside the native path. Multi-file sources and user macros already compile statically.",
      "honesty.status": "v{release} · evolving",
      "start.kicker": "Start in minutes",
      "start.title": "From clone to native binary.",
      "start.lead":
        "Build the CLI in release mode and turn any compatible example into a standalone executable for your host platform.",
      "start.cCompiler": "C compiler",
      "code.terminal": "terminal",
      "code.copy": "copy",
      "code.copied": "copied",
      "code.select": "select the code",
      "code.step1": "# 1. Get the project",
      "code.step2": "# 2. Build the CLI",
      "code.step3": "# 3. Build and run a binary",
      "stats.kicker": "Measurable progress",
      "stats.title": "Compatibility tested, not assumed.",
      "stats.lead":
        "The conformance matrix records delivered features, known gaps, and items still under inventory — all verifiable offline.",
      "stats.cases": "cases in the A–E matrix",
      "stats.active": "ACTIVE",
      "stats.behaviors": "implemented behaviors",
      "stats.benchmarks": "algorithm benchmarks",
      "stats.jvm": "in the binary runtime",
      "stats.note": "numbers documented in the repository · version {release}",
      "cta.title": "Explore. Compile. Contribute.",
      "cta.body":
        "The code, specifications, benchmarks, and architecture decisions are open. See the current status and help build the next step.",
      "cta.button": "Open on GitHub",
      "footer.note": "Experimental project under MIT or Apache-2.0 licenses ·",
      "footer.docs": "Documentation",
      "footer.specs": "Specifications",
      "footer.benchmarks": "Benchmarks",
      "footer.issues": "Issues",
      "libs.metaTitle": "Supported libraries — clojure-native",
      "libs.metaDescription": "Which third-party Clojure libraries clojure-native already compiles from source into native executables whose output matches the JVM.",
      "libs.kicker": "External library compendium",
      "libs.titleHtml": "Ecosystem libraries, <span class=\"accent\">compiled to native code.</span>",
      "libs.lead": "15 third-party libraries compile from their upstream source into native executables, and each one's smoke program prints exactly the same output as on the JVM.",
      "libs.statLibs": "libraries whose output matches the JVM",
      "libs.statProjects": "projects measured in the compendium",
      "libs.statDiffs": "output differences against Clojure 1.12.5 on the JVM",
      "libs.tableKicker": "Confirmed support",
      "libs.tableTitle": "From upstream source to a native binary.",
      "libs.tableLead": "Each card is a smoke program that requires the listed namespaces and prints the result of real calls into the library. clojure-native compiles the program together with the library's source; the binary's output is compared byte for byte with the same program on the JVM.",
      "libs.colNamespaces": "Namespaces exercised",
      "libs.colCommit": "Upstream commit",
      "libs.colBinary": "Binary",
      "libs.same": "same as the JVM",
      "libs.cat.unify": "Unification",
      "libs.cat.formats": "Data formats",
      "libs.cat.trees": "Trees and zippers",
      "libs.cat.errors": "Error handling",
      "libs.cat.printing": "Pretty-printing",
      "libs.cat.text": "Text and inflections",
      "libs.cat.math": "Mathematics",
      "libs.cat.regex": "Regular expressions",
      "libs.cat.code": "Code reading",
      "libs.cat.validation": "Data validation",
      "libs.cat.testing": "Property-based testing",
      "libs.methodLabel": "How we measured",
      "libs.methodBodyHtml": "<strong>All 50 compendium projects were rebuilt with this release's binary.</strong> Each build is limited to 2 GiB of memory and 300 s; each executable to 120 s. The reference is <code>clojure.main</code> on the JVM with Clojure 1.12.5. A smoke program exercises the library's main API; it does not replace the library's full test suite. Functions that depend on Java classes outside the supported interop may not compile.",
      "libs.methodStatus": "50 builds · 15 passed",
      "libs.blockedKicker": "Not compiling yet",
      "libs.blockedTitle": "35 projects with an identified blocker.",
      "libs.blockedLead": "The first diagnostic of each build shows what is missing: interop with host classes, deftype forms, macros that depend on the JVM compiler, or core functions not yet implemented.",
      "libs.ctaLibraries": "See the 15 libraries",
      "libs.codeComment": ";; library smoke test",
      "libs.visualStatus": "output matches the JVM · 15 of 15",
      "libs.proofSource": "Upstream source",
      "libs.proofBytes": "Byte-for-byte output",
      "libs.proofJvm": "Clojure 1.12.5 on the JVM",
      "libs.proofProjects": "50 projects measured",
      "libs.statBlocked": "projects with a mapped blocker",
      "libs.group.host": "Interop with Java classes and methods",
      "libs.group.macro": "Macro expansion at build time",
      "libs.group.types": "Types, protocols and deftype",
      "libs.group.core": "Functions and symbols not yet available",
      "libs.group.reader": "Reader and regular expressions",
      "libs.group.optional": "Optional dependency outside the source path",
      "libs.ctaTitle": "Want another library on this list?",
      "libs.ctaBody": "Open an issue with the project's name and the first diagnostic clojure-native reports when building it.",
      "libs.ctaButton": "Open an issue",
    },

    fr: {
      "meta.title": "clojure-native — Clojure compilé. Sans JVM.",
      "meta.description":
        "clojure-native compile un sous-ensemble documenté de Clojure en exécutables natifs autonomes, sans JVM à l'exécution.",
      "a11y.skip": "Aller au contenu",
      "a11y.mainNav": "Navigation principale",
      "a11y.footerNav": "Liens de pied de page",
      "a11y.menuOpen": "Ouvrir le menu",
      "a11y.menuClose": "Fermer le menu",
      "a11y.home": "clojure-native — accueil",
      "a11y.heroVisual": "Exemple de compilation de Clojure en exécutable natif",
      "a11y.proof": "Technologies et caractéristiques principales",
      "a11y.requirements": "Prérequis",
      "language.label": "Langue",
      "nav.project": "Le projet",
      "nav.pipeline": "Pipeline",
      "nav.features": "Fonctions",
      "nav.benchmarks": "Benchmarks",
      "nav.http": "Serveur HTTP",
      "nav.start": "Démarrer",
      "nav.libraries": "Bibliothèques",
      "nav.github": "GitHub",
      "hero.eyebrow": "Compilation native expérimentale",
      "hero.titleHtml": "Clojure, <span class=\"accent\">compilé.</span> Sans JVM.",
      "hero.descriptionHtml":
        "<strong>clojure-native</strong> transforme un sous-ensemble documenté de Clojure en exécutables natifs autonomes avec Rust, Cranelift et un runtime C compact.",
      "hero.primaryCta": "Compiler le premier programme",
      "hero.source": "Voir le code source",
      "hero.codeComment": ";; code Clojure",
      "hero.status": "exécutable prêt · JVM 0 %",
      "proof.noJvm": "Sans JVM à l'exécution",
      "proof.cranelift": "Codegen Cranelift",
      "proof.gc": "GC précis",
      "proof.open": "Open source",
      "project.kicker": "Pourquoi il existe",
      "project.quoteHtml":
        "L'expressivité de Clojure, en explorant une voie <span>entièrement native.</span>",
      "project.binaryTitle": "Binaire autonome",
      "project.binaryBody":
        "L'objet généré par Cranelift est lié au runtime C intégré. Le programme final ne dépend pas de la JVM pour s'exécuter.",
      "project.scopeTitle": "Périmètre explicite",
      "project.scopeBody":
        "La compatibilité, les limites et les décisions d'architecture font partie de la documentation du produit, sans promettre une implémentation complète.",
      "project.runtimeTitle": "Runtime compact",
      "project.runtimeBody":
        "Valeurs taguées, collections persistantes et GC mark-sweep précis dans un runtime C compact, mono-thread et non mobile.",
      "project.labTitle": "Laboratoire ouvert",
      "project.labBody":
        "Implémentation, tests de conformité, benchmarks et ADR sont réunis dans le même dépôt pour rendre l'évolution vérifiable.",
      "pipeline.kicker": "Du texte à la machine",
      "pipeline.title": "Un petit pipeline. Chaque étape visible.",
      "pipeline.lead":
        "La CLI réunit lecture, interprétation et compilation anticipée. Sur la voie native, le code traverse quatre couches clairement définies.",
      "pipeline.input": "Entrée",
      "pipeline.readerBody":
        "Transforme la source en forms avec spans, macros de lecture, Unicode et diagnostics déterministes.",
      "pipeline.semantics": "Sémantique",
      "pipeline.analyzerBody":
        "Développe les macros de core prises en charge et résout fonctions, closures, records, protocoles et flux de contrôle.",
      "pipeline.code": "Code",
      "pipeline.craneliftBody":
        "Émet du code machine avec des fast paths natifs pour les fixnums et un accès direct à la shadow stack des roots.",
      "pipeline.output": "Sortie",
      "pipeline.linkerTitle": "Linker natif",
      "pipeline.linkerBody":
        "Combine l'objet généré avec le runtime C et produit un exécutable pour la plateforme hôte.",
      "features.kicker": "Ce qui fonctionne déjà",
      "features.title": "Plus qu'une expérience « hello world ».",
      "features.lead":
        "Un sous-ensemble croissant du langage, accompagné de tests exécutables et d'une documentation de compatibilité.",
      "features.memoryTag": "Mémoire gérée",
      "features.memoryTitle": "GC précis avec shadow stack de roots",
      "features.memoryBody":
        "Mark-sweep non mobile et mono-thread, avec chargements et écritures de roots émis directement dans le code généré.",
      "features.collectionsTag": "Données immuables",
      "features.collectionsTitle": "De vraies collections persistantes",
      "features.collectionsBody":
        "Vecteurs en trie, maps et sets hybrides avec HAMT, structures ordonnées en arbre rouge-noir et opérations transitoires.",
      "features.languageTag": "Langage",
      "features.functionsTitle": "Fonctions et closures",
      "features.functionsBody":
        "Ordre supérieur, arités fixes, multiples et variadiques, <code>apply</code>, <code>loop/recur</code>, déstructuration et macros utilisateur (<code>defmacro</code>) développées à la compilation.",
      "features.abstractionsTag": "Abstractions",
      "features.protocolsTitle": "Protocols et records",
      "features.protocolsBody":
        "<code>defrecord</code>, <code>defprotocol</code>, <code>extend-protocol</code>, multiméthodes et <code>try</code>/<code>catch</code>/<code>finally</code> natifs.",
      "features.coreTitle": "Core compilé",
      "features.coreBody":
        "Environ 105 fonctions, dont <code>map</code>, <code>reduce</code>, <code>group-by</code>, <code>format</code> et <code>atom</code>, plus <code>clojure.string</code>, <code>set</code> et <code>walk</code>.",
      "features.integrationTag": "Intégration native",
      "features.integrationTitle": "Modules et HTTP en mémoire",
      "features.integrationBody":
        "Namespaces multi-fichiers avec :require et :refer, E/S natives de fichiers et de flux et serveur HTTP avec routage et interceptors synchrones.",
      "features.dockerTag": "Distribution",
      "features.dockerTitle": "Image Docker sur GitHub",
      "features.dockerBodyHtml":
        "Le compilateur prêt à l’emploi sur <code>ghcr.io/ewertondcsilv/clojure-compiler</code> : CLI, GCC et runtime intégrés, testé en CI et publié en <code>edge</code> à chaque fusion sur master et sous le nom de chaque tag de release. Linux amd64 ; ni Rust ni checkout du code nécessaires.",
      "benchmarks.kicker": "Performance vérifiable",
      "benchmarks.title": "Natif et JVM, cas par cas.",
      "benchmarks.lead":
        "Comparez les 98 programmes avec la même charge et des checksums identiques. Choisissez une suite et alternez entre temps d’exécution, CPU et mémoire sans quitter la page.",
      "benchmarks.suiteLabel": "Suite",
      "benchmarks.metricLabel": "Métrique",
      "benchmarks.suiteTabs": "Sélectionner la suite",
      "benchmarks.metricTabs": "Sélectionner la métrique",
      "benchmarks.cormen": "Cormen / CLRS",
      "benchmarks.cracking": "Cracking",
      "benchmarks.exercism": "Exercism",
      "benchmarks.wall": "Temps",
      "benchmarks.cpu": "CPU",
      "benchmarks.memory": "Mémoire",
      "benchmarks.summaryWall": "temps total · natif / JVM",
      "benchmarks.summaryCpu": "CPU total · natif / JVM",
      "benchmarks.summaryMemory": "RSS médian · natif / JVM",
      "benchmarks.altWall":
        "Comparaison du temps de la suite {suite} entre l'exécutable natif et Clojure/JVM",
      "benchmarks.altCpu":
        "Comparaison CPU de la suite {suite} entre l'exécutable natif et Clojure/JVM",
      "benchmarks.altMemory":
        "Comparaison mémoire de la suite {suite} entre l'exécutable natif et Clojure/JVM",
      "benchmarks.captionWall":
        "Le vert favorise le natif et l'orange la JVM. La ligne centrale marque la parité et l'échelle est logarithmique.",
      "benchmarks.captionCpu":
        "Le CPU total utilise la même ligne de parité : la droite favorise le natif, la gauche la JVM.",
      "benchmarks.captionMemory":
        "Le bleu représente le natif et le violet Clojure/JVM. Les points indiquent le RSS absolu en MiB sur une échelle logarithmique.",
      "benchmarks.openReport": "Ouvrir le rapport complet",
      "benchmarks.openCsv": "Voir le CSV",
      "http.kicker": "Serveur HTTP",
      "http.title": "Un vrai serveur Clojure, en natif et sur la JVM.",
      "http.lead":
        "Au-delà des programmes de benchmark, le compilateur exécute déjà un serveur HTTP : l’exemple d’UI pilotée par le serveur envoie des écrans Flutter sous forme de messages Protocol Buffers. Le même server.clj tourne compilé en natif et sur Clojure/JVM, sans changer une ligne.",
      "http.step1Label": "Équivalence",
      "http.step1Title": "Mêmes réponses",
      "http.step1Body":
        "Avant toute mesure, un gate compare statut, en-têtes et corps octet par octet sur toutes les routes et décode les écrans avec protoc.",
      "http.step2Label": "Isolation",
      "http.step2Title": "Mémoire bornée",
      "http.step2Body":
        "Chaque serveur tourne dans son propre scope systemd, avec 1 Gio, sans swap et sur des cœurs fixes ; le générateur de charge utilise d’autres cœurs.",
      "http.step3Label": "Mesure",
      "http.step3Title": "Tours appariés",
      "http.step3Body":
        "Cinq tours de 30 s à 32 connexions dans un ordre alterné et un balayage de 1 à 128 connexions. Un OOM, du swap ou un payload modifié invalident l’exécution.",
      "http.step4Label": "Automatisation",
      "http.step4Title": "Une commande",
      "http.step4Body":
        "make http-benchmark-page-refresh mesure, publie le CSV et génère les graphiques et les chiffres de cette page.",
      "http.resultsKicker": "Résultats partiels",
      "http.resultsTitle": "Moins de CPU et de mémoire. Une queue de latence plus longue.",
      "http.resultsLead":
        "Médianes des tours valides. Dans les graphiques, le vert favorise le natif et l’orange la JVM.",
      "http.summaryCpu": "CPU par requête · natif / JVM",
      "http.summaryMemory": "pic de mémoire anonyme · natif / JVM",
      "http.summaryStartup": "jusqu’à la première réponse Protobuf · natif / JVM",
      "http.summaryThroughput": "requêtes/s à 32 connexions · natif / JVM",
      "http.altEfficiency":
        "Efficacité à 32 connexions : CPU par requête, mémoire, démarrage, débit et P99 du natif et de la JVM",
      "http.captionEfficiency":
        "Chaque métrique a sa propre échelle ; le nombre à droite est le rapport JVM/natif.",
      "http.altThroughput":
        "Requêtes par seconde du natif et de la JVM à 1, 8, 32 et 128 connexions",
      "http.captionThroughput": "Débit selon le nombre de connexions simultanées.",
      "http.altLatency": "Latence P99 du natif et de la JVM à 1, 8, 32 et 128 connexions",
      "http.captionLatency": "Latence P99 selon le nombre de connexions simultanées.",
      "http.note":
        "Le natif utilise un seul thread et environ 82 % de CPU en moins par requête ; la JVM utilise 1,4 cœur. Le natif mène en débit à toutes les concurrences mesurées, 289 % au-dessus de la JVM à 32 connexions. À 32 connexions, le P99 natif (0,5 ms) reste inférieur à celui de la JVM (2,2 ms) à chaque manche. Résultats partiels : une machine (Ryzen 5 8600G), loopback, charge fermée avec wrk et une seule charge de travail ; ce n’est pas une promesse de coût en production.",
      "http.openReport": "Ouvrir les résultats et la méthodologie",
      "benchmarks.chartTitle": "{suite} · {metric}",
      "benchmarks.legendLabel": "Légende du graphique",
      "benchmarks.legendNativeFaster": "Natif plus rapide",
      "benchmarks.legendJvmFaster": "JVM plus rapide",
      "benchmarks.legendNative": "Natif",
      "benchmarks.legendJvm": "Clojure/JVM",
      "benchmarks.fullscreenOpen": "Afficher le graphique en plein écran",
      "benchmarks.fullscreenClose": "Quitter le plein écran",
      "honesty.label": "Expérimental par conception",
      "honesty.bodyHtml":
        "<strong>Ce projet ne remplace pas encore Clojure/JVM.</strong> L'interop Java, les regex, les bignums, les séquences lazy, la concurrence et la résolution générale des dépendances restent hors de la voie native. Les sources multi-fichiers et les macros utilisateur sont déjà compilées statiquement.",
      "honesty.status": "v{release} · en évolution",
      "start.kicker": "Démarrez en quelques minutes",
      "start.title": "Du clone au binaire natif.",
      "start.lead":
        "Compilez la CLI en mode release et transformez tout exemple compatible en exécutable autonome pour votre plateforme hôte.",
      "start.cCompiler": "Compilateur C",
      "code.terminal": "terminal",
      "code.copy": "copier",
      "code.copied": "copié",
      "code.select": "sélectionnez le code",
      "code.step1": "# 1. Récupérez le projet",
      "code.step2": "# 2. Compilez la CLI",
      "code.step3": "# 3. Générez et exécutez un binaire",
      "stats.kicker": "Évolution mesurable",
      "stats.title": "Compatibilité testée, jamais supposée.",
      "stats.lead":
        "La matrice de conformité recense les fonctions livrées, les lacunes connues et les éléments encore en inventaire — le tout vérifiable hors ligne.",
      "stats.cases": "cas dans la matrice A–E",
      "stats.active": "ACTIFS",
      "stats.behaviors": "comportements implémentés",
      "stats.benchmarks": "benchmarks d'algorithmes",
      "stats.jvm": "dans le runtime du binaire",
      "stats.note": "chiffres documentés dans le dépôt · version {release}",
      "cta.title": "Explorez. Compilez. Contribuez.",
      "cta.body":
        "Le code, les spécifications, les benchmarks et les décisions d'architecture sont ouverts. Consultez l'état actuel et contribuez à la prochaine étape.",
      "cta.button": "Ouvrir sur GitHub",
      "footer.note": "Projet expérimental sous licences MIT ou Apache-2.0 ·",
      "footer.docs": "Documentation",
      "footer.specs": "Spécifications",
      "footer.benchmarks": "Benchmarks",
      "footer.issues": "Issues",
      "libs.metaTitle": "Bibliothèques compatibles — clojure-native",
      "libs.metaDescription": "Les bibliothèques Clojure tierces que clojure-native compile déjà depuis les sources en exécutables natifs, avec une sortie identique à la JVM.",
      "libs.kicker": "Compendium de bibliothèques externes",
      "libs.titleHtml": "Les bibliothèques de l’écosystème, <span class=\"accent\">compilées en natif.</span>",
      "libs.lead": "15 bibliothèques tierces se compilent depuis leurs sources upstream en exécutables natifs, et le programme smoke de chacune affiche exactement la même sortie que sur la JVM.",
      "libs.statLibs": "bibliothèques à la sortie identique à la JVM",
      "libs.statProjects": "projets mesurés dans le compendium",
      "libs.statDiffs": "différences de sortie face à Clojure 1.12.5 sur la JVM",
      "libs.tableKicker": "Support confirmé",
      "libs.tableTitle": "Des sources upstream au binaire natif.",
      "libs.tableLead": "Chaque carte est un programme smoke qui requiert les namespaces indiqués et affiche le résultat d’appels réels à la bibliothèque. clojure-native compile le programme avec les sources de la bibliothèque ; la sortie du binaire est comparée octet par octet à celle du même programme sur la JVM.",
      "libs.colNamespaces": "Namespaces exercés",
      "libs.colCommit": "Commit upstream",
      "libs.colBinary": "Binaire",
      "libs.same": "identique à la JVM",
      "libs.cat.unify": "Unification",
      "libs.cat.formats": "Formats de données",
      "libs.cat.trees": "Arbres et zippers",
      "libs.cat.errors": "Gestion des erreurs",
      "libs.cat.printing": "Pretty-printing",
      "libs.cat.text": "Texte et inflexions",
      "libs.cat.math": "Mathématiques",
      "libs.cat.regex": "Expressions régulières",
      "libs.cat.code": "Lecture de code",
      "libs.cat.validation": "Validation de données",
      "libs.cat.testing": "Tests par propriétés",
      "libs.methodLabel": "Méthode de mesure",
      "libs.methodBodyHtml": "<strong>Les 50 projets du compendium ont été recompilés avec le binaire de cette release.</strong> Chaque build est limité à 2 Gio de mémoire et 300 s ; chaque exécutable à 120 s. La référence est <code>clojure.main</code> sur la JVM avec Clojure 1.12.5. Un smoke exerce l’API principale de la bibliothèque ; il ne remplace pas sa suite de tests complète. Les fonctions qui dépendent de classes Java hors de l’interop prise en charge peuvent ne pas compiler.",
      "libs.methodStatus": "50 builds · 15 réussis",
      "libs.blockedKicker": "Pas encore compilées",
      "libs.blockedTitle": "35 projets avec un blocage identifié.",
      "libs.blockedLead": "Le premier diagnostic de chaque build montre ce qui manque : interop avec des classes de l’hôte, formes deftype, macros dépendant du compilateur de la JVM ou fonctions du core encore absentes.",
      "libs.ctaLibraries": "Voir les 15 bibliothèques",
      "libs.codeComment": ";; smoke de la bibliothèque",
      "libs.visualStatus": "sortie identique à la JVM · 15 sur 15",
      "libs.proofSource": "Sources upstream",
      "libs.proofBytes": "Sortie octet par octet",
      "libs.proofJvm": "Clojure 1.12.5 sur la JVM",
      "libs.proofProjects": "50 projets mesurés",
      "libs.statBlocked": "projets au blocage identifié",
      "libs.group.host": "Interop avec des classes et méthodes Java",
      "libs.group.macro": "Expansion de macros au build",
      "libs.group.types": "Types, protocoles et deftype",
      "libs.group.core": "Fonctions et symboles encore absents",
      "libs.group.reader": "Lecteur et expressions régulières",
      "libs.group.optional": "Dépendance optionnelle hors du source-path",
      "libs.ctaTitle": "Vous voulez voir une autre bibliothèque ici ?",
      "libs.ctaBody": "Ouvrez une issue avec le nom du projet et le premier diagnostic que clojure-native émet en le compilant.",
      "libs.ctaButton": "Ouvrir une issue",
    },

    ru: {
      "meta.title": "clojure-native — Clojure с нативной компиляцией. Без JVM.",
      "meta.description":
        "clojure-native компилирует документированное подмножество Clojure в автономные нативные исполняемые файлы без JVM во время выполнения.",
      "a11y.skip": "Перейти к содержимому",
      "a11y.mainNav": "Основная навигация",
      "a11y.footerNav": "Ссылки в подвале",
      "a11y.menuOpen": "Открыть меню",
      "a11y.menuClose": "Закрыть меню",
      "a11y.home": "clojure-native — главная",
      "a11y.heroVisual": "Пример компиляции Clojure в нативный исполняемый файл",
      "a11y.proof": "Основные технологии и возможности",
      "a11y.requirements": "Требования",
      "language.label": "Язык",
      "nav.project": "Проект",
      "nav.pipeline": "Конвейер",
      "nav.features": "Возможности",
      "nav.benchmarks": "Бенчмарки",
      "nav.http": "HTTP-сервер",
      "nav.start": "Начало работы",
      "nav.libraries": "Библиотеки",
      "nav.github": "GitHub",
      "hero.eyebrow": "Экспериментальная нативная компиляция",
      "hero.titleHtml": "Clojure. <span class=\"accent\">Нативно.</span> Без JVM.",
      "hero.descriptionHtml":
        "<strong>clojure-native</strong> превращает документированное подмножество Clojure в автономные нативные исполняемые файлы с помощью Rust, Cranelift и компактного runtime на C.",
      "hero.primaryCta": "Скомпилировать первую программу",
      "hero.source": "Посмотреть исходный код",
      "hero.codeComment": ";; код Clojure",
      "hero.status": "исполняемый файл готов · JVM 0%",
      "proof.noJvm": "Без JVM в runtime",
      "proof.cranelift": "Codegen Cranelift",
      "proof.gc": "Точный GC",
      "proof.open": "Открытый код",
      "project.kicker": "Зачем он нужен",
      "project.quoteHtml":
        "Выразительность Clojure на пути к <span>полностью нативному выполнению.</span>",
      "project.binaryTitle": "Автономный бинарный файл",
      "project.binaryBody":
        "Объект, созданный Cranelift, связывается со встроенным runtime на C. Итоговая программа не зависит от JVM.",
      "project.scopeTitle": "Явные границы",
      "project.scopeBody":
        "Совместимость, ограничения и архитектурные решения документируются как часть продукта без обещания полной реализации.",
      "project.runtimeTitle": "Компактный runtime",
      "project.runtimeBody":
        "Тегированные значения, персистентные коллекции и точный mark-sweep GC в компактном, однопоточном и неперемещающем runtime на C.",
      "project.labTitle": "Открытая лаборатория",
      "project.labBody":
        "Реализация, тесты соответствия, бенчмарки и ADR находятся в одном репозитории, поэтому прогресс можно проверить.",
      "pipeline.kicker": "От текста к машине",
      "pipeline.title": "Небольшой конвейер. Каждый этап виден.",
      "pipeline.lead":
        "CLI объединяет чтение, интерпретацию и опережающую компиляцию. На нативном пути код проходит четыре чётко определённых слоя.",
      "pipeline.input": "Ввод",
      "pipeline.readerBody":
        "Преобразует исходный код в forms со spans, reader-макросами, Unicode и детерминированной диагностикой.",
      "pipeline.semantics": "Семантика",
      "pipeline.analyzerBody":
        "Раскрывает поддерживаемые макросы core и разрешает функции, closures, records, протоколы и поток управления.",
      "pipeline.code": "Код",
      "pipeline.craneliftBody":
        "Генерирует машинный код с нативными fast paths для fixnums и прямым доступом к shadow stack корней.",
      "pipeline.output": "Вывод",
      "pipeline.linkerTitle": "Нативный линкер",
      "pipeline.linkerBody":
        "Объединяет созданный объект с runtime на C и выдаёт исполняемый файл для хост-платформы.",
      "features.kicker": "Что уже работает",
      "features.title": "Больше, чем эксперимент «hello world».",
      "features.lead":
        "Растущее подмножество языка, подкреплённое исполняемыми тестами и документацией совместимости.",
      "features.memoryTag": "Управляемая память",
      "features.memoryTitle": "Точный GC с shadow stack корней",
      "features.memoryBody":
        "Однопоточный неперемещающий mark-sweep с загрузкой и сохранением корней непосредственно в сгенерированном коде.",
      "features.collectionsTag": "Неизменяемые данные",
      "features.collectionsTitle": "Настоящие персистентные коллекции",
      "features.collectionsBody":
        "Векторы на trie, гибридные maps и sets с HAMT, упорядоченные структуры на красно-чёрном дереве и transient-операции.",
      "features.languageTag": "Язык",
      "features.functionsTitle": "Функции и closures",
      "features.functionsBody":
        "Функции высшего порядка, фиксированные, множественные и вариативные арности, <code>apply</code>, <code>loop/recur</code>, деструктуризация и пользовательские макросы (<code>defmacro</code>), раскрываемые при сборке.",
      "features.abstractionsTag": "Абстракции",
      "features.protocolsTitle": "Protocols и records",
      "features.protocolsBody":
        "<code>defrecord</code>, <code>defprotocol</code>, <code>extend-protocol</code>, мультиметоды и нативные <code>try</code>/<code>catch</code>/<code>finally</code>.",
      "features.coreTitle": "Скомпилированный core",
      "features.coreBody":
        "Около 105 функций, включая <code>map</code>, <code>reduce</code>, <code>group-by</code>, <code>format</code> и <code>atom</code>, а также <code>clojure.string</code>, <code>set</code> и <code>walk</code>.",
      "features.integrationTag": "Нативная интеграция",
      "features.integrationTitle": "Модули и HTTP в памяти",
      "features.integrationBody":
        "Многофайловые пространства имён с :require и :refer, нативный ввод-вывод файлов и потоков и HTTP-сервер с маршрутизацией и синхронными interceptors.",
      "features.dockerTag": "Дистрибуция",
      "features.dockerTitle": "Docker-образ на GitHub",
      "features.dockerBodyHtml":
        "Готовый к работе компилятор в <code>ghcr.io/ewertondcsilv/clojure-compiler</code>: CLI, GCC и встроенный runtime, протестирован в CI и публикуется как <code>edge</code> при каждом слиянии в master и под именем каждого тега релиза. Linux amd64; Rust и исходный код не нужны.",
      "benchmarks.kicker": "Проверяемая производительность",
      "benchmarks.title": "Нативный код и JVM — тест за тестом.",
      "benchmarks.lead":
        "Сравните 98 программ с одинаковой нагрузкой и совпадающими контрольными суммами. Выбирайте набор и переключайтесь между временем, CPU и памятью прямо на странице.",
      "benchmarks.suiteLabel": "Набор",
      "benchmarks.metricLabel": "Метрика",
      "benchmarks.suiteTabs": "Выбрать набор тестов",
      "benchmarks.metricTabs": "Выбрать метрику",
      "benchmarks.cormen": "Cormen / CLRS",
      "benchmarks.cracking": "Cracking",
      "benchmarks.exercism": "Exercism",
      "benchmarks.wall": "Время",
      "benchmarks.cpu": "CPU",
      "benchmarks.memory": "Память",
      "benchmarks.summaryWall": "общее время · native / JVM",
      "benchmarks.summaryCpu": "общее CPU · native / JVM",
      "benchmarks.summaryMemory": "медианный RSS · native / JVM",
      "benchmarks.altWall":
        "Сравнение времени набора {suite} между нативным исполняемым файлом и Clojure/JVM",
      "benchmarks.altCpu":
        "Сравнение CPU набора {suite} между нативным исполняемым файлом и Clojure/JVM",
      "benchmarks.altMemory":
        "Сравнение памяти набора {suite} между нативным исполняемым файлом и Clojure/JVM",
      "benchmarks.captionWall":
        "Зелёный цвет означает преимущество native, оранжевый — JVM. Центральная линия обозначает паритет; шкала логарифмическая.",
      "benchmarks.captionCpu":
        "Общее CPU использует ту же линию паритета: справа преимущество native, слева — JVM.",
      "benchmarks.captionMemory":
        "Синий обозначает native, фиолетовый — Clojure/JVM. Точки показывают абсолютный RSS в MiB по логарифмической шкале.",
      "benchmarks.openReport": "Открыть полный отчёт",
      "benchmarks.openCsv": "Открыть CSV",
      "http.kicker": "HTTP-сервер",
      "http.title": "Настоящий сервер на Clojure: нативно и на JVM.",
      "http.lead":
        "Помимо бенчмарк-программ, компилятор уже запускает HTTP-сервер: пример UI, управляемого сервером, отправляет экраны Flutter в виде сообщений Protocol Buffers. Один и тот же server.clj работает и в нативной сборке, и на Clojure/JVM без изменения единой строки.",
      "http.step1Label": "Эквивалентность",
      "http.step1Title": "Одинаковые ответы",
      "http.step1Body":
        "Перед измерением проверка сравнивает статус, заголовки и тело байт в байт на всех маршрутах и декодирует экраны через protoc.",
      "http.step2Label": "Изоляция",
      "http.step2Title": "Ограниченная память",
      "http.step2Body":
        "Каждый сервер работает в отдельном scope systemd с 1 ГиБ памяти, без swap и на закреплённых ядрах; генератор нагрузки использует другие ядра.",
      "http.step3Label": "Измерение",
      "http.step3Title": "Парные раунды",
      "http.step3Body":
        "Пять раундов по 30 с при 32 соединениях в чередующемся порядке и прогон от 1 до 128 соединений. OOM, swap или изменённый payload делают запуск недействительным.",
      "http.step4Label": "Автоматизация",
      "http.step4Title": "Одна команда",
      "http.step4Body":
        "make http-benchmark-page-refresh измеряет, публикует CSV и генерирует графики и числа этой страницы.",
      "http.resultsKicker": "Предварительные результаты",
      "http.resultsTitle": "Меньше CPU и памяти. Хвост задержек пока длиннее.",
      "http.resultsLead":
        "Медианы действительных раундов. На графиках зелёный цвет — в пользу нативного сервера, оранжевый — в пользу JVM.",
      "http.summaryCpu": "CPU на запрос · нативный / JVM",
      "http.summaryMemory": "пик анонимной памяти · нативный / JVM",
      "http.summaryStartup": "до первого ответа Protobuf · нативный / JVM",
      "http.summaryThroughput": "запросов/с при 32 соединениях · нативный / JVM",
      "http.altEfficiency":
        "Эффективность при 32 соединениях: CPU на запрос, память, запуск, пропускная способность и P99 нативного сервера и JVM",
      "http.captionEfficiency":
        "У каждой метрики своя шкала; число справа — отношение JVM/нативный.",
      "http.altThroughput":
        "Запросов в секунду у нативного сервера и JVM при 1, 8, 32 и 128 соединениях",
      "http.captionThroughput":
        "Пропускная способность в зависимости от числа одновременных соединений.",
      "http.altLatency":
        "Задержка P99 нативного сервера и JVM при 1, 8, 32 и 128 соединениях",
      "http.captionLatency":
        "Задержка P99 в зависимости от числа одновременных соединений.",
      "http.note":
        "Нативный сервер работает в одном потоке и тратит примерно на 82% меньше CPU на запрос; JVM использует 1,4 ядра. Нативный сервер лидирует по пропускной способности при всех измеренных уровнях параллелизма, на 289% выше JVM при 32 соединениях. При 32 соединениях нативный P99 (0,5 мс) ниже P99 JVM (2,2 мс) в каждом раунде. Предварительные результаты: одна машина (Ryzen 5 8600G), loopback, замкнутая нагрузка wrk и одна рабочая нагрузка; это не обещание стоимости в продакшене.",
      "http.openReport": "Открыть результаты и методику",
      "benchmarks.chartTitle": "{suite} · {metric}",
      "benchmarks.legendLabel": "Легенда графика",
      "benchmarks.legendNativeFaster": "Native быстрее",
      "benchmarks.legendJvmFaster": "JVM быстрее",
      "benchmarks.legendNative": "Native",
      "benchmarks.legendJvm": "Clojure/JVM",
      "benchmarks.fullscreenOpen": "Развернуть график на весь экран",
      "benchmarks.fullscreenClose": "Выйти из полноэкранного режима",
      "honesty.label": "Экспериментальный по замыслу",
      "honesty.bodyHtml":
        "<strong>Проект пока не заменяет Clojure/JVM.</strong> Java interop, регулярные выражения, bignums, ленивые последовательности, многопоточность и общая система разрешения зависимостей остаются за пределами нативного пути. Многофайловые исходники и пользовательские макросы уже компилируются статически.",
      "honesty.status": "v{release} · развивается",
      "start.kicker": "Начните за несколько минут",
      "start.title": "От клонирования до нативного бинарного файла.",
      "start.lead":
        "Соберите CLI в режиме release и превратите любой совместимый пример в автономный исполняемый файл для вашей хост-платформы.",
      "start.cCompiler": "Компилятор C",
      "code.terminal": "терминал",
      "code.copy": "копировать",
      "code.copied": "скопировано",
      "code.select": "выделите код",
      "code.step1": "# 1. Получите проект",
      "code.step2": "# 2. Соберите CLI",
      "code.step3": "# 3. Создайте и запустите бинарный файл",
      "stats.kicker": "Измеримый прогресс",
      "stats.title": "Совместимость проверяется, а не предполагается.",
      "stats.lead":
        "Матрица соответствия фиксирует реализованные возможности, известные пробелы и пункты инвентаризации — всё можно проверить офлайн.",
      "stats.cases": "случаев в матрице A–E",
      "stats.active": "АКТИВНЫ",
      "stats.behaviors": "реализованных поведений",
      "stats.benchmarks": "алгоритмических бенчмарков",
      "stats.jvm": "в runtime бинарного файла",
      "stats.note": "цифры задокументированы в репозитории · версия {release}",
      "cta.title": "Изучайте. Компилируйте. Участвуйте.",
      "cta.body":
        "Код, спецификации, бенчмарки и архитектурные решения открыты. Ознакомьтесь с текущим состоянием и помогите сделать следующий шаг.",
      "cta.button": "Открыть на GitHub",
      "footer.note": "Экспериментальный проект под лицензиями MIT или Apache-2.0 ·",
      "footer.docs": "Документация",
      "footer.specs": "Спецификации",
      "footer.benchmarks": "Бенчмарки",
      "footer.issues": "Issues",
      "libs.metaTitle": "Поддерживаемые библиотеки — clojure-native",
      "libs.metaDescription": "Какие сторонние библиотеки Clojure clojure-native уже компилирует из исходного кода в нативные исполняемые файлы с выводом, идентичным JVM.",
      "libs.kicker": "Компендиум внешних библиотек",
      "libs.titleHtml": "Библиотеки экосистемы, <span class=\"accent\">скомпилированные в нативный код.</span>",
      "libs.lead": "15 сторонних библиотек компилируются из исходного кода upstream в нативные исполняемые файлы, и smoke-программа каждой выводит ровно то же, что и на JVM.",
      "libs.statLibs": "библиотек с выводом, идентичным JVM",
      "libs.statProjects": "проектов измерено в компендиуме",
      "libs.statDiffs": "расхождений в выводе с Clojure 1.12.5 на JVM",
      "libs.tableKicker": "Подтверждённая поддержка",
      "libs.tableTitle": "От исходного кода upstream до нативного бинарника.",
      "libs.tableLead": "Каждая карточка — smoke-программа, которая подключает указанные namespaces и печатает результат реальных вызовов библиотеки. clojure-native компилирует программу вместе с исходным кодом библиотеки; вывод бинарника побайтно сравнивается с выводом той же программы на JVM.",
      "libs.colNamespaces": "Проверенные namespaces",
      "libs.colCommit": "Коммит upstream",
      "libs.colBinary": "Бинарник",
      "libs.same": "как в JVM",
      "libs.cat.unify": "Унификация",
      "libs.cat.formats": "Форматы данных",
      "libs.cat.trees": "Деревья и zippers",
      "libs.cat.errors": "Обработка ошибок",
      "libs.cat.printing": "Pretty-printing",
      "libs.cat.text": "Текст и словоформы",
      "libs.cat.math": "Математика",
      "libs.cat.regex": "Регулярные выражения",
      "libs.cat.code": "Чтение кода",
      "libs.cat.validation": "Валидация данных",
      "libs.cat.testing": "Тестирование свойств",
      "libs.methodLabel": "Как измеряли",
      "libs.methodBodyHtml": "<strong>Все 50 проектов компендиума пересобраны бинарником этого релиза.</strong> Каждая сборка ограничена 2 ГиБ памяти и 300 с, каждый исполняемый файл — 120 с. Эталон — <code>clojure.main</code> на JVM с Clojure 1.12.5. Smoke-программа проверяет основной API библиотеки и не заменяет её полный набор тестов. Функции, зависящие от классов Java вне поддерживаемого interop, могут не скомпилироваться.",
      "libs.methodStatus": "50 сборок · 15 успешных",
      "libs.blockedKicker": "Пока не компилируются",
      "libs.blockedTitle": "35 проектов с известной причиной блокировки.",
      "libs.blockedLead": "Первая диагностика каждой сборки показывает, чего не хватает: interop с классами хоста, формы deftype, макросы, зависящие от компилятора JVM, или ещё не реализованные функции core.",
      "libs.ctaLibraries": "Смотреть 15 библиотек",
      "libs.codeComment": ";; smoke-тест библиотеки",
      "libs.visualStatus": "вывод как в JVM · 15 из 15",
      "libs.proofSource": "Исходный код upstream",
      "libs.proofBytes": "Побайтовое сравнение",
      "libs.proofJvm": "Clojure 1.12.5 на JVM",
      "libs.proofProjects": "50 проектов измерено",
      "libs.statBlocked": "проектов с известной причиной блокировки",
      "libs.group.host": "Interop с классами и методами Java",
      "libs.group.macro": "Раскрытие макросов при сборке",
      "libs.group.types": "Типы, протоколы и deftype",
      "libs.group.core": "Ещё не реализованные функции и символы",
      "libs.group.reader": "Reader и регулярные выражения",
      "libs.group.optional": "Необязательная зависимость вне source-path",
      "libs.ctaTitle": "Хотите увидеть здесь другую библиотеку?",
      "libs.ctaBody": "Откройте issue с названием проекта и первой диагностикой, которую выдаёт clojure-native при его сборке.",
      "libs.ctaButton": "Открыть issue",
    },

    pl: {
      "meta.title": "clojure-native — Clojure skompilowany. Bez JVM.",
      "meta.description":
        "clojure-native kompiluje udokumentowany podzbiór Clojure do samodzielnych natywnych plików wykonywalnych, bez JVM w czasie wykonania.",
      "a11y.skip": "Przejdź do treści",
      "a11y.mainNav": "Nawigacja główna",
      "a11y.footerNav": "Linki w stopce",
      "a11y.menuOpen": "Otwórz menu",
      "a11y.menuClose": "Zamknij menu",
      "a11y.home": "clojure-native — strona główna",
      "a11y.heroVisual": "Przykład kompilacji Clojure do natywnego pliku wykonywalnego",
      "a11y.proof": "Kluczowe technologie i cechy",
      "a11y.requirements": "Wymagania",
      "language.label": "Język",
      "nav.project": "Projekt",
      "nav.pipeline": "Pipeline",
      "nav.features": "Możliwości",
      "nav.benchmarks": "Benchmarki",
      "nav.http": "Serwer HTTP",
      "nav.start": "Zacznij",
      "nav.libraries": "Biblioteki",
      "nav.github": "GitHub",
      "hero.eyebrow": "Eksperymentalna kompilacja natywna",
      "hero.titleHtml": "Clojure, <span class=\"accent\">skompilowany.</span> Bez JVM.",
      "hero.descriptionHtml":
        "<strong>clojure-native</strong> zamienia udokumentowany podzbiór Clojure w samodzielne natywne pliki wykonywalne, korzystając z Rusta, Cranelift i kompaktowego środowiska uruchomieniowego w C.",
      "hero.primaryCta": "Skompiluj pierwszy program",
      "hero.source": "Zobacz kod źródłowy",
      "hero.codeComment": ";; Kod źródłowy Clojure",
      "hero.status": "plik wykonywalny gotowy · JVM 0%",
      "proof.noJvm": "Bez JVM w czasie wykonania",
      "proof.cranelift": "Generowanie kodu przez Cranelift",
      "proof.gc": "Precyzyjny GC",
      "proof.open": "Open source",
      "project.kicker": "Dlaczego powstał",
      "project.quoteHtml":
        "Ekspresyjność Clojure na ścieżce, która jest <span>natywna od początku do końca.</span>",
      "project.binaryTitle": "Samodzielny plik binarny",
      "project.binaryBody":
        "Obiekt wygenerowany przez Cranelift jest linkowany z osadzonym środowiskiem uruchomieniowym C. Gotowy program nie potrzebuje JVM do działania.",
      "project.scopeTitle": "Jawny zakres",
      "project.scopeBody":
        "Zgodność, ograniczenia i decyzje architektoniczne są dokumentowane jako część produktu, bez obietnicy kompletnej implementacji.",
      "project.runtimeTitle": "Lekkie środowisko uruchomieniowe",
      "project.runtimeBody":
        "Otagowane wartości, trwałe kolekcje i precyzyjny GC mark-sweep w kompaktowym, jednowątkowym środowisku uruchomieniowym C, które nie przenosi obiektów.",
      "project.labTitle": "Otwarte laboratorium",
      "project.labBody":
        "Implementacja, testy zgodności, benchmarki i ADR-y znajdują się w jednym repozytorium, dzięki czemu postęp pozostaje weryfikowalny.",
      "pipeline.kicker": "Od tekstu do maszyny",
      "pipeline.title": "Mały pipeline. Każdy etap na widoku.",
      "pipeline.lead":
        "CLI łączy odczyt, interpretację i kompilację ahead-of-time. Na ścieżce natywnej kod przechodzi przez cztery jasno wydzielone warstwy.",
      "pipeline.input": "Wejście",
      "pipeline.readerBody":
        "Zamienia kod źródłowy w formy z zakresami pozycji, makrami czytnika, obsługą Unicode i deterministyczną diagnostyką.",
      "pipeline.semantics": "Semantyka",
      "pipeline.analyzerBody":
        "Rozwija obsługiwane makra rdzenia i rozwiązuje funkcje, domknięcia, rekordy, protokoły oraz przepływ sterowania.",
      "pipeline.code": "Kod",
      "pipeline.craneliftBody":
        "Generuje kod maszynowy z natywnymi szybkimi ścieżkami dla fixnumów i bezpośrednim dostępem do shadow stacka korzeni.",
      "pipeline.output": "Wyjście",
      "pipeline.linkerTitle": "Natywny linker",
      "pipeline.linkerBody":
        "Łączy wygenerowany obiekt ze środowiskiem uruchomieniowym C i dostarcza plik wykonywalny dla platformy hosta.",
      "features.kicker": "Co działa już dziś",
      "features.title": "Coś więcej niż eksperyment „hello world”.",
      "features.lead":
        "Rosnący podzbiór języka poparty wykonywalnymi testami i dokumentacją zgodności.",
      "features.memoryTag": "Pamięć zarządzana",
      "features.memoryTitle": "Precyzyjny GC z shadow stackiem korzeni",
      "features.memoryBody":
        "Jednowątkowy mark-sweep bez przenoszenia obiektów, z odczytami i zapisami korzeni emitowanymi bezpośrednio w generowanym kodzie.",
      "features.collectionsTag": "Niemutowalne dane",
      "features.collectionsTitle": "Naprawdę trwałe kolekcje",
      "features.collectionsBody":
        "Wektory oparte na trie, hybrydowe mapy i zbiory z HAMT, uporządkowane struktury na drzewach czerwono-czarnych oraz operacje transient.",
      "features.languageTag": "Język",
      "features.functionsTitle": "Funkcje i domknięcia",
      "features.functionsBody":
        "Funkcje wyższego rzędu, stała, wielokrotna i zmienna liczba argumentów, <code>apply</code>, <code>loop/recur</code>, destrukturyzacja oraz makra użytkownika (<code>defmacro</code>) rozwijane w czasie budowania.",
      "features.abstractionsTag": "Abstrakcje",
      "features.protocolsTitle": "Protokoły i rekordy",
      "features.protocolsBody":
        "<code>defrecord</code>, <code>defprotocol</code>, <code>extend-protocol</code>, multimetody oraz natywne <code>try</code>/<code>catch</code>/<code>finally</code>.",
      "features.coreTitle": "Skompilowany rdzeń",
      "features.coreBody":
        "Około 105 funkcji, w tym <code>map</code>, <code>reduce</code>, <code>group-by</code>, <code>format</code> i <code>atom</code>, a także <code>clojure.string</code>, <code>set</code> i <code>walk</code>.",
      "features.integrationTag": "Integracja natywna",
      "features.integrationTitle": "Moduły i HTTP w pamięci",
      "features.integrationBody":
        "Wieloplikowe przestrzenie nazw z :require i :refer, natywne I/O na plikach i strumieniach oraz serwer HTTP z routingiem i synchronicznymi interceptorami.",
      "features.dockerTag": "Dystrybucja",
      "features.dockerTitle": "Obraz Docker na GitHubie",
      "features.dockerBodyHtml":
        "Gotowy do użycia kompilator w <code>ghcr.io/ewertondcsilv/clojure-compiler</code>: CLI, GCC i wbudowany runtime, testowany w CI i publikowany jako <code>edge</code> przy każdym scaleniu do master oraz pod nazwą każdego tagu wydania. Linux amd64; bez Rusta i kodu źródłowego.",
      "benchmarks.kicker": "Weryfikowalna wydajność",
      "benchmarks.title": "Natywnie i na JVM, przypadek po przypadku.",
      "benchmarks.lead":
        "Porównaj wszystkie 98 programów przy tym samym obciążeniu i zgodnych sumach kontrolnych. Wybierz zestaw i przełączaj się między czasem rzeczywistym, CPU i pamięcią bez opuszczania strony.",
      "benchmarks.suiteLabel": "Zestaw",
      "benchmarks.metricLabel": "Metryka",
      "benchmarks.suiteTabs": "Wybierz zestaw benchmarków",
      "benchmarks.metricTabs": "Wybierz metrykę benchmarku",
      "benchmarks.cormen": "Cormen / CLRS",
      "benchmarks.cracking": "Cracking",
      "benchmarks.exercism": "Exercism",
      "benchmarks.wall": "Czas rzeczywisty",
      "benchmarks.cpu": "CPU",
      "benchmarks.memory": "Pamięć",
      "benchmarks.summaryWall": "łączny czas rzeczywisty · natywnie / JVM",
      "benchmarks.summaryCpu": "łączny czas CPU · natywnie / JVM",
      "benchmarks.summaryMemory": "mediana RSS · natywnie / JVM",
      "benchmarks.altWall":
        "Porównanie czasu rzeczywistego dla zestawu {suite} między natywnym plikiem wykonywalnym a Clojure/JVM",
      "benchmarks.altCpu":
        "Porównanie CPU dla zestawu {suite} między natywnym plikiem wykonywalnym a Clojure/JVM",
      "benchmarks.altMemory":
        "Porównanie pamięci dla zestawu {suite} między natywnym plikiem wykonywalnym a Clojure/JVM",
      "benchmarks.captionWall":
        "Zielony oznacza przewagę wersji natywnej, pomarańczowy — przewagę JVM. Linia środkowa wyznacza parytet, a skala jest logarytmiczna.",
      "benchmarks.captionCpu":
        "Łączny czas CPU używa tej samej linii parytetu: prawa strona to przewaga wersji natywnej, lewa — przewaga JVM.",
      "benchmarks.captionMemory":
        "Niebieski oznacza wersję natywną, a fioletowy Clojure/JVM. Punkty pokazują bezwzględny RSS w MiB na skali logarytmicznej.",
      "benchmarks.openReport": "Otwórz pełny raport",
      "benchmarks.openCsv": "Zobacz CSV",
      "http.kicker": "Serwer HTTP",
      "http.title": "Rzeczywisty serwer Clojure, natywnie i na JVM.",
      "http.lead":
        "Oprócz programów benchmarkowych kompilator uruchamia już serwer HTTP: przykład interfejsu sterowanego przez serwer przesyła ekrany Flutter jako komunikaty Protocol Buffers. Ten sam plik server.clj działa po kompilacji natywnej i na Clojure/JVM bez zmiany ani jednej linii.",
      "http.step1Label": "Równoważność",
      "http.step1Title": "Takie same odpowiedzi",
      "http.step1Body":
        "Przed pomiarami test porównuje status, nagłówki i treść odpowiedzi bajt po bajcie dla każdej trasy oraz dekoduje ekrany za pomocą protoc.",
      "http.step2Label": "Izolacja",
      "http.step2Title": "Ograniczona pamięć",
      "http.step2Body":
        "Każdy serwer działa we własnej jednostce scope systemd z limitem 1 GiB, bez swapu i z przypisanymi rdzeniami; generator obciążenia korzysta z innych rdzeni.",
      "http.step3Label": "Pomiar",
      "http.step3Title": "Sparowane rundy",
      "http.step3Body":
        "Pięć rund po 30 s przy 32 połączeniach, z naprzemienną kolejnością uruchomień, oraz pomiary od 1 do 128 połączeń. Brak pamięci (OOM), użycie swapu lub zmiana danych odpowiedzi unieważniają pomiar.",
      "http.step4Label": "Automatyzacja",
      "http.step4Title": "Jedno polecenie",
      "http.step4Body":
        "make http-benchmark-page-refresh wykonuje pomiary, publikuje CSV oraz generuje wykresy i liczby na tej stronie.",
      "http.resultsKicker": "Wyniki częściowe",
      "http.resultsTitle": "Mniej CPU i pamięci. Dłuższy ogon opóźnień.",
      "http.resultsLead":
        "Mediany z prawidłowych rund. Na wykresach zielony oznacza przewagę wersji natywnej, a pomarańczowy — JVM.",
      "http.summaryCpu": "CPU na żądanie · natywnie / JVM",
      "http.summaryMemory": "szczytowe zużycie pamięci anonimowej · natywnie / JVM",
      "http.summaryStartup": "do pierwszej odpowiedzi Protobuf · natywnie / JVM",
      "http.summaryThroughput": "żądania/s przy 32 połączeniach · natywnie / JVM",
      "http.altEfficiency":
        "Wydajność przy 32 połączeniach: CPU na żądanie, pamięć, czas uruchomienia, przepustowość i P99 wersji natywnej oraz JVM",
      "http.captionEfficiency":
        "Każda metryka ma własną skalę; liczba po prawej to stosunek JVM do wersji natywnej.",
      "http.altThroughput":
        "Liczba żądań na sekundę dla wersji natywnej i JVM przy 1, 8, 32 i 128 połączeniach",
      "http.captionThroughput": "Przepustowość w zależności od liczby jednoczesnych połączeń.",
      "http.altLatency":
        "Opóźnienie P99 wersji natywnej i JVM przy 1, 8, 32 i 128 połączeniach",
      "http.captionLatency": "Opóźnienie P99 w zależności od liczby jednoczesnych połączeń.",
      "http.note":
        "Serwer natywny używa jednego wątku i zużywa około 82% mniej CPU na żądanie; JVM wykorzystuje 1,4 rdzenia. Wersja natywna prowadzi pod względem przepustowości przy każdej zmierzonej liczbie połączeń, o 289% przed JVM przy 32 połączeniach. Przy 32 połączeniach P99 wersji natywnej (0,5 ms) jest niższe niż JVM (2,2 ms) w każdej rundzie. Wyniki częściowe: jeden komputer (Ryzen 5 8600G), interfejs loopback, obciążenie w pętli zamkniętej generowane przez wrk i jeden rodzaj obciążenia; nie stanowią obietnicy kosztów w środowisku produkcyjnym.",
      "http.openReport": "Otwórz wyniki i metodologię",
      "benchmarks.chartTitle": "{suite} · {metric}",
      "benchmarks.legendLabel": "Legenda wykresu",
      "benchmarks.legendNativeFaster": "Natywny szybszy",
      "benchmarks.legendJvmFaster": "JVM szybsza",
      "benchmarks.legendNative": "Natywny",
      "benchmarks.legendJvm": "Clojure/JVM",
      "benchmarks.fullscreenOpen": "Pokaż wykres na pełnym ekranie",
      "benchmarks.fullscreenClose": "Zamknij pełny ekran",
      "honesty.label": "Eksperymentalny z założenia",
      "honesty.bodyHtml":
        "<strong>Ten projekt nie zastępuje jeszcze Clojure/JVM.</strong> Interop z Javą, wyrażenia regularne, bignumy, leniwe sekwencje, współbieżność i ogólne rozwiązywanie zależności pozostają poza ścieżką natywną. Źródła wieloplikowe i makra użytkownika już kompilują się statycznie.",
      "honesty.status": "v{release} · w rozwoju",
      "start.kicker": "Zacznij w kilka minut",
      "start.title": "Od klonu do natywnego pliku binarnego.",
      "start.lead":
        "Zbuduj CLI w trybie release i zamień dowolny zgodny przykład w samodzielny plik wykonywalny dla swojej platformy.",
      "start.cCompiler": "Kompilator C",
      "code.terminal": "terminal",
      "code.copy": "kopiuj",
      "code.copied": "skopiowano",
      "code.select": "zaznacz kod",
      "code.step1": "# 1. Pobierz projekt",
      "code.step2": "# 2. Zbuduj CLI",
      "code.step3": "# 3. Zbuduj i uruchom plik binarny",
      "stats.kicker": "Mierzalny postęp",
      "stats.title": "Zgodność testowana, nie zakładana.",
      "stats.lead":
        "Macierz zgodności rejestruje dostarczone funkcje, znane luki i elementy wciąż inwentaryzowane — wszystko do zweryfikowania offline.",
      "stats.cases": "przypadków w macierzy A–E",
      "stats.active": "AKTYWNE",
      "stats.behaviors": "zaimplementowanych zachowań",
      "stats.benchmarks": "benchmarków algorytmicznych",
      "stats.jvm": "w runtime pliku binarnego",
      "stats.note": "liczby udokumentowane w repozytorium · wersja {release}",
      "cta.title": "Odkrywaj. Kompiluj. Współtwórz.",
      "cta.body":
        "Kod, specyfikacje, benchmarki i decyzje architektoniczne są otwarte. Sprawdź aktualny stan i pomóż zbudować kolejny krok.",
      "cta.button": "Otwórz na GitHubie",
      "footer.note": "Projekt eksperymentalny na licencji MIT lub Apache-2.0 ·",
      "footer.docs": "Dokumentacja",
      "footer.specs": "Specyfikacje",
      "footer.benchmarks": "Benchmarki",
      "footer.issues": "Issues",
      "libs.metaTitle": "Obsługiwane biblioteki — clojure-native",
      "libs.metaDescription": "Które zewnętrzne biblioteki Clojure clojure-native już kompiluje ze źródeł do natywnych plików wykonywalnych o wyjściu identycznym z JVM.",
      "libs.kicker": "Kompendium bibliotek zewnętrznych",
      "libs.titleHtml": "Biblioteki ekosystemu, <span class=\"accent\">skompilowane do kodu natywnego.</span>",
      "libs.lead": "15 zewnętrznych bibliotek kompiluje się ze źródeł upstream do natywnych plików wykonywalnych, a program smoke każdej z nich wypisuje dokładnie to samo co na JVM.",
      "libs.statLibs": "bibliotek z wyjściem identycznym z JVM",
      "libs.statProjects": "projektów zmierzonych w kompendium",
      "libs.statDiffs": "różnic w wyjściu względem Clojure 1.12.5 na JVM",
      "libs.tableKicker": "Potwierdzone wsparcie",
      "libs.tableTitle": "Od źródeł upstream do natywnego pliku binarnego.",
      "libs.tableLead": "Każda karta to program smoke, który wymaga podanych namespaces i wypisuje wynik rzeczywistych wywołań biblioteki. clojure-native kompiluje program razem ze źródłami biblioteki; wyjście pliku binarnego jest porównywane bajt po bajcie z tym samym programem na JVM.",
      "libs.colNamespaces": "Testowane namespaces",
      "libs.colCommit": "Commit upstream",
      "libs.colBinary": "Plik binarny",
      "libs.same": "jak w JVM",
      "libs.cat.unify": "Unifikacja",
      "libs.cat.formats": "Formaty danych",
      "libs.cat.trees": "Drzewa i zippery",
      "libs.cat.errors": "Obsługa błędów",
      "libs.cat.printing": "Pretty-printing",
      "libs.cat.text": "Tekst i odmiana",
      "libs.cat.math": "Matematyka",
      "libs.cat.regex": "Wyrażenia regularne",
      "libs.cat.code": "Odczyt kodu",
      "libs.cat.validation": "Walidacja danych",
      "libs.cat.testing": "Testy oparte na właściwościach",
      "libs.methodLabel": "Jak mierzyliśmy",
      "libs.methodBodyHtml": "<strong>Wszystkie 50 projektów kompendium przebudowano plikiem binarnym tego release'u.</strong> Każdy build ma limit 2 GiB pamięci i 300 s, każdy plik wykonywalny 120 s. Punktem odniesienia jest <code>clojure.main</code> na JVM z Clojure 1.12.5. Program smoke sprawdza główne API biblioteki; nie zastępuje jej pełnego zestawu testów. Funkcje zależne od klas Javy spoza obsługiwanego interopu mogą się nie kompilować.",
      "libs.methodStatus": "50 buildów · 15 udanych",
      "libs.blockedKicker": "Jeszcze się nie kompilują",
      "libs.blockedTitle": "35 projektów ze zidentyfikowaną blokadą.",
      "libs.blockedLead": "Pierwsza diagnostyka każdego buildu pokazuje, czego brakuje: interop z klasami hosta, formy deftype, makra zależne od kompilatora JVM lub brakujące jeszcze funkcje core.",
      "libs.ctaLibraries": "Zobacz 15 bibliotek",
      "libs.codeComment": ";; smoke biblioteki",
      "libs.visualStatus": "wyjście jak w JVM · 15 z 15",
      "libs.proofSource": "Źródła upstream",
      "libs.proofBytes": "Wyjście bajt po bajcie",
      "libs.proofJvm": "Clojure 1.12.5 na JVM",
      "libs.proofProjects": "50 zmierzonych projektów",
      "libs.statBlocked": "projektów ze zidentyfikowaną blokadą",
      "libs.group.host": "Interop z klasami i metodami Javy",
      "libs.group.macro": "Rozwijanie makr podczas buildu",
      "libs.group.types": "Typy, protokoły i deftype",
      "libs.group.core": "Brakujące jeszcze funkcje i symbole",
      "libs.group.reader": "Reader i wyrażenia regularne",
      "libs.group.optional": "Opcjonalna zależność poza source-path",
      "libs.ctaTitle": "Chcesz zobaczyć tu inną bibliotekę?",
      "libs.ctaBody": "Otwórz issue z nazwą projektu i pierwszą diagnostyką, którą clojure-native zgłasza podczas jego budowania.",
      "libs.ctaButton": "Otwórz issue",
    },
    ch: {
      "meta.title": "clojure-native — 原生编译 Clojure，无需 JVM。",
      "meta.description":
        "clojure-native 将有明确文档的 Clojure 子集编译为独立的原生可执行文件，运行时无需 JVM。",
      "a11y.skip": "跳转到主要内容",
      "a11y.mainNav": "主导航",
      "a11y.footerNav": "页脚链接",
      "a11y.menuOpen": "打开菜单",
      "a11y.menuClose": "关闭菜单",
      "a11y.home": "clojure-native — 首页",
      "a11y.heroVisual": "将 Clojure 编译为原生可执行文件的示例",
      "a11y.proof": "核心技术与特性",
      "a11y.requirements": "环境要求",
      "language.label": "语言",
      "nav.project": "项目",
      "nav.pipeline": "编译流程",
      "nav.features": "特性",
      "nav.benchmarks": "基准测试",
      "nav.http": "HTTP 服务器",
      "nav.start": "快速开始",
      "nav.libraries": "库支持",
      "nav.github": "GitHub",
      "hero.eyebrow": "实验性原生编译",
      "hero.titleHtml": "Clojure，<span class=\"accent\">原生编译。</span>无需 JVM。",
      "hero.descriptionHtml":
        "<strong>clojure-native</strong> 使用 Rust、Cranelift 和紧凑的 C runtime，将有明确文档的 Clojure 子集转换为独立的原生可执行文件。",
      "hero.primaryCta": "编译第一个程序",
      "hero.source": "查看源代码",
      "hero.codeComment": ";; Clojure 代码",
      "hero.status": "可执行文件已就绪 · JVM 0%",
      "proof.noJvm": "运行时无需 JVM",
      "proof.cranelift": "Cranelift 代码生成",
      "proof.gc": "精确 GC",
      "proof.open": "开放源代码",
      "project.kicker": "为什么要做",
      "project.quoteHtml": "探索一条<span>彻底原生</span>的路径，同时保留 Clojure 的表达力。",
      "project.binaryTitle": "独立二进制文件",
      "project.binaryBody":
        "Cranelift 生成的目标文件会与内置 C runtime 链接，最终程序的运行不依赖 JVM。",
      "project.scopeTitle": "明确的范围",
      "project.scopeBody":
        "兼容性、边界和架构决策都是产品文档的一部分，同时不会承诺完整实现。",
      "project.runtimeTitle": "轻量 runtime",
      "project.runtimeBody":
        "紧凑、单线程、非移动式的 C runtime，支持标签值、持久化集合和精确 mark-sweep GC。",
      "project.labTitle": "开放实验室",
      "project.labBody":
        "实现、符合性测试、基准测试和 ADR 都在同一个仓库中，让每一步演进都可验证。",
      "pipeline.kicker": "从文本到机器码",
      "pipeline.title": "精简的流程，清晰的每一步。",
      "pipeline.lead":
        "CLI 汇集读取、解释和 AOT 编译。在原生路径中，代码会经过四个定义清晰的层次。",
      "pipeline.input": "输入",
      "pipeline.readerBody": "将源代码转换为带 spans 的 forms，并支持 reader 宏、Unicode 和确定性诊断。",
      "pipeline.semantics": "语义",
      "pipeline.analyzerBody":
        "展开受支持的 core 宏，并解析函数、closures、records、协议和控制流。",
      "pipeline.code": "代码",
      "pipeline.craneliftBody":
        "生成机器码，为 fixnums 提供原生 fast paths，并直接访问 root shadow stack。",
      "pipeline.output": "输出",
      "pipeline.linkerTitle": "原生链接器",
      "pipeline.linkerBody": "将生成的目标文件与 C runtime 组合，为宿主平台生成可执行文件。",
      "features.kicker": "当前可用",
      "features.title": "不只是一个“hello world”实验。",
      "features.lead": "不断扩展的语言子集，并由可执行测试和兼容性文档提供支撑。",
      "features.memoryTag": "内存管理",
      "features.memoryTitle": "带 root shadow stack 的精确 GC",
      "features.memoryBody":
        "单线程、非移动式 mark-sweep，root 的加载和存储会直接生成到机器码中。",
      "features.collectionsTag": "不可变数据",
      "features.collectionsTitle": "真正的持久化集合",
      "features.collectionsBody":
        "基于 trie 的向量、带 HAMT 的混合 map 和 set、红黑树有序结构以及 transient 操作。",
      "features.languageTag": "语言",
      "features.functionsTitle": "函数与 closures",
      "features.functionsBody":
        "支持高阶函数、固定/多重/可变参数、<code>apply</code>、<code>loop/recur</code>、解构，以及在构建时展开的用户宏（<code>defmacro</code>）。",
      "features.abstractionsTag": "抽象",
      "features.protocolsTitle": "Protocols 与 records",
      "features.protocolsBody":
        "支持 <code>defrecord</code>、<code>defprotocol</code>、<code>extend-protocol</code>、多方法以及原生 <code>try</code>/<code>catch</code>/<code>finally</code>。",
      "features.coreTitle": "已编译的 core",
      "features.coreBody":
        "约 105 个函数，例如 <code>map</code>、<code>reduce</code>、<code>group-by</code>、<code>format</code> 和 <code>atom</code>，另有 <code>clojure.string</code>、<code>set</code> 和 <code>walk</code>。",
      "features.integrationTag": "原生集成",
      "features.integrationTitle": "模块与内存 HTTP",
      "features.integrationBody":
        "支持带 :require 和 :refer 的多文件命名空间、原生文件与流 I/O，以及带路由和同步 interceptors 的 HTTP 服务器。",
      "features.dockerTag": "分发",
      "features.dockerTitle": "GitHub 上的 Docker 镜像",
      "features.dockerBodyHtml":
        "开箱即用的编译器位于 <code>ghcr.io/ewertondcsilv/clojure-compiler</code>：包含 CLI、GCC 和内嵌运行时，经 CI 测试，每次合并到 master 时以 <code>edge</code> 发布，每个发布标签以标签名发布。Linux amd64；无需 Rust 或源码检出。",
      "benchmarks.kicker": "可验证的性能",
      "benchmarks.title": "原生与 JVM，逐项对比。",
      "benchmarks.lead":
        "在相同负载和一致校验和下比较全部 98 个程序。无需离开页面，即可选择套件并切换时间、CPU 和内存指标。",
      "benchmarks.suiteLabel": "套件",
      "benchmarks.metricLabel": "指标",
      "benchmarks.suiteTabs": "选择基准测试套件",
      "benchmarks.metricTabs": "选择基准测试指标",
      "benchmarks.cormen": "Cormen / CLRS",
      "benchmarks.cracking": "Cracking",
      "benchmarks.exercism": "Exercism",
      "benchmarks.wall": "时间",
      "benchmarks.cpu": "CPU",
      "benchmarks.memory": "内存",
      "benchmarks.summaryWall": "总时间 · 原生 / JVM",
      "benchmarks.summaryCpu": "总 CPU · 原生 / JVM",
      "benchmarks.summaryMemory": "RSS 中位数 · 原生 / JVM",
      "benchmarks.altWall": "{suite} 套件中原生可执行文件与 Clojure/JVM 的时间对比",
      "benchmarks.altCpu": "{suite} 套件中原生可执行文件与 Clojure/JVM 的 CPU 对比",
      "benchmarks.altMemory": "{suite} 套件中原生可执行文件与 Clojure/JVM 的内存对比",
      "benchmarks.captionWall":
        "绿色表示原生更优，橙色表示 JVM 更优。中线表示性能持平，采用对数刻度。",
      "benchmarks.captionCpu":
        "总 CPU 使用相同的持平线：右侧表示原生更优，左侧表示 JVM 更优。",
      "benchmarks.captionMemory":
        "蓝色表示原生，紫色表示 Clojure/JVM。数据点以对数刻度显示绝对 RSS（MiB）。",
      "benchmarks.openReport": "打开完整报告",
      "benchmarks.openCsv": "查看 CSV",
      "http.kicker": "HTTP 服务器",
      "http.title": "一个真实的 Clojure 服务器，原生与 JVM。",
      "http.lead":
        "除了基准测试程序，编译器已经能运行 HTTP 服务器：服务器驱动 UI 示例以 Protocol Buffers 消息发送 Flutter 界面。同一个 server.clj 无需改动一行，即可编译为原生程序或在 Clojure/JVM 上运行。",
      "http.step1Label": "等价性",
      "http.step1Title": "相同的响应",
      "http.step1Body": "测量前，门禁逐字节比较所有路由的状态、响应头和响应体，并用 protoc 解码界面。",
      "http.step2Label": "隔离",
      "http.step2Title": "受限内存",
      "http.step2Body": "每个服务器运行在独立的 systemd scope 中，内存 1 GiB、无 swap、绑定固定核心；负载生成器使用其他核心。",
      "http.step3Label": "测量",
      "http.step3Title": "配对轮次",
      "http.step3Body":
        "在 32 个连接下交替顺序进行五轮 30 秒测试，并从 1 到 128 个连接扫描。OOM、swap 或负载内容变化都会使本次运行无效。",
      "http.step4Label": "自动化",
      "http.step4Title": "一条命令",
      "http.step4Body": "make http-benchmark-page-refresh 负责测量、发布 CSV，并生成本页的图表和数字。",
      "http.resultsKicker": "阶段性结果",
      "http.resultsTitle": "更少的 CPU 和内存，尾延迟仍然更高。",
      "http.resultsLead": "有效轮次的中位数。图中绿色表示原生更优，橙色表示 JVM 更优。",
      "http.summaryCpu": "每个请求的 CPU · 原生 / JVM",
      "http.summaryMemory": "匿名内存峰值 · 原生 / JVM",
      "http.summaryStartup": "到第一个 Protobuf 响应 · 原生 / JVM",
      "http.summaryThroughput": "32 个连接下的每秒请求数 · 原生 / JVM",
      "http.altEfficiency": "32 个连接下的效率：原生与 JVM 的每请求 CPU、内存、启动、吞吐量和 P99",
      "http.captionEfficiency": "每个指标使用各自的刻度；右侧数字为 JVM/原生 的比值。",
      "http.altThroughput": "原生与 JVM 在 1、8、32 和 128 个连接下的每秒请求数",
      "http.captionThroughput": "不同并发连接数下的吞吐量。",
      "http.altLatency": "原生与 JVM 在 1、8、32 和 128 个连接下的 P99 延迟",
      "http.captionLatency": "不同并发连接数下的 P99 延迟。",
      "http.note":
        "原生服务器使用单线程，每个请求的 CPU 少约 82%；JVM 使用 1.4 个核心。原生服务器在所有测量的并发级别下吞吐量领先，32 个连接时比 JVM 高 289%。在 32 个连接下，原生 P99（0.5 毫秒）在每一轮都低于 JVM（2.2 毫秒）。阶段性结果：单台机器（Ryzen 5 8600G）、回环网络、wrk 闭环负载、单一工作负载；不代表生产环境成本。",
      "http.openReport": "打开结果与方法",
      "benchmarks.chartTitle": "{suite} · {metric}",
      "benchmarks.legendLabel": "图表图例",
      "benchmarks.legendNativeFaster": "原生更快",
      "benchmarks.legendJvmFaster": "JVM 更快",
      "benchmarks.legendNative": "原生",
      "benchmarks.legendJvm": "Clojure/JVM",
      "benchmarks.fullscreenOpen": "全屏查看图表",
      "benchmarks.fullscreenClose": "退出全屏",
      "honesty.label": "有意保持实验性",
      "honesty.bodyHtml":
        "<strong>本项目目前还不能替代 Clojure/JVM。</strong> Java interop、正则表达式、bignums、惰性序列、并发和通用依赖解析仍不在原生路径范围内。多文件源码和用户宏已经可以静态编译。",
      "honesty.status": "v{release} · 持续演进",
      "start.kicker": "几分钟即可开始",
      "start.title": "从克隆到原生二进制文件。",
      "start.lead": "以 release 模式构建 CLI，将任何兼容示例转换为适用于宿主平台的独立可执行文件。",
      "start.cCompiler": "C 编译器",
      "code.terminal": "终端",
      "code.copy": "复制",
      "code.copied": "已复制",
      "code.select": "请选择代码",
      "code.step1": "# 1. 获取项目",
      "code.step2": "# 2. 构建 CLI",
      "code.step3": "# 3. 生成并运行二进制文件",
      "stats.kicker": "可衡量的进展",
      "stats.title": "兼容性来自测试，而不是假设。",
      "stats.lead": "符合性矩阵记录已交付特性、已知缺口和待盘点项目，所有内容都可离线验证。",
      "stats.cases": "A–E 矩阵中的用例",
      "stats.active": "已启用",
      "stats.behaviors": "已实现行为",
      "stats.benchmarks": "算法基准测试",
      "stats.jvm": "二进制 runtime 中",
      "stats.note": "数据记录于仓库 · 版本 {release}",
      "cta.title": "探索。编译。贡献。",
      "cta.body": "代码、规范、基准测试和架构决策全部开放。查看当前状态，一起构建下一步。",
      "cta.button": "在 GitHub 上打开",
      "footer.note": "实验性项目，采用 MIT 或 Apache-2.0 许可证 ·",
      "footer.docs": "文档",
      "footer.specs": "规范",
      "footer.benchmarks": "基准测试",
      "footer.issues": "Issues",
      "libs.metaTitle": "已支持的库 — clojure-native",
      "libs.metaDescription": "clojure-native 已能从源码编译为原生可执行文件、且输出与 JVM 一致的第三方 Clojure 库。",
      "libs.kicker": "外部库合集",
      "libs.titleHtml": "生态中的库，<span class=\"accent\">编译为原生代码。</span>",
      "libs.lead": "15 个第三方库可从上游源码编译为原生可执行文件，每个库的 smoke 程序输出与在 JVM 上完全相同。",
      "libs.statLibs": "个库的输出与 JVM 一致",
      "libs.statProjects": "个合集项目参与测量",
      "libs.statDiffs": "处与 JVM 上 Clojure 1.12.5 的输出差异",
      "libs.tableKicker": "已确认支持",
      "libs.tableTitle": "从上游源码到原生二进制。",
      "libs.tableLead": "每张卡片是一个 smoke 程序：它引入所列 namespaces，并打印对该库真实调用的结果。clojure-native 将程序与库的源码一起编译；二进制的输出与同一程序在 JVM 上的输出逐字节比较。",
      "libs.colNamespaces": "覆盖的 namespaces",
      "libs.colCommit": "上游 commit",
      "libs.colBinary": "二进制",
      "libs.same": "与 JVM 一致",
      "libs.cat.unify": "合一",
      "libs.cat.formats": "数据格式",
      "libs.cat.trees": "树与 zipper",
      "libs.cat.errors": "错误处理",
      "libs.cat.printing": "美化打印",
      "libs.cat.text": "文本与词形",
      "libs.cat.math": "数学",
      "libs.cat.regex": "正则表达式",
      "libs.cat.code": "代码读取",
      "libs.cat.validation": "数据校验",
      "libs.cat.testing": "基于属性的测试",
      "libs.methodLabel": "测量方法",
      "libs.methodBodyHtml": "<strong>合集中的全部 50 个项目都用本 release 的二进制重新编译。</strong>每次构建限制 2 GiB 内存与 300 秒，每个可执行文件限制 120 秒。参照为 JVM 上的 <code>clojure.main</code>（Clojure 1.12.5）。smoke 程序覆盖库的主要 API，但不能替代该库的完整测试套件。依赖受支持互操作范围之外 Java 类的函数可能无法编译。",
      "libs.methodStatus": "50 次构建 · 15 个通过",
      "libs.blockedKicker": "尚不能编译",
      "libs.blockedTitle": "35 个项目存在已识别的阻塞。",
      "libs.blockedLead": "每次构建的第一条诊断说明了缺失之处：宿主类互操作、deftype 形式、依赖 JVM 编译器的宏，或尚未实现的 core 函数。",
      "libs.ctaLibraries": "查看 15 个库",
      "libs.codeComment": ";; 库的 smoke 程序",
      "libs.visualStatus": "输出与 JVM 一致 · 15/15",
      "libs.proofSource": "上游源码",
      "libs.proofBytes": "逐字节比对输出",
      "libs.proofJvm": "JVM 上的 Clojure 1.12.5",
      "libs.proofProjects": "测量 50 个项目",
      "libs.statBlocked": "个项目的阻塞已定位",
      "libs.group.host": "Java 类与方法互操作",
      "libs.group.macro": "构建期宏展开",
      "libs.group.types": "类型、协议与 deftype",
      "libs.group.core": "尚未提供的函数与符号",
      "libs.group.reader": "读取器与正则表达式",
      "libs.group.optional": "source-path 之外的可选依赖",
      "libs.ctaTitle": "希望这里出现其他库？",
      "libs.ctaBody": "请提交 issue，写明项目名称以及 clojure-native 编译它时给出的第一条诊断。",
      "libs.ctaButton": "提交 issue",
    },
  };

  const supportedLanguages = Object.keys(languageConfig);
  const normalizeLanguage = (value) => {
    if (!value) return null;
    const normalized = value.toLowerCase().replace("_", "-");
    if (normalized === "zh" || normalized.startsWith("zh-") || normalized === "cn") {
      return "ch";
    }
    const shortCode = normalized.split("-")[0];
    return supportedLanguages.includes(shortCode) ? shortCode : null;
  };

  const readStoredLanguage = () => {
    try {
      return normalizeLanguage(window.localStorage.getItem("clojure-native-language"));
    } catch {
      return null;
    }
  };

  const detectBrowserLanguage = () => {
    const candidates = navigator.languages?.length ? navigator.languages : [navigator.language];
    return candidates.map(normalizeLanguage).find(Boolean) || null;
  };

  const url = new URL(window.location.href);
  let activeLanguage =
    normalizeLanguage(url.searchParams.get("lang")) ||
    readStoredLanguage() ||
    detectBrowserLanguage() ||
    "pt";

  // Release shown by the `{release}` placeholder. The built-in value is the release this
  // page ships with; `refreshRelease` replaces it with a newer GitHub release tag.
  const releaseRepository = "EwertonDCSilv/clojure-compiler";
  const releaseCacheKey = "clojure-native-release";
  const releaseCacheMs = 60 * 60 * 1000;
  let currentRelease = "0.0.6-alpha.1";

  const translate = (key) => {
    const text = messages[activeLanguage]?.[key] ?? messages.pt[key] ?? key;
    return text.replaceAll("{release}", currentRelease);
  };

  const applyLanguage = (language, updateUrl = false) => {
    activeLanguage = normalizeLanguage(language) || "pt";
    const config = languageConfig[activeLanguage];

    document.documentElement.lang = config.htmlLang;
    document.documentElement.dir = "ltr";

    document.querySelectorAll("[data-i18n]").forEach((element) => {
      element.textContent = translate(element.dataset.i18n);
    });

    document.querySelectorAll("[data-i18n-html]").forEach((element) => {
      element.innerHTML = translate(element.dataset.i18nHtml);
    });

    document.querySelectorAll("[data-i18n-alt]").forEach((element) => {
      element.setAttribute("alt", translate(element.dataset.i18nAlt));
    });

    document.querySelectorAll("[data-i18n-aria-label]").forEach((element) => {
      element.setAttribute("aria-label", translate(element.dataset.i18nAriaLabel));
    });

    document.querySelectorAll("[data-i18n-content]").forEach((element) => {
      element.setAttribute("content", translate(element.dataset.i18nContent));
    });

    const localeMeta = document.querySelector('meta[property="og:locale"]');
    if (localeMeta) localeMeta.setAttribute("content", config.locale);

    const languageButton = document.querySelector("#language-button");
    const currentFlag = document.querySelector("[data-current-language-flag]");
    const currentCode = document.querySelector("[data-current-language-code]");

    if (currentFlag) currentFlag.textContent = config.flag;
    if (currentCode) currentCode.textContent = config.code;
    if (languageButton) {
      languageButton.setAttribute("aria-label", `${translate("language.label")}: ${config.name}`);
    }

    document.querySelectorAll("[data-language]").forEach((option) => {
      option.setAttribute("aria-selected", String(option.dataset.language === activeLanguage));
    });

    try {
      window.localStorage.setItem("clojure-native-language", activeLanguage);
    } catch {
      // The page remains functional when storage is blocked.
    }

    if (updateUrl) {
      const nextUrl = new URL(window.location.href);
      nextUrl.searchParams.set("lang", activeLanguage);
      window.history.replaceState({}, "", nextUrl);
    }

    document.documentElement.classList.add("i18n-ready");
    window.dispatchEvent(
      new CustomEvent("page:languagechange", {
        detail: { language: activeLanguage, htmlLang: config.htmlLang },
      })
    );
  };

  const languageSwitcher = document.querySelector(".language-switcher");
  const languageButton = document.querySelector("#language-button");
  const languageMenu = document.querySelector("#language-menu");
  const languageOptions = [...document.querySelectorAll("[data-language]")];

  const setLanguageMenuOpen = (open) => {
    if (!languageButton || !languageMenu) return;
    languageButton.setAttribute("aria-expanded", String(open));
    languageMenu.hidden = !open;
  };

  const focusLanguageOption = (index) => {
    const normalizedIndex = (index + languageOptions.length) % languageOptions.length;
    languageOptions[normalizedIndex]?.focus();
  };

  languageButton?.addEventListener("click", () => {
    const willOpen = languageButton.getAttribute("aria-expanded") !== "true";
    setLanguageMenuOpen(willOpen);
    if (willOpen) {
      const activeIndex = languageOptions.findIndex(
        (option) => option.dataset.language === activeLanguage
      );
      window.requestAnimationFrame(() => focusLanguageOption(Math.max(activeIndex, 0)));
    }
  });

  languageOptions.forEach((option, index) => {
    option.addEventListener("click", () => {
      applyLanguage(option.dataset.language, true);
      setLanguageMenuOpen(false);
      languageButton?.focus();
    });

    option.addEventListener("keydown", (event) => {
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        focusLanguageOption(index + (event.key === "ArrowDown" ? 1 : -1));
      }

      if (event.key === "Home" || event.key === "End") {
        event.preventDefault();
        focusLanguageOption(event.key === "Home" ? 0 : languageOptions.length - 1);
      }
    });
  });

  document.addEventListener("click", (event) => {
    if (!languageSwitcher?.contains(event.target)) setLanguageMenuOpen(false);
  });

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && languageButton?.getAttribute("aria-expanded") === "true") {
      setLanguageMenuOpen(false);
      languageButton.focus();
    }
  });

  // Compare two SemVer `MAJOR.MINOR.PATCH[-PRERELEASE]` strings; returns a positive number
  // when `a` is newer. A pre-release is older than its release (0.0.6-alpha.1 < 0.0.6),
  // and pre-release identifiers compare numerically when both are numbers, else as text.
  const compareVersions = (a, b) => {
    const [coreA, preA] = a.split("-", 2);
    const [coreB, preB] = b.split("-", 2);
    const pa = coreA.split(".").map(Number);
    const pb = coreB.split(".").map(Number);
    for (let i = 0; i < 3; i += 1) {
      if (pa[i] !== pb[i]) return pa[i] - pb[i];
    }
    if (preA === preB) return 0;
    if (preA === undefined) return 1;
    if (preB === undefined) return -1;
    const ia = preA.split(".");
    const ib = preB.split(".");
    for (let i = 0; i < Math.max(ia.length, ib.length); i += 1) {
      if (ia[i] === undefined) return -1;
      if (ib[i] === undefined) return 1;
      const na = /^\d+$/.test(ia[i]);
      const nb = /^\d+$/.test(ib[i]);
      if (na && nb && Number(ia[i]) !== Number(ib[i])) return Number(ia[i]) - Number(ib[i]);
      if (na !== nb) return na ? -1 : 1;
      if (ia[i] !== ib[i]) return ia[i] < ib[i] ? -1 : 1;
    }
    return 0;
  };

  const readCachedRelease = () => {
    try {
      const cached = JSON.parse(window.sessionStorage.getItem(releaseCacheKey));
      return cached && Date.now() - cached.at < releaseCacheMs ? cached.version : null;
    } catch {
      return null;
    }
  };

  const fetchLatestRelease = async () => {
    // `releases/latest` skips pre-releases, so read the newest entry of the list instead.
    const response = await fetch(
      `https://api.github.com/repos/${releaseRepository}/releases?per_page=1`,
      { headers: { Accept: "application/vnd.github+json" } }
    );
    if (!response.ok) return null;
    const [release] = await response.json();
    const version = release?.tag_name?.replace(/^v/, "");
    try {
      window.sessionStorage.setItem(releaseCacheKey, JSON.stringify({ version, at: Date.now() }));
    } catch {
      // Without storage the page asks GitHub again on the next visit.
    }
    return version;
  };

  // Show the newest published release; keep the built-in value when GitHub is unreachable,
  // rate-limited (60 requests per hour per IP) or still behind the page.
  const refreshRelease = async () => {
    let version = readCachedRelease();
    try {
      version = version ?? (await fetchLatestRelease());
    } catch {
      return;
    }
    if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z]+(?:\.[0-9A-Za-z]+)*)?$/.test(version ?? "")) return;
    if (compareVersions(version, currentRelease) <= 0) return;
    currentRelease = version;
    applyLanguage(activeLanguage);
  };

  window.pageI18n = {
    apply: applyLanguage,
    get language() {
      return activeLanguage;
    },
    get release() {
      return currentRelease;
    },
    t: translate,
  };

  applyLanguage(activeLanguage);
  refreshRelease();
})();

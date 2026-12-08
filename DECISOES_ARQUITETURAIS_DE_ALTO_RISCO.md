# Decisões arquiteturais de alto risco

Este documento registra as decisões de construção do compilador que mais tendem a
gerar **problemas graves**, **incompatibilidade com Clojure/JVM** ou **complexidade
crescente para evoluir o projeto**. Cada item tem evidência no código.

- **Estado verificado:** commit `9d4e33f` (2026-12-08), lido no código e conferido com
  programas compilados pelo `clojure-native` desse commit, comparados ao Clojure/JVM
  1.12.5.
- **Relação com outros documentos:**
  - O [RISK_REGISTER](specs/RISK_REGISTER.md) lista riscos genéricos de projeto.
  - A [COMPATIBILITY_SPEC](specs/COMPATIBILITY_SPEC.md) cataloga divergências
    aceitas.
  - Aqui ficam as decisões concretas que já estão no código e cujo custo de reversão
    cresce a cada fixture, função do core ou classe registrada.
- **Números de linha** valem para o commit acima; ao atualizar o documento, confira de
  novo.
- **Como foi medido:**
  - Leitura do código e das specs.
  - Um teste diferencial: 159 expressões, cada uma compilada isoladamente, com a
    saída comparada à da JVM. 86 divergiram; parte é limitação declarada, parte é
    divergência silenciosa.
  - Uma medição de cobertura: todas as 600 funções públicas do `clojure.core` 1.12.5
    referenciadas como valor num único build. O roteiro está em
    [Como reproduzir](#como-reproduzir).

## Resumo

Legenda: **I** = incompatibilidade com a JVM, **P** = problema em produção,
**E** = custo para evoluir. **Silenciosa** = produz um resultado plausível, mas
diferente da JVM, sem erro nem aviso.

| ID | Decisão | Tipo | Gravidade | Silenciosa |
| --- | --- | :--: | :--: | :--: |
| D1 | Sequências são eagers; não existe `lazy-seq` | I P E | Crítica | sim |
| D2 | Falhas do runtime encerram o processo (`die`/`exit`) | I P E | Crítica | não |
| D3 | Runtime single-threaded por construção | I P E | Crítica (evolução) | parcial |
| D4 | Valores sem metadados (`meta` → nil, `with-meta` → no-op) | I E | Alta | sim |
| D5 | Hash degenerado para chaves que não são inteiro, string, keyword ou símbolo | P E | Alta | sim |
| D6 | Tipos não são classes; códigos de tipo duplicados à mão | I E | Alta | sim |
| D7 | Inteiros de 63 bits, sem Ratio/BigInt; `(/ 1 2)` → `0.5` | I | Alta | sim |
| D8 | Classes do JDK reimplementadas nativamente (J1–J10) | I P E | Alta | parcial |
| D9 | Três implementações da semântica Clojure | E | Alta | — |
| D10 | GC com shadow stack global fixo e rooting manual em C | P E | Alta | não |
| D11 | Ordenação total implícita, com desempate por endereço de memória | I P | Média | sim |
| D12 | Strings UTF-8 com índices UTF-16 na API Java | P | Média | não |
| D13 | Exceções nativas como `ex-info` `:kind`, não como classes JVM | I | Média | parcial |
| D14 | Arrays: nenhum array Java; bytes imutáveis e sem sinal | I E | Média | não |
| D15 | Mundo fechado: sem `eval`, `require` ou `resolve` em tempo de execução | I | Média | não |
| D16 | Runtime só POSIX; CI só Linux | E | Média | — |
| D17 | ABI Rust ↔ C e código monolítico sincronizados à mão | E | Média | — |
| D18 | Pequenas lacunas de linguagem (`()` literal, keywords não internadas) | I | Baixa | não |
| D19 | Doubles impressos com 6 dígitos significativos | I P | Crítica | sim |
| D20 | Ponto flutuante não segue IEEE na divisão por zero | I P | Alta | não |
| D21 | Records e métodos de protocolo sem namespace | I E | Alta | não |
| D22 | `dissoc` de campo de record derruba o processo | I P | Média | não |
| D23 | Cobertura do `clojure.core`: 383 de 600 funções não resolvem como valor | I | Alta | não |
| D24 | Reader sem literais comuns (`0xFF`, `##Inf`, `#inst`, `#uuid`) | I | Média | não |
| D25 | Recursão profunda causa segfault | P | Alta | não |
| D26 | Valores que não são exceção podem ser lançados | I | Média | parcial |
| D27 | Sem relógio, `sleep`, aleatoriedade nem `Math` | I P | Alta | não |
| D28 | Divergências menores de impressão, Unicode e identidade | I | Baixa | sim |

A seção [Regra de ouro violada](#regra-de-ouro-violada) mostra onde o projeto contraria a
própria política de "nunca silenciar uma incompatibilidade". A seção
[Documentação divergente do código](#documentação-divergente-do-código) lista specs que
descrevem um comportamento diferente do implementado.

---

## D1 — Sequências são eagers; não existe `lazy-seq`

- **Decisão:** `map`, `filter`, `range`, `repeat`, `map-indexed` e afins devolvem listas
  já realizadas. Não há tipo de sequência preguiçosa no runtime.
- **Evidência:**
  - [core_compiled.clj:83](src/compiler/clojure-native-cli/src/core_compiled.clj#L83)
    (`map`: "not lazy or chunked");
  - `repeat` (L136, "no general lazy seqs natively");
  - `range` (L162, sem a forma infinita `(range)`).
- **Consequências:**
  - Sequências infinitas (`(range)`, `iterate`, `cycle`, `repeat` sem `n`) não existem
    ou não terminam.
  - Efeitos colaterais mudam de momento. `(map println xs)` imprime mesmo quando o
    resultado nunca é consumido; na JVM, não imprime. Leituras e escritas em I/O dentro
    de `map`/`for` acontecem fora da ordem esperada.
  - O consumo de memória é proporcional à coleção inteira, mesmo quando só os
    primeiros itens são usados (`(first (map f grande))`).
  - Bibliotecas que dependem de preguiça (`line-seq`, paginação, streams de request)
    mudam de comportamento sem erro.
- **Custo de evoluir:**
  - Introduzir `lazy-seq` exige um tipo novo no runtime, com thunk e cache, além de
    marcação no GC. O RISK_REGISTER R3 já prevê ciclos.
  - Exige também reescrever cada função de sequência do core e revisar todas as
    fixtures que hoje observam a ordem eager dos efeitos.
  - Cada função eager adicionada ao core aumenta esse custo.
- **Mitigação:**
  - Registrar uma ADR sobre o modelo de sequências antes de crescer o core.
  - Até lá, rejeitar em compilação as formas que dependem de preguiça: `(range)`,
    `iterate`, `cycle`, `lazy-seq`, `repeatedly` sem `n`.
  - Marcar como divergência documentada os casos em que efeitos aparecem dentro de
    `map`/`for`.

## D2 — Falhas do runtime encerram o processo

- **Decisão:** erros de tipo, aritméticos, de índice e de despacho chamam `die()` ou
  `exit(1)` no runtime C, em vez de lançar uma exceção capturável.
- **Evidência:**
  - `die` é `fprintf` + `exit(1)`
    ([10_gc.c:61](src/compiler/clojure-codegen/runtime/10_gc.c#L61)).
  - Há 137 chamadas a `die(` e mais 16 `exit(1)` diretos no runtime.
  - `cljn_no_method`
    ([60_records_and_dispatch.c:75](src/compiler/clojure-codegen/runtime/60_records_and_dispatch.c#L75))
    encerra quando falta a implementação de um protocolo.
  - Executado: `(try (first 5) (catch Exception e :caught))` encerra com
    `erro: first: não é uma sequência`.
  - Executado: `(try (+ 4611686018427387903 1) (catch Exception ...))` encerra com
    `erro: overflow em +`.
- **Consequências:**
  - Um servidor (Pedestal, HTTP) morre inteiro por um erro de tipo em um único
    request; interceptors de erro nunca recebem a exceção.
  - `try`/`catch` só funciona para `throw` explícito.
  - Código que captura `ArithmeticException`, `ClassCastException` ou
    `IndexOutOfBoundsException` nunca entra no `catch`.
- **Custo de evoluir:**
  - Cada `die` precisa virar um `throw` capturável que restaure `gc_sp`, a contagem de
    `gc_disabled` e os recursos abertos durante o `longjmp`.
  - Quanto mais funções C seguirem o padrão `die`, mais pontos terão de ser auditados
    para rooting e unwinding.
- **Mitigação:**
  - Criar um helper único `rt_throw(kind, msg)` e proibir `die` em código novo, exceto
    para invariantes internas (memória esgotada, corrupção).
  - Migrar por família: aritmética, depois sequências, depois despacho.
  - Medir o progresso pela contagem de `die(`.

## D3 — Runtime single-threaded por construção

- **Decisão:**
  - O runtime assume uma única thread.
  - `future` roda o corpo na hora, na thread chamadora
    ([core_compiled.clj:1226](src/compiler/clojure-native-cli/src/core_compiled.clj#L1226)).
  - `swap!` aplica `f` uma vez, sem compare-and-set (L494).
  - `core.async` roda os blocos `go` na mesma thread
    ([ADR-0023](specs/adr/0023-single-threaded-core-async-subset.md)).
- **Evidência estrutural:**
  - Um único shadow stack global, `Value gc_stack[GC_STACK_CAP]`
    ([10_gc.c:13](src/compiler/clojure-codegen/runtime/10_gc.c#L13)).
  - Cerca de 20 variáveis globais `static` no runtime, como a `method_table` de
    protocolos e multimétodos e os registros de I/O.
  - O GC não tem safepoints.
- **Consequências:**
  - Padrões que dependem de concorrência travam ou mudam de ordem. Exemplo: um
    `future` que espera uma `promise` entregue depois por quem o criou fica bloqueado
    para sempre.
  - Um servidor não atende requests em paralelo.
  - Bibliotecas que usam `pmap`, agents ou locks não têm o efeito esperado.
- **Custo de evoluir:**
  - Threads exigem um shadow stack por thread, safepoints e parada coordenada do GC.
  - Exigem também refs atômicos e sincronização de todas as tabelas globais.
  - Na prática é uma reescrita do núcleo do runtime e do contrato de rooting do
    codegen. Cada novo global ou cache sem sincronização aumenta esse custo.
- **Mitigação:**
  - Decidir em ADR o modelo de concorrência alvo (threads do SO com GC
    stop-the-world, ou isolados por thread) antes de adicionar novos globais.
  - Registrar cada global novo com `INVARIANT:` e um plano de thread-safety.

## D4 — Valores sem metadados

- **Decisão:** `meta` devolve `nil` e `with-meta` devolve o valor inalterado
  ([core_compiled.clj:712-720](src/compiler/clojure-native-cli/src/core_compiled.clj#L712)).
- **Consequências:**
  - Silenciosa: código que anexa metadados e depois os lê recebe `nil`, sem erro.
  - Afeta protocolos com `:extend-via-metadata`, `vary-meta`, `:arglists` e `:doc` em
    runtime, e bibliotecas como component, spec e integrant, que guardam informação em
    metadados.
- **Custo de evoluir:**
  - Suportar metadados exige um campo em cada objeto do heap, ou um objeto envoltório.
  - Isso muda o layout e a ABI dos objetos, e a igualdade e o hash precisam ignorar o
    campo.
  - Cada tipo novo de objeto criado sem esse campo encarece a mudança.
- **Mitigação:**
  - Reservar agora um slot ou bit de metadados no cabeçalho dos objetos de coleção.
  - Até haver suporte real, fazer `with-meta` com mapa não vazio gerar erro, não no-op.

## D5 — Hash degenerado para chaves compostas e outros tipos

- **Decisão:** `cljn_hash` só calcula hash para fixnums, strings, keywords, símbolos e
  as constantes. Todo o resto (vetores, mapas, sets, records, doubles, chars, objetos
  host) devolve a constante `7`
  ([40_hash_collections.c:98-114](src/compiler/clojure-codegen/runtime/40_hash_collections.c#L98)).
- **Consequências:**
  - Um mapa ou set com mais de 8 entradas usa HAMT. Se as chaves são vetores, mapas,
    chars ou doubles, todas colidem: a busca vira linear e a inserção quadrática. Por
    exemplo, `frequencies` sobre caracteres de um texto grande, ou mapas com chave
    `[x y]`.
  - `hash` nem existe como função nativa.
- **Custo de evoluir:**
  - Corrigir o hash muda a ordem de iteração de todo hash map e hash set com mais de 8
    entradas.
  - Isso muda a saída impressa, e portanto `expected.stdout` de fixtures.
  - Quanto mais fixtures imprimirem mapas grandes, maior o diff no dia da correção.
- **Mitigação:**
  - Implementar já um hash estrutural, combinando os hashes dos elementos como no
    `hasheq` do Clojure.
  - Garantir que `=` e `hash` continuem coerentes entre representações (array-map ×
    HAMT, Byte × Long).
  - Revisar e congelar a ordem uma única vez.

## D6 — Tipos não são classes; códigos de tipo duplicados à mão

- **Decisão:**
  - `class`/`type` devolvem o **símbolo** do nome da classe, e um nome de classe usado
    como valor também avalia para esse símbolo.
  - Records têm como tipo uma keyword (`:R`).
  - O despacho de protocolos usa uma chave numérica exata por tipo de valor.
- **Evidência (executada):**

  | Expressão | Nativo | JVM |
  | --- | --- | --- |
  | `(= String 'java.lang.String)` | `true` | `false` |
  | `(class \a)` | `java.lang.Object` | `java.lang.Character` |
  | `(type (->R 1))` | `:R` | `p.R` |

- **Duplicação:** os códigos 1000–1019 aparecem em quatro lugares, sincronizados à mão:
  - `dispatch_code` em
    [type_names.rs:38](src/compiler/clojure-analyzer/src/type_names.rs#L38);
  - `cljn_type_key` em
    [60_records_and_dispatch.c:33](src/compiler/clojure-codegen/runtime/60_records_and_dispatch.c#L33);
  - os `CLASS_CODE_*` em `105_class_hierarchy.c`;
  - `builtin-type` no core.

  A lista `HIERARCHY_CLASSES` ([type_names.rs:148](src/compiler/clojure-analyzer/src/type_names.rs#L148))
  replica a tabela `class_parents` do C.
- **Consequências:**
  - `extend-protocol` sobre `Number` cobre só fixnums: nem doubles nem Bytes.
  - `Double`, `Character` e `Object` não têm chave de despacho (E0100), e não há
    herança no despacho de protocolos.
  - Reflexão, `Class/forName` e `.getSuperclass` não têm base.
- **Custo de evoluir:** cada tipo novo (o Byte do #461, por exemplo) exige editar 4 a 5
  arquivos em três linguagens, e um esquecimento gera divergência silenciosa.
- **Mitigação:**
  - Gerar a tabela de tipos (código, classe, pais) a partir de uma única fonte, como um
    arquivo de dados lido pelo `build.rs`, emitindo Rust, C e Clojure.
  - Fazer o despacho de protocolos subir a hierarquia de classes, com fallback para
    `Object`.

## D7 — Inteiros de 63 bits, sem Ratio/BigInt

- **Decisão:**
  - Fixnum no intervalo `[-2^62, 2^62-1]`, não o `long` de 64 bits.
  - Sem `Ratio` e sem `BigInt`.
  - Overflow encerra o processo (D2).
- **Evidência (executada):** `(/ 1 2)` devolve `0.5` na versão nativa; na JVM devolve
  `1/2`. A COMPATIBILITY_SPEC e a LANGUAGE_SCOPE dizem que deveria ser um erro.
- **Consequências:**
  - `Long/MAX_VALUE` não é representável.
  - Algoritmos que dependem de aritmética de 64 bits com wraparound (FNV, murmur,
    geradores pseudoaleatórios, `unchecked-*`) não funcionam.
  - Operações de bits (`bit-and`, `bit-shift-*`), `rem`, `==` e `hash` não existem.
  - Divisões inteiras inexatas produzem `double` sem aviso.
- **Custo de evoluir:**
  - O intervalo de 63 bits está embutido nos fast paths gerados, no `MK_FIX`, nos
    parsers (`Long/parseLong` documenta o limite) e nas otimizações de IR (ADR-0014 e
    ADR-0015).
  - Chegar a 64 bits exige boxing de longs grandes e uma revisão de todo o caminho
    aritmético.
- **Mitigação:**
  - Fazer `(/ a b)` inexato entre inteiros gerar erro, como a spec promete.
  - Implementar as operações de bits e `rem`.
  - Decidir em ADR se `long` de 64 bits terá um caminho boxeado.

## D8 — Classes do JDK reimplementadas nativamente

Esta é a decisão com maior impacto sobre a compatibilidade com Java. O projeto não
executa o JDK. Ele **reescreve em Clojure, dentro do core compilado**, cada classe e
membro do JDK que o código alcança
([ADR-0021](specs/adr/0021-native-host-class-registry.md)). A alternativa,
`build --jvm-interop`
([ADR-0024](specs/adr/0024-transitive-native-compilation-and-jvm-boundary.md)), chama
uma JVM real só para o que está fora desse registro. Os riscos estão divididos em J1 a
J10.

### J1 — Escala sem limite

- **Estado:**
  - 52 classes `java.*` registradas em
    [host_classes.rs](src/compiler/clojure-analyzer/src/host_classes.rs),
    `host_classes/java_io.rs` e `host_classes/java_nio.rs`;
  - 136 funções `__cljn-host-*` no core;
  - a família `java.lang` (String, StringBuilder, Throwable e subclasses, Integer, Long,
    Math, System, Thread, Class...);
  - `java.io` (streams, Reader/Writer, File) e `java.nio` (ByteBuffer, channels);
  - `java.net.URLEncoder`/`URLDecoder`, `java.util.regex` e `AtomicLong`.
- **Tendência:** só o `ring.util.codec` abriu 4 issues (#452, #453, #461, #462) para
  `Charset`, `Base64`, `StringTokenizer`, `MapEntry` e arrays. O ecossistema Clojure
  usa muito mais: `java.time`, `java.util.UUID`, `java.util.concurrent`, `java.net.URI`,
  `java.security.MessageDigest`, `javax.crypto`, `java.text`. Nada disso existe.
- **Risco:** o custo cresce com a superfície do JDK que as bibliotecas alcançam, não
  com o tamanho do programa do usuário. Cada membro novo exige registro, função no
  core, testes e caso de oráculo.

### J2 — Despacho por nome de método, não por classe

- **Decisão:** todos os métodos de mesmo nome e aridade, de qualquer classe, viram uma
  única função `__cljn-host-<método>-<aridade>`
  ([host_classes.rs:539](src/compiler/clojure-analyzer/src/host_classes.rs#L539)), que
  despacha com `cond` pelo tipo do receptor em tempo de execução.
- **Evidência:**
  - `__cljn-host-getName-0` atende `Class`, `Thread`, o `Logger` do slf4j e `File`.
  - `__cljn-host-length-0` atende `String`, `StringBuilder` e `File`.
- **Consequências:**
  - O analisador aceita `(.m x)` se **qualquer** classe registrada tiver `m` com essa
    aridade ([interop.rs:158](src/compiler/clojure-analyzer/src/interop.rs#L158)).
    `(.length 42)` compila e só falha em execução com `:unsupported-host-call`. Na
    JVM, sem type hint, também falharia em execução, mas por reflexão e com
    `IllegalArgumentException`.
  - Cada classe nova com nome de método comum (`get`, `size`, `close`, `read`,
    `write`, `getName`) aumenta funções compartilhadas por classes sem relação entre
    si. Uma ordem errada nos ramos do `cond` despacha para a implementação errada.
- **Mitigação:** gerar funções por classe e membro (`__cljn-host-String-length-0`) e
  deixar a função compartilhada só como despachante gerado automaticamente.

### J3 — Stubs que compilam e falham em execução

- **Decisão:** alguns membros existem no registro só para que o Pedestal compile:
  - `Class.getMethod` e `Method.invoke` sempre lançam `:unsupported-host-call`, sem
    reflexão nativa;
  - `ClassLoader.loadClass` sempre lança `ClassNotFoundException`.
- **Evidência:** comentários de `REFLECT_METHOD` e `CLASS_LOADER` em `host_classes.rs`
  (#367) e as funções `__cljn-host-invoke-2`, `__cljn-host-getMethod-2` e
  `__cljn-host-loadClass-1` no core.
- **Risco:** a política do projeto é "erro de compilação por padrão". Aqui, a falha foi
  movida para a execução e só aparece no caminho que chama o stub. Um build verde não
  garante que o programa funciona.
- **Mitigação:**
  - Marcar stubs no registro (`stub: true`) e emitir um aviso de compilação a cada uso.
  - Listar os stubs num relatório do `build`.

### J4 — Aproximações semânticas silenciosas

Membros que existem, mas não se comportam como no JDK:

| Membro | Nativo | JDK |
| --- | --- | --- |
| `Throwable.getStackTrace`, `Thread.getStackTrace` | vetor vazio | frames reais |
| `Thread/currentThread` | sempre o mesmo objeto `main` | thread corrente |
| `AtomicLong` | caixa mutável sem atomicidade | CAS atômico |
| `future` / `ExecutionException` | corpo roda na hora, na thread chamadora | outra thread |
| `PipedInputStream` | lê tudo o que o escritor já produziu (uma thread) | bloqueia entre threads |
| `URLEncoder`/`URLDecoder`, `getBytes`, `InputStreamReader` | só UTF-8 | qualquer charset instalado |
| `Long/parseLong` | intervalo de 63 bits | 64 bits |
| `Compiler/CHAR_MAP` | mesmas entradas, outra ordem de iteração | hash map da JVM |
| `System/console` | sempre `nil` | console quando há terminal |

- **Risco:** bibliotecas que formatam exceções, como `clj-commons.format.exceptions` e o
  log do Pedestal, produzem saída vazia sem erro. Código concorrente "funciona" em
  testes e falha no uso real.

### J5 — Objetos Java não são objetos Java

- **Decisão:**
  - Valores de classe são símbolos: `(.getClass x)` e `String` como valor são o
    símbolo `java.lang.String`.
  - Exceções são objetos host internos, com classe, mensagem, causa e dados.
  - `instance?` e `catch` só conhecem a hierarquia das classes registradas.
- **Consequências:**
  - `(= String 'java.lang.String)` é `true`.
  - `catch` de uma superclasse não registrada é E0140.
  - Uma interface Java implementada por uma classe registrada só existe se constar da
    tabela de hierarquia.
- **Relacionado:** D6 e D13.

### J6 — Versão do JDK implícita

- **Estado:** parte do comportamento segue o JDK 18 ou posterior; por exemplo, o
  charset padrão é UTF-8 "as on JDK 18 and later" em `getBytes`. A hierarquia de
  classes foi gerada no JDK 21; por isso `java.util.SequencedCollection` aparece em
  `instance?`.
- **Risco:** não existe um contrato "o comportamento alvo é o do JDK N". Quando o JDK
  muda uma assinatura, o charset padrão ou as interfaces implementadas, não há como
  saber quais reimplementações seguem qual versão.
- **Mitigação:** fixar a versão alvo do JDK num documento e no `case.toml` do oráculo,
  e registrar em cada classe a versão de referência.

### J7 — Fidelidade verificada só manualmente

- **Estado:** o oráculo Clojure/JVM é manual (`make compatibility-oracle`); o
  [ci.yml](.github/workflows/ci.yml) não o executa, por decisão de projeto: a CI nativa
  não depende da JVM.
- **Risco:** uma regressão de fidelidade só é detectada quando alguém roda o oráculo.
  Fixtures com `oracle = "equal"` congelam o resultado de uma execução antiga da JVM,
  mas novos membros entram com casos escritos à mão.
- **Mitigação:**
  - Um job de CI separado, opcional e não bloqueante, com JDK fixado, rodando
    `oracle --check` semanalmente.
  - Exigir que todo membro novo do registro tenha um caso `oracle = "equal"`.

### J8 — Duas vias para a mesma classe

- **Decisão:** com `--jvm-interop`, um membro **registrado** continua nativo para
  receptores nativos; um membro não registrado vai para a JVM.
- **Consequências:**
  - O mesmo código dá resultados diferentes conforme o registro. Por exemplo,
    `URLEncoder/encode` nativo só aceita UTF-8; o bridgeado aceita qualquer charset.
  - Registrar uma classe numa versão futura muda o comportamento de programas que
    antes passavam pela JVM, sem nenhuma mudança no código deles.
- **Mitigação:**
  - Para cada classe registrada, um teste diferencial "nativo × ponte JVM".
  - Um critério escrito para decidir quando uma classe é registrada e quando fica na
    ponte.

### J9 — Proveniência e licença

Ponto a **verificar**; não é uma conclusão jurídica.

- **Estado:**
  - Docstrings do core dizem seguir "the JDK algorithms", por exemplo no
    `URLEncoder`/`URLDecoder`.
  - O core reproduz a tabela `CHAR_MAP` do Clojure 1.12.5, que é EPL-1.0.
  - O provedor slf4j espelha o slf4j-simple.
  - O workspace declara `license = "MIT OR Apache-2.0"` no
    [Cargo.toml](Cargo.toml), mas **não há arquivo LICENSE na raiz** do repositório.
- **Risco:**
  - Se alguma reimplementação foi traduzida do código-fonte do OpenJDK (GPLv2 com
    Classpath Exception), e não da especificação ou do Javadoc, isso cria uma questão
    de licença para um projeto MIT/Apache.
  - O mesmo vale para dados copiados do Clojure (EPL).
- **Mitigação:**
  - Adicionar `LICENSE-MIT` e `LICENSE-APACHE` na raiz.
  - Registrar, por classe, a fonte usada (especificação, Javadoc ou comportamento
    observado pelo oráculo).
  - Manter os dados copiados de terceiros com aviso de origem e licença, como já é
    feito com as fontes Ring e Pedestal fixadas.

### J10 — Segurança ao reimplementar classes sensíveis

- **Risco:** a próxima onda inclui `Base64` (#452) e, no ecossistema, `MessageDigest`,
  `SecureRandom`, `javax.crypto` e `UUID`. Um erro numa reimplementação dessas é um
  bug de segurança (decodificação aceitando entrada inválida, hash incorreto,
  aleatoriedade fraca), não só uma incompatibilidade.
- **Mitigação:**
  - Não reimplementar criptografia em Clojure: usar a ponte JVM ou uma biblioteca C
    auditada, com contrato próprio.
  - Para codecs (Base64, URL), usar fuzzing diferencial contra o JDK.

## D9 — Três implementações da semântica Clojure

- **Decisão:** a semântica existe em três lugares:
  - o core compilado ([core_compiled.clj](src/compiler/clojure-native-cli/src/core_compiled.clj),
    3508 linhas);
  - o interpretador de build-time que executa macros (`clojure-interp`, cerca de 3 mil
    linhas Rust, mais `core.clj` e `strings.clj`, que reimplementam `clojure.string` e
    regex para macros, #429);
  - as expansões e primitivas em Rust no analisador (`expand.rs`, `primitives.rs`).
- **Consequências:**
  - Uma macro pode se comportar de forma diferente em build-time e em runtime
    (RISK_REGISTER R19).
  - Correções precisam ser replicadas; a regex do interpretador e a do runtime
    (ADR-0022) já são implementações distintas.
- **Custo de evoluir:** cada recurso que macros reais usam precisa ser feito duas vezes,
  com dois conjuntos de testes.
- **Mitigação:**
  - Executar macros sobre o mesmo core compilado: compilar e carregar o core no
    processo do compilador, ou um modo de JIT com Cranelift.
  - Ou, no mínimo, uma suíte diferencial interpretador × binário para cada função
    compartilhada.

## D10 — GC com shadow stack global fixo e rooting manual

- **Decisão:**
  - Mark-sweep não-móvel.
  - Raízes num shadow stack global de 4M slots
    ([10_gc.c:12](src/compiler/clojure-codegen/runtime/10_gc.c#L12)); estourar a
    capacidade encerra o processo.
  - Cada função C faz `cljn_gc_push`/`cljn_gc_popn` à mão, ou abre regiões
    `gc_disabled`.
- **Consequências:**
  - Um esquecimento de rooting é corrupção de memória. Ela só aparece com
    `CLJN_GC_STRESS=1` ou sob sanitizers, e só nos caminhos que os testes exercitam.
  - Recursão profunda que não esteja em `recur` encerra o processo por
    `overflow do shadow-stack`.
- **Custo de evoluir:**
  - Um GC móvel ou geracional exigiria barreiras e reescrita da disciplina de rooting
    de todo o runtime e do codegen.
  - Concorrência depende disso (D3).
- **Mitigação:**
  - Manter o GC stress obrigatório nas fixtures (`gc_stress = true`).
  - Adicionar um verificador estático simples de push/pop balanceado no C.
  - Converter o overflow do shadow stack em erro capturável (`StackOverflowError`).

## D11 — Ordenação total implícita

- **Decisão:** `compare_raw`
  ([50_sorted_collections.c:47](src/compiler/clojure-codegen/runtime/50_sorted_collections.c#L47))
  ordena tipos misturados por "classe de ordenação". Para compostos iguais em classe,
  desempata pelo **endereço de memória**.
- **Evidência (executada):**
  - `(sort [:b 1 "a" :a 2])` devolve `(1 2 a :a :b)`; a JVM lança
    `ClassCastException`.
  - `(compare 1 "a")` devolve `-1`; a JVM lança erro.
  - `(compare nil 1)` devolve `1` e `(sort [nil 1])` devolve `(1 nil)`. Na JVM, `nil`
    vem antes de tudo: `-1` e `(nil 1)`. O `nil` cai na última "classe de ordenação".
- **Consequências:**
  - Bugs de tipo passam despercebidos.
  - Sorted sets e sorted maps com chaves compostas têm ordem que depende da alocação;
    mudanças no alocador ou no GC alteram a saída.
- **Mitigação:** lançar erro para tipos não comparáveis, como a JVM, e implementar
  `Comparable` só onde a JVM implementa.

## D12 — Strings UTF-8 com índices UTF-16

- **Decisão:** strings são WTF-8 internamente, mas `length`, `charAt`, `substring` e
  `indexOf` seguem índices UTF-16, como na JVM (ADR-0021 §5;
  COMPATIBILITY_SPEC, linhas 70 a 84).
- **Consequências:** indexar é O(n), com atalho para texto só ASCII. Um laço
  `(dotimes [i (count s)] (.charAt s i))` vira O(n²) em textos não-ASCII, como
  parsers, tokenizers e o codec de URL.
- **Mitigação:** cachear o mapa de índices UTF-16 por string, ou um flag "só ASCII"
  no objeto `Str`, calculado na criação.

## D13 — Erros nativos como `ex-info` `:kind`

- **Decisão:** onde a JVM lança uma classe específica, o core lança `ex-info` com
  `:kind`. Exemplo: `host-unsupported`
  ([core_compiled.clj:817](src/compiler/clojure-native-cli/src/core_compiled.clj#L817))
  lança `:unsupported-host-call` onde a JVM lança `IllegalArgumentException`.
- **Consequências:** `(catch IllegalArgumentException e ...)` não captura esses erros;
  só `Exception`/`Throwable` capturam. Código portado da JVM perde o tratamento
  específico.
- **Mitigação:** criar os erros nativos como instâncias das classes registradas
  correspondentes, como já é feito para `NumberFormatException` e
  `IllegalArgumentException` em `byte`, com `ex-data` opcional.

## D14 — Arrays

- **Decisão:**
  - Não existem arrays Java: `make-array` lança
    ([core_compiled.clj:1904](src/compiler/clojure-native-cli/src/core_compiled.clj#L1904)).
  - Bytes são `T_BYTES` **imutáveis** com valores **sem sinal**, 0..255
    ([130_io.c:279](src/compiler/clojure-codegen/runtime/130_io.c#L279)), expostos pela
    API `cljn.io`.
- **Consequências:**
  - `byte-array`, `aset`, `aget`, `into-array` e `object-array` faltam; código de
    performance e interop depende deles.
  - O #452 precisa introduzir mutação e uma visão com sinal (elementos Byte, #461)
    sobre o mesmo tipo que `cljn.io` expõe sem sinal. São duas APIs com semânticas
    diferentes sobre o mesmo objeto.
- **Mitigação:** definir num único documento o contrato de arrays nativos (mutáveis,
  tipados, com sinal) e manter `cljn.io` como uma visão explícita sobre eles.

## D15 — Mundo fechado

- **Decisão:**
  - Compilação AOT do programa inteiro, com Vars globais indexadas (ADR-0013).
  - `eval` sempre lança (L1951); não há `require`, `resolve` ou `requiring-resolve` em
    tempo de execução.
  - `ns-unmap` só em build-time (#433).
- **Consequências:** plugins, carregamento condicional de namespaces e configuração por
  nome de função resolvido em runtime não funcionam. Bibliotecas usam isso para
  dependências opcionais.
- **Mitigação:** resolver em build-time os casos estáticos (`requiring-resolve` com
  símbolo literal) e gerar erro de compilação nos dinâmicos.

## D16 — Runtime só POSIX; CI só Linux

- **Decisão:** o runtime inclui `unistd.h` e `sys/socket.h` e usa `dlopen` na ponte JVM.
  O CI ([ci.yml](.github/workflows/ci.yml)) roda só em `ubuntu-latest`.
- **Divergência:** o RISK_REGISTER R8 diz "Windows na matriz desde a Fase 0", mas não
  há job Windows nem camada de abstração de plataforma no runtime.
- **Mitigação:** decidir oficialmente se Windows é alvo. Se for, isolar syscalls numa
  camada de plataforma antes que mais I/O (#455, servidores) seja escrito diretamente
  sobre POSIX.

## D17 — ABI e código monolítico sincronizados à mão

- **Decisão:**
  - O runtime C é uma única unidade de tradução, montada por concatenação de
    fragmentos.
  - As assinaturas e constantes (`NIL`, `FALSEV`, tags) são repetidas em
    `runtime_abi.rs`/`constants.rs` e em `00_types.c`.
  - Arquivos grandes mantidos por exceção: `clojure-codegen/src/lib.rs` (3060 linhas,
    allowlist #181), `ir_adapter.rs` (1113), `core_compiled.clj` (3508) e `130_io.c`
    (843, acima do limite de 800 da regra de C).
  - O core tem uma lista `declare` manual para o linter, que já deixou um commit
    falhar no pre-commit.
- **Consequências:**
  - Uma assinatura divergente entre Rust e C não é detectada em compilação.
  - Arquivos grandes concentram conflitos de merge, que acontecem a cada PR que toca o
    core ou o CHANGELOG.
- **Mitigação:**
  - Gerar as declarações Rust a partir dos protótipos C, ou o contrário.
  - Dividir o core compilado por domínio (números, strings, host, I/O), carregados em
    ordem fixa.

## D18 — Pequenas lacunas de linguagem

- O literal `()` não avaliado é rejeitado:
  [analysis.rs:259](src/compiler/clojure-analyzer/src/analysis.rs#L259), "lista vazia
  não é compilável"; na JVM, é a lista vazia. Apareceu ao escrever o próprio core.
- Keywords não são internadas: `identical?` tem um caso especial
  ([80_core_operations.c:198](src/compiler/clojure-codegen/runtime/80_core_operations.c#L198)),
  e a igualdade de keywords compara bytes a cada chamada.
- Transients não invalidam após `persistent!` (COMPATIBILITY_SPEC).

## D19 — Doubles impressos com 6 dígitos significativos

- **Decisão:** o printer formata doubles com `snprintf("%g")`
  ([90_print.c:435](src/compiler/clojure-codegen/runtime/90_print.c#L435)), ou seja,
  com 6 dígitos significativos.
- **Evidência (executada):**

  | Expressão | Nativo | JVM |
  | --- | --- | --- |
  | `(+ 0.1 0.2)` | `0.3` | `0.30000000000000004` |
  | `(/ 2.0 3)` | `0.666667` | `0.6666666666666666` |
  | `123456789.123` | `1.23457e+08` | `1.23456789123E8` |
  | `(* 1.0 1234567)` | `1.23457e+06` | `1234567.0` |
  | `1e10` | `1e+10` | `1.0E10` |
  | `(str 3.14159265358979)` | `3.14159` | `3.14159265358979` |

- **Consequências:**
  - Um double impresso e lido de volta não é o mesmo número: `(= 0.3 (+ 0.1 0.2))` é
    `false`, mas os dois imprimem `0.3`.
  - Todo `str`, `pr-str`, `println`, log e resposta HTTP com doubles perde precisão
    sem aviso; em EDN, JSON ou valores monetários, isso corrompe dados.
  - A notação científica (`1e+10`) nem é a sintaxe que o reader de Clojure espera
    (`1.0E10`).
- **Mitigação:** usar o algoritmo de menor representação que faz ida e volta, como o
  `Double.toString` do Java (Ryu, ou `%.17g` com redução), e o formato de expoente
  `E` da JVM. É uma correção pequena e localizada, mas muda `expected.stdout` de
  fixtures com doubles: quanto antes, melhor.

## D20 — Ponto flutuante não segue IEEE na divisão por zero

- **Decisão:** `cljn_div` trata o divisor `0.0` como erro fatal
  (`die("divisão por zero")`), mesmo com operandos double.
- **Evidência (executada):** `(/ 1.0 0)` encerra o processo; a JVM devolve `##Inf`.
  `(/ 0.0 0)` encerra; a JVM devolve `##NaN`.
- **Divergência de spec:** a LANGUAGE_SCOPE diz "Ponto flutuante → `f64`, semântica
  IEEE-754".
- **Consequências:** cálculos estatísticos e normalizações que dependem de `Inf`/`NaN`
  derrubam o programa. Os literais `##Inf`, `##-Inf` e `##NaN` também não são lidos
  (D24).
- **Mitigação:** dividir doubles pelo IEEE, deixando o erro só para inteiros, e
  suportar os literais e `NaN?`/`infinite?`.

## D21 — Records e métodos de protocolo sem namespace

- **Decisão:**
  - Funções definidas com `defn` recebem o nome qualificado pelo namespace.
  - O construtor `->Name` de um record é registrado com o nome curto
    ([top_level.rs:192](src/compiler/clojure-analyzer/src/top_level.rs#L192)).
  - Cada método de protocolo vira uma função global com o nome do método, sem
    namespace ([top_level.rs:208](src/compiler/clojure-analyzer/src/top_level.rs#L208)).
  - O tipo do record é a keyword curta `:Name`, e `pr-str` imprime `#Name{...}` sem o
    namespace.
- **Evidência (executada):**
  - `a.pt` e `b.pt` com `(defrecord Point [x])`: o build falha com
    `error[E0120]: define_function ->Point: Duplicate definition of identifier: ->Point`.
  - `a.p` com `(defprotocol Life (start [x]))` e `b.p` com
    `(defprotocol Engine (start [x]))`: o build falha com
    `Duplicate definition of identifier: start`.
- **Consequências:**
  - Duas bibliotecas não podem ter records ou métodos de protocolo de mesmo nome. Isso
    é comum: `start`/`stop` em component e integrant, `-name`, `Point`, `Config`.
  - O erro é interno, do Cranelift, e não um diagnóstico do analisador.
  - Records de mesmo nome curto também teriam o mesmo tipo e seriam `=` entre si.
- **Custo de evoluir:** qualificar os nomes muda o identificador de despacho, as
  chaves de tipo e a impressão (`#ns.Name{...}`), e portanto fixtures. Com a
  compilação transitiva da ADR-0024 (todas as dependências no mesmo binário), a
  chance de colisão cresce com cada biblioteca.
- **Mitigação:** qualificar construtores, métodos de protocolo e tipos de record pelo
  namespace, como já é feito com `defn`, e imprimir `#ns.Name{...}` como a JVM.

## D22 — `dissoc` de campo de record derruba o processo

- **Evidência (executada):** `(dissoc (->R 1) :a)` encerra com
  `erro: dissoc: esperava mapa`. Na JVM, remover um campo básico devolve um mapa comum
  (`{}`), e `record?` passa a ser `false`.
- **Consequência:** código genérico que faz `dissoc` em mapas recebidos (middlewares,
  `select-keys` manual, limpeza de dados) derruba o processo quando recebe um record.
- **Mitigação:** implementar a degradação de record para mapa no `dissoc`, como a JVM.

## D23 — Cobertura do `clojure.core`

- **Evidência (medida):**
  - Das 600 funções públicas do `clojure.core` 1.12.5, **383 não resolvem** quando
    usadas como valor.
  - Parte existe só em posição de chamada: `(apply + [1 2])` funciona, mas
    `(map apply [+] [[1 2]])` falha com `símbolo não resolvido: apply`. Primitivas
    tratadas como formas especiais não são valores de primeira classe.
  - Exemplos ausentes, confirmados também em chamada direta: `frequencies`,
    `iterate`, `cycle`, `doall`, `partition-all`, `hash`, `==`, `rand`, `rand-int`,
    `shuffle`, `max-key`, `print-str`, `with-redefs`, `macroexpand`, `ifn?`,
    `double?`, `nat-int?`, `parse-long`, `parse-double`, `abs`, `update-vals`,
    `update-keys`, `promise`, `deliver`, `agent`, `trampoline`, `reductions`,
    `line-seq`, `into-array`, `to-array`, `char-array`.
  - `letfn` não resolvia, embora a [LANGUAGE_SCOPE](specs/LANGUAGE_SCOPE.md) o marcasse
    como ✅. **Resolvido no #465.**
  - Um local com nome de primitiva ou de função do core não a sombreia em posição de
    chamada: `(let [inc dec] (inc 1))` dá `2` (JVM: `0`). Registrado no #467.
  - `(var inc)` é erro de compilação ("só defs de nível superior têm Var"), e
    `(resolve 'inc)` devolve `nil` **silenciosamente**.
- **Consequência:** o principal bloqueio para compilar bibliotecas reais não é
  sintaxe, e sim funções do core que faltam. Cada lacuna aparece só quando uma
  dependência a usa.
- **Mitigação:**
  - Publicar e versionar a matriz de cobertura do `clojure.core` (gerada pelo roteiro
    abaixo) como métrica de progresso.
  - Fazer toda primitiva ter uma versão de valor, um wrapper `fn`, para que funções
    de ordem superior funcionem.
  - ~~Corrigir `letfn` ou o status na LANGUAGE_SCOPE~~ (feito no #465).
  - Fazer `resolve` de um símbolo do core falhar alto, em vez de devolver `nil`.

## D24 — Reader sem literais comuns

- **Evidência (executada):**
  - `0xFF` dá `error[E0022]: número inválido`; o próprio core escreve constantes em
    decimal porque "the native reader has no hex literals".
  - `##Inf` e `##NaN` dão `macro de leitura desconhecida ##`.
  - `#inst "..."` e `#uuid "..."` não são lidos, e `tagged-literal` não existe.
  - `1/3`, `100N` e `1.5M` são erros declarados (D7).
- **Consequência:** literais hexadecimais aparecem em praticamente todo código de
  protocolo binário, cores, máscaras e codecs. `#inst` e `#uuid` aparecem em dados
  EDN, testes e configurações.
- **Mitigação:** suportar `0x`, `0`, `NrDIGITS` e `##Inf`/`##NaN` no reader, que é
  barato. `#inst`/`#uuid` dependem de D27 (tempo e UUID).

## D25 — Recursão profunda causa segfault

- **Evidência (executada):** `(try (deep 10000000) (catch Throwable e :caught))`,
  com `deep` recursivo sem `recur`, termina com **Segmentation fault** (exit 139), sem
  mensagem. Na JVM, é `StackOverflowError` capturável.
- **Consequências:** uma entrada maliciosa ou grande (JSON muito aninhado, árvore
  profunda) derruba um servidor sem diagnóstico. Combina com o limite fixo do shadow
  stack (D10).
- **Mitigação:** uma guarda de profundidade de pilha (página de guarda e verificação
  no prólogo das funções geradas), convertida em erro capturável.

## D26 — Valores que não são exceção podem ser lançados

- **Decisão:** o runtime lança mapas de erro diretamente, sem embrulhá-los em
  `ex-info`. É o caso dos erros nativos de I/O (`cljn.io`), e `catch Exception`
  também os captura (COMPATIBILITY_SPEC).
- **Evidência (executada):** `(read-string "#=(+ 1 2)")` lança um
  `clojure.lang.PersistentArrayMap`; `(ex-message e)` é `nil`.
- **Consequência:** código que trata `e` como `Throwable` (`.getMessage`,
  `ex-message`, `ex-data`, log de exceção) recebe um mapa e falha ou imprime `nil`.
  Na JVM é impossível lançar um mapa.
- **Mitigação:** sempre lançar `ex-info` (ou uma classe registrada) com o mapa em
  `ex-data`.

## D27 — Sem relógio, `sleep`, aleatoriedade nem `Math`

- **Evidência (executada):** são erros de compilação:
  - `System/currentTimeMillis`, `System/nanoTime`, `Thread/sleep`;
  - `java.util.UUID/randomUUID`;
  - `Math/abs`, `Math/sqrt`, `Math/pow`, `Math/floor` (`Math` tem só `floorDiv`);
  - `rand`, `rand-int`, `rand-nth`, `shuffle`, `random-uuid`.

  Não há substituto em `cljn.*`.
- **Consequências:**
  - Um programa nativo não consegue medir tempo, esperar, gerar identificadores nem
    calcular raiz quadrada.
  - Para um projeto voltado a servidores HTTP, ficam sem caminho: timeouts, cabeçalho
    `Date`, métricas, IDs de request, retries com backoff e cache com expiração.
- **Mitigação:** um contrato nativo pequeno, de alto retorno:
  - relógio de parede e monotônico;
  - `sleep`;
  - uma fonte aleatória do SO (`getrandom`) para `rand` e UUID v4;
  - as funções de `libm` para `Math`.

## D28 — Divergências menores de impressão, Unicode e identidade

| Expressão | Nativo | JVM |
| --- | --- | --- |
| `(.toUpperCase "straße")` | `"STRAßE"` | `"STRASSE"` (special casing do Unicode) |
| `(pr-str (fn [x] x))`, `(pr-str (atom 1))` | `#<fn>`, `#<obj>` | `#object[...]` |
| `(str (->R 1))` | `#R{:a 1}` | `p.R@<hash>` |
| `(pr-str (ex-info "m" {}))` | `#error {...}` numa linha, `:trace []` | multilinha, com stack trace |
| `(class (first {:a 1}))` | `clojure.lang.PersistentVector` | `clojure.lang.MapEntry` |
| `(list? (range 3))`, `(type (map inc [1]))` | `true`, `clojure.lang.ISeq` | `false`, `clojure.lang.LazySeq` |
| `(identical? "a" "a")` | `false` | `true` (literais internados) |
| `(format "%.2f" 1.005)` | erro `:invalid-input` | `"1,01"` (locale) / `"1.01"` |
| `(catch AssertionError e ...)` | E0140: classe não registrada | captura falhas de `assert` |
| `(nth [1] 5)` em `try` com `IndexOutOfBoundsException` | encerra o processo | capturável |


---

## Regra de ouro violada

A [COMPATIBILITY_SPEC](specs/COMPATIBILITY_SPEC.md) define: "**nunca silenciar** uma
incompatibilidade produzindo um resultado plausível-porém-diferente. Preferir erro alto
e claro." Estes comportamentos violam essa regra hoje:

| Construção | Resultado nativo | JVM |
| --- | --- | --- |
| `(map f xs)` com efeitos, sem consumo | efeitos acontecem | nada acontece |
| `(with-meta x {:a 1})` + `(meta ...)` | `nil` | `{:a 1}` |
| `(/ 1 2)` | `0.5` | `1/2` |
| `(class \a)` | `java.lang.Object` | `java.lang.Character` |
| `(sort [1 "a"])` | ordena | `ClassCastException` |
| Chaves compostas em hash map grande | correto, mas O(n) por busca | O(1) amortizado |
| `(println (+ 0.1 0.2))` | `0.3` | `0.30000000000000004` |
| `(compare nil 1)`, `(sort [nil 1])` | `1`, `(1 nil)` | `-1`, `(nil 1)` |
| `(resolve 'inc)` | `nil` | `#'clojure.core/inc` |
| `(.toUpperCase "straße")` | `"STRAßE"` | `"STRASSE"` |

## Documentação divergente do código

| Documento | Diz | Código faz |
| --- | --- | --- |
| COMPATIBILITY_SPEC, LANGUAGE_SCOPE (Números) | `(/ 1 2)` lança "ratio não suportado" | devolve `0.5` (`cljn_div`) |
| LANGUAGE_SCOPE (Números) | overflow lança `ArithmeticException` | encerra o processo (`die`) |
| RISK_REGISTER R8 | Windows na matriz desde a Fase 0 | CI só Linux; runtime POSIX |
| LANGUAGE_SCOPE (Formas especiais) | `letfn` ✅ | `função não resolvida: letfn` (resolvido no #465) |
| LANGUAGE_SCOPE (Números) | ponto flutuante com semântica IEEE-754 | `(/ 1.0 0)` encerra o processo |

## Prioridade sugerida

O custo destas decisões cresce a cada fixture e função do core adicionadas. Ordem
sugerida para atacar:

1. **D19:** impressão de doubles. É a correção mais barata entre as críticas, e cada
   fixture nova com doubles aumenta o diff.
2. **D21:** qualificar records e protocolos pelo namespace, antes que a compilação
   transitiva (ADR-0024) junte mais bibliotecas no mesmo binário.
3. **D2:** erros capturáveis. Bloqueia o uso em servidor, e cada nova função C com
   `die` aumenta a dívida.
4. **D5:** hash estrutural. Barato agora; caro depois, porque muda a ordem impressa de
   todas as fixtures com mapas grandes.
5. **D1:** decidir em ADR o modelo de sequências, antes de crescer mais o core eager.
6. **D3:** decidir em ADR o modelo de concorrência, antes de adicionar novos globais.
7. **D6:** fonte única para a tabela de tipos, antes do próximo tipo nativo.
8. **D4, D7 e D20:** fechar as violações da regra de ouro (gerar erro em vez de no-op ou
   resultado diferente).
9. **J9 e J10:** antes do Base64 (#452) e de qualquer classe de criptografia, adicionar
   o LICENSE da raiz e a política de proveniência, e decidir que classes sensíveis vão
   para a ponte ou para bibliotecas auditadas.
10. **J2 e J3:** despacho por classe e aviso para stubs, antes que o registro cresça com
   o resto da cadeia do Ring.
11. **D23, D24 e D27:** a matriz de cobertura do core como métrica versionada, e o
    pacote "relógio + aleatoriedade + `Math` + literais hex/`##Inf`", que é pequeno e
    desbloqueia muito código.

## Como reproduzir

Os roteiros usados ficam em `temp/` (ignorado pelo Git); para repetir:

1. **Teste diferencial:**
   - Para cada expressão, gere um arquivo com o prelúdio (`ns`, um `defrecord`, uma
     Var dinâmica) e `(prn (try EXPR (catch Throwable e (list 'EX (.getName (class e)) (ex-message e)))))`.
   - Compile com `target/release/clojure-native build` e execute.
   - Do lado da JVM, avalie as mesmas linhas com `read-string` + `eval` no
     Clojure 1.12.5, com `spec.alpha` e `core.specs.alpha` no classpath.
2. **Cobertura do core:**
   - Liste `(ns-publics 'clojure.core)` na JVM.
   - Gere um arquivo com `(def __rN (fn [] nome))` para cada função e compile uma
     única vez.
   - Os nomes em `função não resolvida`/`símbolo não resolvido` são as lacunas.

# COMPATIBILITY_SPEC.md

Compatibilidade é declarada em **níveis** e por **política de incompatibilidade**.
Nunca afirmamos "compatível com Clojure" sem qualificar o nível e o subconjunto.

## Níveis de compatibilidade

### Nível A — Sintática
O reader de `clojure-native` lê o texto-fonte e produz as mesmas formas que o reader
oficial produziria (mesma estrutura de dados de leitura), para o subconjunto de
sintaxe suportado (ver Reader em [LANGUAGE_SCOPE.md](LANGUAGE_SCOPE.md)).
**Critério de teste:** para um corpus de `.clj` puro, o dump de formas do nosso reader
é estruturalmente igual ao de `(read-string ...)`/tools.reader do oracle, ignorando
apenas sintaxe fora do escopo (que deve gerar erro localizado, não silêncio).

### Nível B — Semântica
Cada forma suportada produz **comportamento observável equivalente** ao `[JVM]`:
mesmo valor, mesmo tipo lógico, mesmo output, mesmo *tipo* de erro, mesma ordem/efeitos.
Verificado por **differential testing** (ver [TESTING_STRATEGY.md](TESTING_STRATEGY.md)).
Divergências deliberadas (números, interop, etc.) são catalogadas abaixo.

### Nível C — Biblioteca padrão (subconjunto)
Funções selecionadas de `clojure.core` e alguns namespaces auxiliares estão disponíveis
com semântica de Nível B. O conjunto executável exato é o inventário `active` de
[`tests/conformance/level-c-stdlib`](../tests/conformance/level-c-stdlib); o alvo
progressivo está em [STANDARD_LIBRARY_SCOPE.md](STANDARD_LIBRARY_SCOPE.md).

### Nível D — Bibliotecas Clojure puras `[FUTURO]`
Bibliotecas de terceiros **sem** dependência de Java compilam com pouca ou nenhuma
alteração. Requer boa cobertura de `clojure.core` e do reader (reader conditionals,
regex, etc.). Não é meta do MVP.

### Nível E — Ecossistema amplo `[FUTURO/aspiracional]`
Grande parte do ecossistema. **Não é um compromisso**; serve de norte de longo prazo.

**Meta declarada do MVP: A + B + C (subconjunto).** A situação atual por recurso é
`active`, `xfail` ou `pending` na suíte executável. Ver
[VISION.md](VISION.md#nível-de-compatibilidade-desejado).

---

## Divergências conhecidas em relação à JVM (catálogo)

Cada linha declara o comportamento oficial `[JVM]` e a decisão `[DECISÃO]` do projeto,
mais a **política** aplicada (ver seção seguinte).

| Área | `[JVM]` | `clojure-native` MVP | Política |
| --- | --- | --- | --- |
| Classes Java (`java.util.Date`, etc.) | disponíveis | só o registro fechado da ADR-0021 (`java.lang.String`, #323; `java.lang.StringBuilder`, #324; `Object`/`Class`/`Thread`, #358) | outras: **erro de compilação** E0140; with `build --jvm-interop` ([ADR-0024](adr/0024-transitive-native-compilation-and-jvm-boundary.md), #459), any class of the JDK or of `--jvm-classpath` through the generic JVM bridge, its objects as opaque handles |
| Objetos `Class` (`class`, `String` como valor) | `java.lang.Class` | símbolo do nome qualificado, o mesmo de `type` (#358); records dão a keyword do nome | sem reflexão |
| Reflexão Java | disponível | inexistente | erro de compilação |
| `instance?` | qualquer classe | classe literal: records, tipos `java.lang`/`clojure.lang` dos valores nativos e classes registradas com subclasses (#321); classe num local: compara com `(type x)`, sem supertipos | classe desconhecida: E0140; with `--jvm-interop`, a JVM-bridge test (#459) |
| Type hints Java (`^long`, `^String`, `^Foo`) | afetam boxing/reflexão | `^long`/`^double` on `fn`/`defn` parameters and results coerce as the JVM does (#1530, see [LANGUAGE_SCOPE](LANGUAGE_SCOPE.md)); other hints are ignored or refer to a registered class | primitive method with more than 4 parameters or a rest parameter: E0118; class: error |
| Java interop `.m` `Foo/bar` `(new ...)` | suportado | formas `.m`, `.`, `..`, `new`, `Class.`, `Class/m` para membros registrados (ADR-0021); nomes curtos fora de `java.lang` via `:import` (#326); campos estáticos `Class/FIELD` registrados em posição de valor (`Compiler/CHAR_MAP`, #360) | membro ou classe fora do registro: E0141/E0140; receptor sem o membro: `ex-info` `:unsupported-host-call`. With `--jvm-interop` (#459): unregistered classes and members call the JVM, starting it on the first call, with overloads selected by the `clojure.lang.Reflector` rules, independently of method order; a tie without an exact overload is `:jvm-ambiguous-member` (#598); registered members stay native for native receivers. Scalars, strings and byte arrays are copied (a byte array argument gets Java's writes back), keywords pass as their text without the colon, and a `long` outside the fixnum range stays a handle (#596); other Java arrays are handles that `alength`/`aget`/`aset` and the sequence functions read in place, built by `into-array`/`to-array`/`make-array` (#597); an imported or qualified class name is its class name symbol, passed to Java as its `Class` (#604); public instance fields are read by `.-f`/`. x -f`, written by `set!`, and `bean` of a handle is an eager map (#603); other native values are `:jvm-unsupported-value`, raised before any Java runs, with the operand's `:index` and `:native-type` (#594); a missing JVM is `:jvm-unavailable` |
| `proxy` | cria classe anônima | não suportado | erro de compilação |
| `gen-class` | gera `.class` | não suportado | erro de compilação |
| `deftype` c/ interfaces Java | suportado | só protocols nativos | erro se lista interface Java |
| Exceções Java (`catch IOException`) | classes JVM | tipos de exceção nativos | erro/mapeamento; ver Exceções |
| Dispatch de `catch` | múltiplos catches por classe/hierarquia | múltiplos catches pela hierarquia registrada (ADR-0021, #325); valores lançados diretamente casam só `Exception`/`Throwable` e `cljn.io/IOException`, que seleciona exatamente esses valores (erros nativos de I/O); nome fora do registro é E0140 no build (#357); with `--jvm-interop`, a Java exception arrives as a handle of the throwable and matches unregistered and registered classes by its JVM hierarchy (#459) | sem cláusula compatível: `finally` roda e o valor é relançado |
| Falhas do runtime | erros aritméticos/de tipo viram exceções capturáveis | ainda encerram o processo; somente `throw` explícito é capturável | erro fatal catalogado |
| Multimétodos | hierarquias, preferências e dispatch por qualquer `IFn` | igualdade de valor, `:default`, função explícita e keyword/coleção invocável (#317); valor de dispatch símbolo de classe sem método exato usa o método `Object` antes de `:default` (#365) | `xfail` para hierarquia |
| Transients | edit token, invalidação e API completa | vetor mutável; map/set em caixa, sem invalidação | `xfail` para lifecycle, `disj!` e `pop!` |
| Threads da JVM (`Thread.`, `Thread/sleep`) | JVM | threads do SO via API nativa | substituição por API nativa |
| Classpath / JARs / Maven | runtime | não usados no runtime | N/A (só source deps; ver deps) |
| Carregamento dinâmico de classes | suportado | não suportado | erro |
| Inteiros: overflow de `long` | promove p/ exceção; `'`+ p/ BigInt | `i64` checado; sem BigInt no MVP | **feature flag futura** (`bigint`) |
| `(/ 1 2)` | `1/2` (Ratio) | erro "ratio não suportado" | erro (evita divergência silenciosa) |
| `(= 1 1.0)` | `false` | `false` (igual) | compatível |
| Ordem de iteração de `hash-map`/`hash-set` | trie do hasheq | a mesma para chaves escalares (#1112); coleções, BigDecimal e objetos host como chave usam hash substituto e podem diferir | compatível |
| Hash de valores (`hash`) | algoritmo específico `[JVM]` | algoritmo próprio | **divergente por design**; `=` preservado, `hash` numérico pode diferir |
| `eval` / REPL em runtime | presente | ausente (AOT) | erro / recurso `[FUTURO]` |
| `clojure.java.io` | objetos/classes Java | `cljn.io` com `Path`, `Bytes` e handles nativos | substituição documentada em [IO_SPEC](IO_SPEC.md) |
| Charset de arquivos textuais | múltiplos charsets Java | UTF-8 estrito no primeiro gate | divergência deliberada |
| URL/socket em helpers de I/O | aceitos por APIs Java | fora do primeiro gate | erro + API futura |

> Nota `[JVM]` vs. `[FATO acidental]`: alguns comportamentos oficiais (ordem exata de
> hash-map, valores de `hash`, formato de `toString` de coleções) são **acidentes da
> implementação**, não semântica especificada. Não os replicamos; garantimos apenas o
> que a semântica define. Isso deve ser destacado nos testes (não tratar acidente como
> spec — ver [TESTING_STRATEGY.md](TESTING_STRATEGY.md)).

---

## Política para incompatibilidades

Toda construção fora do escopo cai em **uma** destas categorias, nesta ordem de preferência:

1. **Erro de compilação (padrão)** — quando não há semântica nativa segura. Deve incluir
   arquivo:linha:coluna, o trecho, a causa e, quando possível, **sugestão** de alternativa
   nativa. Ex.: `(new java.util.Date)` → "interop Java não é suportado; use
   `clojure-native`'s `now` de `cljn.time` [FUTURO]".
2. **Warning** — quando a construção é inofensiva/ignorável sem mudar semântica.
   Ex.: type hint numérico `^long` (podemos aproveitar ou ignorar com aviso).
3. **Feature flag** — quando o recurso é implementável mas custoso e opcional.
   Ex.: `--feature bigint`, `--feature regex`. Desligado por padrão no MVP.
4. **Fallback** — quando há caminho degradado correto. Ex.: `array-map` grande promove
   automaticamente para `hash-map` (isto é comportamento, não incompatibilidade).
5. **Substituição por API nativa** — expor equivalente idiomático (ex.: threads do SO,
   tempo, I/O) em namespaces `cljn.*`, documentando a diferença de API.

O contrato dessa substituição para I/O é normativo em [IO_SPEC](IO_SPEC.md) e sua
fronteira arquitetural está na [ADR-0007](adr/0007-native-io-and-runtime-reader.md).
Até os casos correspondentes serem `active`, a presença no inventário não constitui
compatibilidade de nível C.

Regra de ouro `[DECISÃO]`: **nunca silenciar** uma incompatibilidade produzindo um
resultado plausível-porém-diferente. Preferir erro alto e claro.

## Mecanismo técnico

- O analisador mantém uma tabela de "construções não suportadas" com a política e a
  mensagem associada; ao encontrá-las emite diagnóstico estruturado (ver
  [COMPILER_PIPELINE.md](COMPILER_PIPELINE.md#7-diagnósticos) e a seção de erros).
- Feature flags entram no manifesto do projeto e na CLI (`clojure-native build
  --feature regex`), afetando reader/analyzer/stdlib disponíveis.
- Um documento gerado `COMPAT_REPORT` (saída de `clojure-native check`) lista todas as
  incompatibilidades detectadas no código do usuário — requisito de aceite do MVP (#18:
  "todas as incompatibilidades conhecidas documentadas").

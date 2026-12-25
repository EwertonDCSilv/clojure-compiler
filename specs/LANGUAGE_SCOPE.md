# LANGUAGE_SCOPE.md

Define **precisamente** o subconjunto suportado. Legenda das colunas:

> As colunas abaixo congelam o **alvo do MVP**, não o estado de cada commit. A fonte de
> verdade executável é [`tests/conformance/`](../tests/conformance): `active` existe,
> `xfail` registra uma lacuna conhecida e `pending` é somente inventário. O snapshot
> legível fica em [README.md](README.md).

- **MVP** — deve funcionar no primeiro release.
- **Depois** — planejado, pós-MVP.
- **Fora (inicial)** — não no roadmap de curto prazo (pode entrar depois).
- Marcações: `[JVM]` = detalhe da implementação oficial; `[DECISÃO]` = escolha nossa.

> Regra geral `[DECISÃO]`: nada aqui é "suportar Clojure" genérico. Só está no MVP o
> que tem semântica definida, teste de conformidade previsto e caminho de implementação
> claro no [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md).

---

## Reader

| Recurso | MVP | Depois | Fora (inicial) | Observações |
| --- | :-: | :-: | :-: | --- |
| Inteiros (`i64`) | ✅ | | | Overflow: política explícita (ver Números abaixo). Hexadecimal `0x2a`, octal `052` and explicit radix `2r101010` through `36rZ` follow Clojure 1.12.5 (#17): a leading zero before 8 or 9, a radix outside 2–36 or a digit outside the radix is E0022, and a value outside `i64` reads as an exact BigInt (#14) |
| Floats (`f64`) | ✅ | | | `Double` semantics; the reader accepts exactly `floatPat` (`1.`, `1e1`, `1.e1`, signed exponents) and printed forms (`clojure-native read`) use `Double.toString` text such as `1.0E10` (#71), and so do `print`, `str` and `pr` in both engines (#619): shortest round-trip digits, plain in `[1e-3, 1e7)` and `d.dddE±n` outside |
| Valores simbólicos `##Inf` `##-Inf` `##NaN` | ✅ | | | Read as `f64` floats and printed back the same way; other names or forms after `##` are E0030 (#18), and no form before the end of the source is E0033 (#86) |
| Ratios (`22/7`) | ✅ | | | `[-+]?[0-9]+/[0-9]+` reads exactly (#16): the reader encodes `22/7` as `(clojure.core/__cljn-ratio-literal "22" "7")`, numerator and denominator without leading zeros but not reduced, so `clojure-native read` prints `4/2` where the JVM reader prints `2`. Evaluation normalizes as the JVM reader does: `4/2` is the Long `2`, an integral quotient beyond 64 bits a BigInt, and `quote` and syntax-quote keep the number. A zero denominator is E0020 (the JVM throws ArithmeticException while reading) and `1/2N` or `1/-2` E0022; build-time macro bodies cannot evaluate the literal. `/` between rationals also returns `clojure.lang.Ratio` values (`T_RATIO`, [ADR-0027](adr/0027-numeric-tower.md), #912) |
| BigInt (`7N`) | ✅ | | | `7N`, `0x1FN`, octal with `N` and any integer beyond `i64` read as `clojure.lang.BigInt` without approximation (#14): the reader encodes the literal as `(clojure.core/__cljn-bigint-literal "<decimal>")`, which `clojure-native read` prints back as `7N`, `quote` and syntax-quote keep a number, and the text is parsed on each evaluation. In an explicit radix `N` is a digit, as on the JVM; `10NN` is E0022. Build-time macro bodies evaluate the literal within 128 bits (#995); `read-string` of `7N` is **Planned** (#916). Values also come from `bigint`, `biginteger` and `+' -' *' inc' dec'` (`T_BIGINT`, [ADR-0027](adr/0027-numeric-tower.md), #909–#911) |
| BigDecimal (`1.5M`) | ✅ | | | An integer or float followed by `M` reads exactly (#15): the reader encodes `1.50M` as `(clojure.core/__cljn-bigdec-literal "1.50")`, the token without the suffix and a leading `+`, which `clojure-native read` prints back as written (`1e3M` where the JVM prints `1E+3M`) and evaluation parses as `new BigDecimal(String)`, keeping the scale; `quote` and syntax-quote keep the number, `1.0.0M` is E0022 and build-time macro bodies cannot evaluate the literal. `bigdec` also returns `java.math.BigDecimal` values (`T_BIGDEC`, [ADR-0027](adr/0027-numeric-tower.md), #914) |
| Strings `"..."` + escapes | ✅ | | | Unicode; the Clojure 1.12.5 escapes `\t \r \n \\ \" \b \f`, octal `\0`–`\377` and `\uXXXX`, with errors spanning the escape. A surrogate pair escape becomes its code point; an isolated surrogate is E0008, unlike the JVM, because native strings are UTF-8 ([#73](https://github.com/EwertonDCSilv/clojure-compiler/issues/73)) (#25) |
| Caracteres `\a \newline \uXXXX \oNNN` | ✅ | | | Octal `\oNNN` takes one to three digits up to `\o377`; longer, non-octal, or out-of-range forms are E0016 (#19). The token after `\` runs to whitespace or a terminating macro, so `\00` or `\a#` is E0016 over the whole token, and a character outside the BMP is E0016 because a Clojure char is one UTF-16 unit (#72) |
| Símbolos | ✅ | | | com namespace (`foo/bar`); tokens follow Clojure 1.12.5 `symbolPat`, so `a/`, `/a`, `a:` and `a::b` are E0036, `a/b/c` is namespace `a` and name `b/c`, and the Clojure 1.12 array-class form `Class/1`..`Class/9` (`String/1`, `java.lang.String/1`, `long/2`, `a/b/1`) reads as a symbol split at its last slash, also as a metadata tag, while `Class/0`, `Class/10` and `:Class/1` are E0036 (#26, #81); resolving it to a Java array class belongs to interop |
| Keywords `:k` `:ns/k` `::k` | ✅ | | | `::k` resolve alias do ns atual; `:a/`, `:a:` and `:a/1` are E0036, while `:1`, `:/` and `:a//` are valid as in Clojure 1.12.5 (#26) |
| Listas `( )` | ✅ | | | |
| Vetores `[ ]` | ✅ | | | |
| Mapas `{ }` | ✅ | | | Duplicate keys are reader error E0031 under Clojure value equality, as in Clojure 1.12.5 (#27); keys equal only at run time throw IllegalArgumentException `Duplicate key: k`, as on the JVM, while `hash-map` keeps the last value (#1082) |
| Sets `#{ }` | ✅ | | | Duplicate elements are reader error E0031 (#27), and elements equal only at run time throw IllegalArgumentException `Duplicate key: x` (#1082); this ends the duplicate set-literal leniency that [ADR-0016](adr/0016-conformance-oracle-classification.md) left open |
| Metadata `^{...}` `^:kw` `^Sym` | ✅ | | | Sem *type hints Java* (ver Compat); the reader normalizes `^:k`, `^Sym`/`^"str"` and `^[...]` to `{:k true}`, `{:tag ...}` and `{:param-tags ...}` and merges chained metadata, outer keys winning, as Clojure 1.12.5 does (#24); a descriptor of another kind or a target other than a symbol or collection is E0027; a missing metadata or target form before the end of the source is E0033 over `^` and any metadata read (#86) |
| Metadata legada `#^` (deprecated) | ✅ | | | Read exactly like `^`, for Clojure 1.12.5 compatibility; new code should use `^` (#79) |
| Quote `'` | ✅ | | | native constant data and symbols since #214; a quote with no form before the end of the source is E0033 (#77) |
| Syntax-quote `` ` `` | ✅ | | | com resolução de símbolo p/ ns; no form before the end of the source is E0033 (#86) |
| Unquote `~` / splicing `~@` | ✅ | | | No form before the end of the source is E0033 over `~` or `~@` (#86) |
| Reader conditionals `#?` `#?@` | ✅ | | | The native features are `:cljn` and `:clj`, plus `:default`; the first matching branch in source order wins, a conditional that selects nothing reads as nothing, and `#?@` splices a list or vector into the enclosing collection. Unselected branches are read under suppression, so unknown tagged literals such as `#js` are accepted there. Malformed conditionals are E0041 and invalid splicing E0042. Unlike Clojure/JVM `load`, `.clj` sources accept them as well as `.cljc` (#12) |
| Tagged literal `#uuid` | ✅ | | | reads a `java.util.UUID` host object with the lenient JDK 21 `UUID.fromString` grammar (five `+`-signable hexadecimal groups, at most 36 characters, wide groups truncated); it prints as `#uuid "..."` in canonical lower case, compares and hashes by value, and `uuid?` recognizes it. A non-string value or invalid text is E0044. Unlike Clojure/JVM, a quoted `#uuid` stays the constructor call, only ASCII hexadecimal digits are accepted, and `compare`, `parse-uuid` and `random-uuid` are not provided (#91). `java.util.UUID/randomUUID` returns a fresh version-4 UUID (#747), and `java.util.UUID/fromString` reads text with the same grammar at run time, throwing the JVM's IllegalArgumentException or NumberFormatException (#896); `(java.util.UUID. msb lsb)` builds one from its two 64-bit halves (#1002); all three are emulated JDK class members |
| Tagged literal `#inst` | ✅ | | | reads a `java.util.Date` host object from the `clojure.instant` RFC 3339 subset `yyyy[-MM[-dd[Thh[:mm[:ss[.fraction]]]]]][Z|±hh:mm]`, with its field checks (a second of 60 only at minute 59) and the hybrid Julian/Gregorian calendar of `GregorianCalendar`, so `inst-ms` gives the JVM milliseconds; it prints as `#inst "...-00:00"` in UTC, compares and hashes by its milliseconds, and `inst?` and `inst-ms` recognize it. A non-string value or an invalid timestamp is E0045. Unlike Clojure/JVM, a quoted `#inst` stays the constructor call, `str` uses UTC instead of the default time zone, year `0000` keeps its own milliseconds where a compiled JVM constant re-reads as year 1, and `compare` is not provided (#90). `.toInstant` gives a millisecond-precision `java.time.Instant` (`Instant/ofEpochMilli`, `.toEpochMilli`, `inst?`, `inst-ms`, `extend`), which `str` and `DateTimeFormatter/ISO_INSTANT` `.format` show as the JVM's ISO text, such as `2024-01-02T03:04:05.678Z`; it prints `#object[java.time.Instant "..."]` without the identity hash and compares by identity (#1314) |
| Record constructors `#pkg.Rec[...]` `#pkg.Rec{...}` | ✅ | | | read as a call of the record's `->Rec` or `map->Rec` factory in the namespace named by the package (`_` read as `-`), with the body quoted, so nothing inside is evaluated; a map body leaves missing fields `nil` and keeps extra keys. A body that is neither a vector nor a map, or a non-keyword map key, is E0043; a namespaced or package-less class is E0035; an unknown record and a wrong field count are the factory's E0101/E0103. Unlike Clojure/JVM, a quoted literal stays the call form, and `deftype` constructors wait for native `deftype` (#23) |
| Tagged literals custom `#foo/bar` | ✅ | | | `build` takes data readers from `data_readers.clj` and `data_readers.cljc` at the root of every source path (a malformed file or conflicting mapping is E0136). A tag calls its Var while the file is read, so `quote`, syntax quote and collections see the returned form; the Var's namespace must be required before the use, and a failing or nil result is E0047 (#753). `clojure-native run` reads the same files from its source roots and calls the tag's Var in the interpreter just before the top-level form holding it runs, so a Var that an earlier form of the file requires or defines is found, as on the JVM (#1246). A tag without a data reader, and every custom tag under `clojure-native read`, is E0034. Unlike the JVM, the data reader's namespace is interpreted without macro expansion, and `*data-readers*` and `*default-data-reader-fn*` are not consulted. At run time, `clojure.edn/read-string` and `clojure.edn/read` call the `:readers` function of a tag, or the `:default` function of the tag and value, while they read, and an unknown tag throws RuntimeException `No reader function for tag ...`; `#inst` and `#uuid` need a `:readers` entry there, where the JVM has built-in readers (**Planned** in [#756](https://github.com/EwertonDCSilv/clojure-compiler/issues/756)). `tagged-literal` builds a value with `:tag` and `:form` that compares by both and prints as `#tag form`, and `tagged-literal?` recognizes it (#752) |
| Anon fn `#(...)` `%` `%1` `%&` | ✅ | | | desugar p/ `fn`; inside `#()` a `%`-token other than `%`, `%&` or `%1`..`%20` is E0038, and a nested `#(` is E0037; placeholders under quote and syntax-quote still count toward the arity, the syntax-quoted ones becoming auto-gensyms (#28). A `#()` inside a syntax-quote template gets template auto-gensyms as parameters, as the JVM `pN__M#` parameters, so a macro can expand to one (#961) |
| Regex `#"..."` | ✅ | | | Reader support in #13; native literals compile to `java.util.regex.Pattern` values in the [ADR-0022](adr/0022-native-regex-engine.md) dialect (#371), validated at build time (outside the dialect E0150, invalid E0151); quoted regex literals evaluate to the same Pattern (#404, [contract](REGEX_READER_SPEC.md)) |
| Discard `#_` | ✅ | | | Drops exactly one fully read form, so it keeps every structural check; placeholders of a discarded form still count toward the `#()` arity, and no form before the end of the source is E0033 (#76) |
| Namespaced map `#:ns{...}` | ✅ | | | `#:ns{...}`, `#::{...}` (current namespace) and `#::alias{...}` (static alias) qualify simple keyword and symbol keys, strip `_/`, and keep other keys, values and nested maps, as Clojure 1.12.5 does; a missing or non-simple namespace is E0039, a namespace without `{` is E0040, and an unknown alias is E0024 (#20). `*print-namespace-maps*` is true, as `clojure.main` binds it, so `print`, `pr` and `str` write a map whose keys are all keywords or symbols of one namespace as `#:ns{...}` in the map's own order, except a record body; `binding` it to false restores `{:ns/k ...}`. The runtime `read-string` and `clojure.edn/read-string` read `#:ns{...}` back, with keyword keys only; `#::{...}` is `:invalid-input` there, as in `clojure.edn`, because the runtime has no current namespace (#642) |
| Deref `@` | ✅ | | | Reads as `(clojure.core/deref x)`, as in Clojure 1.12.5, so a local named `deref` cannot capture it; no form before the end of the source is E0033 (#77) |
| Var-quote `#'x` | ✅ | | | necessário para macros/Vars; reads as `(var x)` without checking the form, and no form before the end of the source is E0033 (#77) |
| Comment `;` e `#!` shebang | ✅ | | | shebang p/ scripts; a comment ends at CR, LF, CRLF, or the end of the source, in every collection (#75) |
| Whitespace and commas | ✅ | | | Separators follow `Character.isWhitespace` plus the comma; NEL, the non-breaking spaces U+00A0, U+2007, U+202F, and the byte order mark are symbol constituents, as in Clojure 1.12.5 (#75) |
| Unreadable form `#<` | | | ✅ | Always rejected with E0029 spanning only `#<`; the printed object after the prefix is never read, including inside collections and `#_` (#82) |
| Reader-eval `#=` | | | ✅ | Always rejected with E0032 spanning only `#=`, by security policy, even where Clojure's `*read-eval*` would evaluate it; the following form is never read, resolved, or evaluated (#83) |

---

## Formas especiais

| Forma | MVP | Depois | Fora (inicial) | Observações |
| --- | :-: | :-: | :-: | --- |
| `if` | ✅ | | | |
| `do` | ✅ | | | |
| `let*` / `let` | ✅ | | | `let` = macro sobre `let*` |
| `letfn` | ✅ | | | funções mutuamente recursivas (#465): expandido para `let*` com células `atom` preenchidas antes do corpo, como o `fn` nomeado (#308). The `letfn*` special form, with `name (fn name? ...)` pairs as the JVM macro emits them, shares that lowering; a malformed one is E0115 (#728) |
| `fn*` / `fn` | ✅ | | | closures, multi-aridade, variádica |
| `def` | ✅ | | | cria/atualiza Var; an unqualified `def`, `if`, `do` or other special form in operator position stays the special form when the namespace defines a macro of the same name, which is reached qualified (`ns/def`), as clojure.spec.alpha and schema need (#927) |
| `quote` | ✅ | | | |
| `var` | ✅ | | | só defs de nível superior (#366) e macros do `clojure.core`, cuja Var, também dada por `resolve`, tem `:macro true` e não tem valor nativo (#1301), e macros do programa, com a mesma Var (#1308), de modo que `(def m #'outra/m)` seguido de `(.setMacro #'m)` faz `m` expandir como essa macro, no seu namespace e nos que o requerem, como o state-flow.api reexporta macros: um objeto `clojure.lang.Var` internado por nome qualificado, com `deref`, `var?`, `#'ns/nome` impresso e `Var` como alvo de `extend-type`/`instance?`. `alter-var-root` altera um `def` global ou uma Var anônima e devolve o novo valor; com um binding ativo, altera o binding em vez da raiz, e a Var de um `defn` lança `{:kind :unsupported}` (#904). Invoking a Var, directly, through `apply` or as a higher-order argument, calls its current value, an active binding included (#956); an unbound Var is fatal where the JVM throws IllegalStateException. Sem `intern` |
| `set!` (de Var dinâmica/campo) | | ✅ | | Top-level reflection control; `set!` of `*warn-on-reflection*` or `*unchecked-math*` anywhere else returns its value (#1001); a truthy top-level `(set! *unchecked-math* v)` makes the `+ - * inc dec` calls of the following forms of the file wrap around 64 bits through the `unchecked-*` family, while `+` as a value stays checked, until it is set to `false` or `nil` (#1095); assignments to `^:unsynchronized-mutable` fields in type methods (#754, #761), including fields tagged `^String` or `^long` (#798). Assignment returns the stored value; immutable fields, ordinary locals and fields captured by source functions are not writable. |
| `loop*`/`recur` | ✅ | | | recur em tail-position de fn/loop |
| `throw` | ✅ | | | lança valor de exceção nativo |
| `try`/`catch`/`finally` | ✅ | | | vários `catch` pela hierarquia Throwable registrada (ADR-0021, #325), including `java.lang.Error` and `java.lang.ThreadDeath` (#1002), `java.lang.StackOverflowError` from unbounded recursion (#1100), `clojure.lang.ArityException` from a run-time call no arity accepts (#1064), and `java.lang.InterruptedException`, `java.lang.LinkageError` (#1345) and `java.lang.ExceptionInInitializerError` (#1346) |
| `new` / `.` / `..` interop | ✅ | | | só membros do registro da ADR-0021 (`String`, #323; `StringBuilder`, #324, which is a CharSequence for `count`, `seq`, `first`, `rest`, `nth` and `empty?` in compiled code, #1293); demais: E0140/E0141, or the generic JVM bridge under `build --jvm-interop` (ADR-0024, #459). The emulated JDK classes of the registry resolve only under `build --emulated-jdk-classes`, the default except under `--jvm-interop`; `--no-emulated-jdk-classes` treats them as unregistered (#893). Emulated so far: `java.util.Date` (the class of `#inst` values, with `.getTime`) and the class values `java.util.Calendar`, `java.util.GregorianCalendar`, `java.util.TimeZone` and `java.sql.Timestamp` (#895); their instants as tools.reader builds them: `GregorianCalendar` constructors with lenient hybrid-calendar fields, `.set` of the `Calendar` field constants, `.setTimeZone`, `.getTimeInMillis`, `TimeZone/getTimeZone` for `GMT`, `UTC` and `GMT±hh:mm` (region ids throw; the default zone is UTC), and `Timestamp` with `.getNanos`/`.setNanos` (#897); `java.text.SimpleDateFormat` with `.setTimeZone` and `.format` for the letters `y M d H m s S` and quoted literals (other letters throw IllegalArgumentException, #898); `java.lang.ThreadLocal` as a single-threaded cell, with `(proxy [ThreadLocal] [] (initialValue [] ...))` expanded to `ThreadLocal/withInitial` (other `proxy` forms are E0101, #899); calendars and Timestamps print as `#inst` literals, and `format` formats them with `%t` (#900); `java.util.UUID` with `randomUUID` and `fromString` (#896); and the numeric-tower interop of tools.reader and rewrite-clj (ADR-0027 §8, #917): `(BigInteger. s)` and `(BigInteger. s radix)` with the JDK's NumberFormatException messages, `.negate`, `.bitLength`, `.longValue` (low 64 bits of any integer) and `.toString` with a radix, `BigInt/fromBigInteger`, `Numbers/reduceBigInt` and `(BigDecimal. s)` for a string or an integer (a double argument is unsupported), `BigDecimal/valueOf` of a long or a double (#1347); `BigInteger` and `BigDecimal` resolve by their short names, as Clojure imports them by default; `java.io.StringWriter`, `java.nio.file.Path` and `java.nio.file.Files/delete` for rewrite-clj's tests (#970, [IO_SPEC](IO_SPEC.md)); `java.io.StringReader` with `.read`, `.ready` and `.close` (#991, [IO_SPEC](IO_SPEC.md)); `java.util.Enumeration` with `.hasMoreElements` and `.nextElement`, which `java.util.StringTokenizer` implements, and the one-argument `StringTokenizer` constructor with the default delimiters, for `enumeration-seq` (#976; the two-argument constructor is always registered). `Double/isNaN`, `Double/isInfinite`, `Double/MAX_VALUE` and `Double/MIN_VALUE` (not emulated, #992) test and bound doubles as on the JVM: the tests are false for integers, and nil throws NullPointerException. `java.lang.Math` (not emulated, #996) has `PI`, `E`, `pow`, `log`, `log10`, `exp`, `sqrt`, `floor`, `ceil`, `rint`, `round`, `signum`, `scalb`, `getExponent`, `random`, `abs`, `max`, `min` and `floorDiv`, with the long overloads of `abs`, `max` and `min` and Java's NaN, infinity and -0.0 results; `random` is not the JVM's sequence. `Double/parseDouble` (not emulated) reads trimmed decimal text with an optional `d`/`f` suffix and signed `NaN`/`Infinity`, as the JVM, except hexadecimal floating-point text and exponents beyond 32 bits. `Float/parseFloat` reads the same double, `Integer/parseInt` and `Long/parseLong` take a radix, `java.util.Arrays/copyOf` copies native long, byte and Object arrays, `Class.isArray` tests array classes and `(instance? clojure.lang.IType x)` holds for deftype values (#1130, ADR-0021). `(.method ^ns.Protocol x args)` with a hint naming a program protocol that declares the method calls that protocol method (#393); `(.field r)` reads a field declared by a program record unless a registered host method has that name (#391), as do `(.-field r)`, `(. r field)` and `(. r -field)` (#1300); `java.util.WeakHashMap` (keys held strongly) and `Collections/synchronizedMap` (returns its map) are emulated JDK classes (#1300); `clojure.lang.Compiler/demunge` inverts `munge` through `Compiler/CHAR_MAP` and `$` as the JVM does (#1310); `java.net.URI` from `URI/create` or `(URI. s)` keeps its text unparsed, so `str`, `.toString`, `class`, `instance?` and `uri?` work, while two URIs are `=` only when identical and a malformed text is accepted (#1309); `(.__methodImplCache f)` is nil for every function and `(set! (.m target) value)` is the one-argument member call `(.m target value)` of a registered member, so its `set!` stores nothing; `java.util.IdentityHashMap` (keys compared by value) and `java.util.ArrayList` with `.add` and `.iterator`, readable by `count`, `seq` and `nth` and printed as `#object` (#1345); `(java.util.Date. millis)` and `(java.util.Date.)`, which share the `Date` constructor family with `java.sql.Date` (#1352); the static field `clojure.lang.RT/checkSpecAsserts`, false by default and written by `(set! Class/F v)` or `(set! (. Class F) v)`, as a registered static field with a one-argument static of its name (#1353); a minimal `java.sql.Date` (a `java.util.Date` subclass with its own `extend` key whose `.toInstant` throws UnsupportedOperationException, as on the JVM) with `.toLocalDate`, `java.time.LocalDate` `.atStartOfDay`, `ZoneId/systemDefault` and `ZonedDateTime` `.toInstant`, always in UTC, the native default zone; a `java.sql.Date` prints as `#object` and its `str` is not `yyyy-mm-dd` (#1348); `Instant` `.atZone` of a `ZoneId/of` zone, which natively is only `GMT`, `UTC` or `Z`, and `.format` of the `ZonedDateTime` with `DateTimeFormatter/ISO_LOCAL_DATE_TIME`, `ISO_INSTANT` or `DateTimeFormatter/ofPattern` for the letters `y M d H m s S` (`S` the leading digits of the fraction) and quoted literals (other letters throw IllegalArgumentException, and `[ ]` are literal text); `(instance? clojure.lang.IPending x)` holds for delays, futures and lazy seqs, whose `.isRealized` is `realized?`; `java.sql.Timestamp` is its own `extend-type` key, and an `extend-type` of `java.lang.Class` compiles to nothing, since class values are symbols (#1351) |
| `monitor-enter`/`monitor-exit` | | | ✅ | sem modelo de lock de objeto no MVP |
| `case*` | ✅ | | | The JVM `case` expansion `(case* local shift mask default imap switch-type test-type skip-check?)` lowers to an equality chain over the local; hash keys, `shift`, `mask` and the switch type are not used, and a `skip-check` bucket contributes its `condp` pairs. A malformed one is E0116 (#729). Since #1232 the `case` macro expands to `case*` with the JVM's table; a test constant repeated across clauses is E0117, as the JVM's `Duplicate case test constant` (#1202). Ratio, BigInt and BigDecimal constants are normalized and hashed as the JVM's numbers, and `1` and `1N` or `1.0M` and `1.00M` are duplicates (#1251). Because the lowering compares with `=`, a BigDecimal of another scale matches a constant that the JVM's hash dispatch misses (#1262) |
| `deftype*`/`reify*` | | ✅ | | base p/ protocols/records. `reify*` accepts the subset `reify` supports, `(reify* [clojure.lang.IReduceInit] (reduce [this f init] ...))`, with the same lowering; other interfaces are a build error that names the interface vector (#730). `(deftype* ns/Name class [fields] :implements [interfaces] methods...)`, the JVM `deftype` expansion, shares the `deftype` lowering with the class it names and no `->Name` factory; interfaces are not checked, so a method no protocol declares is E0100 from `extend-type`, and other options are E0100 (#731) |

---

## Funções

| Recurso | MVP | Depois | Fora | Observações |
| --- | :-: | :-: | :-: | --- |
| Funções de 1ª classe / closures | ✅ | | | |
| Múltiplas aridades | ✅ | | | dispatch por aridade em runtime + direto quando estático |
| Variádicas (`& rest`) | ✅ | | | |
| Destructuring (seq e map) | ✅ | | | `:keys :as :or` e vetorial `[a b & r]`; sequential patterns delivered in #210 and associative patterns (`:keys`/`:strs`/`:as`/`:or`) in #211 for `let`/`loop`/`fn`/`defn`; keyword arguments `& {...}` and the JVM seq-to-map coercion since #275; `:syms` with quoted-symbol keys and one expansion shared with macro bodies since #1150 |
| Condições `:pre`/`:post` | ✅ | | | a map before more body forms of `fn`/`defn`/`defn-` asserts `:pre` before the body and `:post` over `%` after it, with the JVM `Assert failed:` message (#392); a map that is the only body form stays the return value |
| `apply` | ✅ | | | a direct call compiles inline; `apply` as a value (`(map apply fs argss)`) is the compiled-core function `clojure.core/apply` (#956). Both realize every item of the last argument before the call, so an infinite seq never reaches a variadic function, unlike the JVM |
| `partial`, `comp`, `complement` | ✅ | | | em `clojure.core` (Clojure) |
| Higher-order (`map`/`filter`/…) | ✅ | | | ver STANDARD_LIBRARY_SCOPE |
| Tail recursion via `recur` | ✅ | | | garantida; sem TCO geral (ver RUNTIME_SPEC) |
| `trampoline` | | ✅ | | p/ recursão mútua em tail |

---

## Namespaces

| Recurso | MVP | Depois | Fora | Observações |
| --- | :-: | :-: | :-: | --- |
| `ns` (forma básica) | ✅ | | | `:require`, `:refer`, `:as`. Prefix lists `[prefix lib [lib2 opts...]]` and `(prefix lib ...)` in `:require`/`:use` load `prefix.lib` with their options (#872); a bare lib name with a period inside one is E0137, as on the JVM. The clauses are data: a `(:refer-clojure :exclude (name))` list is no macro call (#871) |
| `require` / alias `:as` | ✅ | | | `(:require [clojure.core :as c])` and `(:use [clojure.core ...])` load no source, since the compiled core is in every program; `c/x` in code resolves like `clojure.core/x`, core macros included, and quoted `'c/x` stays `c/x` (#924). A syntax-quote evaluated as run-time data keeps `c/x`, where the JVM reads `clojure.core/x`. A `require` call outside the `ns` form, as `(require (symbol ns))` in a function, loads nothing at run time (#1288): it returns nil when each named namespace is compiled into the program and throws `java.io.FileNotFoundException` `Could not locate ...` with the JVM's message otherwise; its `:as` and `:refer` have no run-time effect. A top-level `require` with quoted literal libspecs, also inside a top-level `do`, `try`, `when` or `when-not`, loads them into the build, and its `:as`, `:as-alias` and `:refer` apply to the forms that follow, as the JVM evaluates the call before reading them (#1311). Its namespaces load where the call stands, between the forms of the requiring namespace, and requiring a namespace whose `ns` form already ran loads nothing, as `*loaded-libs*` does on the JVM, so an extension may require its loader back (#1346); a computed libspec loads nothing at build time. `clojure-native run` loads such a namespace from its source roots and throws the same exception for one that no root holds and the interpreter does not provide |
| `refer` / `:refer [..]` / `:refer :all` | ✅ | | | `:all` suportado mas desencorajado; functions and vars resolve in compiled code since #244 (also `:use` with `:only`); `:rename {orig new}` makes `new` call or pass `target/orig` unless a local shadows it, and hides `orig` (#924); `(:refer-clojure :rename {orig new})` does the same for `clojure.core/orig` (#871), core macros included (#1147); `(:refer-clojure :exclude [..])` and a namespace's own definitions (from their position on) stop a name from naming a core macro or a recognized core function, and a local, a parameter or a field shadows one in operator position, while special forms are never shadowed (ADR-0029, #1147); `:only` is not interpreted, since a namespace's own definitions take precedence over `clojure.core` |
| `use` | | ✅ | | tratado como `require :refer :all` |
| Resolução de símbolos | ✅ | | | ver COMPILER_PIPELINE; `clojure.core/x` resolves like `x` for primitives, forms and core macros (#218) |
| Vars privadas (`^:private`/`defn-`) | ✅ | | | |
| Carregamento de módulos multi-arquivo | ✅ | | | grafo de dependências (Fase 9) |
| Compilação separada / incremental | | ✅ | | cache por unidade |
| Objetos de namespace | ✅ | | | `*ns*`, `find-ns` and `the-ns` return interned `clojure.lang.Namespace` objects of the build's namespaces (#901); `ns-name`, `str` and `instance?` work on them, and `ns-aliases` maps the `require :as` aliases recorded at build time to Namespaces, with those of top-level `(alias 'a 'ns.name)` calls with quoted symbols, also inside a top-level `do`, `try`, `when` or `when-not`, which also name the namespace of later `::a/k` keywords (#1127); any other `alias` call returns nil and changes nothing, and `:as-alias` is not recorded. `*clojure-version*` is `{:major 1 :minor 12 :incremental 5 :qualifier nil}` and `clojure-version` gives `"1.12.5"` (#1128). At run time `*ns*` is the namespace of the `ns` form whose top-level forms are running, and `user` before the first one, as while the JVM loads a file; it keeps the last one afterwards (#1087). `ns-interns`, `ns-publics`, `ns-refers` and `ns-map` (#902) read build-time tables: Vars of top-level `def`/`defn` (with `.ns`/`.sym`), registered `java.lang` and `:import`ed classes and records; record factories and core primitives such as `inc` are not Vars; `:refer-clojure :exclude` and `:rename` apply, though a `:rename` of a name a `:require` does not refer still maps it (#1115). `resolve`, `requiring-resolve` and `ns-resolve` return Vars (#1115): an unqualified symbol is looked up in `ns-map` of the namespace (its own definitions, then refers and renames, then clojure.core without the excluded names, and classes), a qualified one through the namespace's aliases; `resolve` uses the namespace the call is compiled in, where the JVM reads `*ns*` at run time. `(resolve env sym)` and `(ns-resolve ns env sym)` give nil for a symbol that the environment map `env` holds (#1300). A top-level `(ns-unmap *ns* 'sym)` or `(ns-unmap 'current.ns 'sym)` returns nil and drops `sym` from `resolve`, `ns-resolve` and these tables, until a later top-level definition of `sym` (#1077); the tables hold the state after the last form, so a `resolve` before the unmap also misses it, compiled callers keep the definition, and any other `ns-unmap` is E0100. `class?` holds for any unqualified dotted symbol with a capitalized last segment and for record name keywords, since class values are those natively |
| `in-ns` dinâmico | | | ✅ | fora do modelo AOT do MVP |

---

## Macros

| Recurso | MVP | Depois | Fora | Observações |
| --- | :-: | :-: | :-: | --- |
| `defmacro` | ✅ | | | executadas em build-time pelo interpretador (ADR-0004); same-namespace macros delivered in #212; vector, map and keyword-argument (`& {:keys [...]}`) destructuring of macro parameters and of `let` in macro bodies delivered in #245; `with-meta`/`array-map` for syntax-quote type hints in #246; interpreter values carry metadata in #994: `with-meta`, `vary-meta` and `meta` on symbols and collections, macro arguments keep their reader metadata and a returned form keeps it as `^` (without the JVM's `:line`/`:column`), and other natives see plain values; `atom`, `deref`/`@`, `swap!`, `reset!`, `binding` (restored after the body, also on failure), `assert` with the JVM's `Assert failed:` text, `resolve` and `*clojure-version*` (1.12.5) in #994; BigInt literals and arithmetic within 128 bits (a BigInt operand gives a BigInt, overflow past 128 bits fails, `(= 5N 5)` is true and integer comparison is exact), `Long/MAX_VALUE`/`Long/MIN_VALUE`, `bit-and`/`bit-or`/`bit-xor`/`bit-and-not`/`bit-not`, the shifts and `bit-set`/`bit-clear`/`bit-flip`/`bit-test` on longs only, `long` (out of range fails), `double`, `num`, `repeat` with a count, single-collection `mapcat` and `butlast` in #995; `seq?` (true for interpreter lists, including quoted calls), eager `partition` with 2, 3 and 4 arguments (a nonpositive size or step fails instead of building the JVM's infinite sequence), `zipmap`, `nnext` and `nthnext` in #968; ratio and BigDecimal literals still cannot be evaluated in a macro body; `gensym` with one counter shared by the build's namespace interpreters in #247; `*ns*` (the namespace being compiled, as a symbol), `ns-name` and `dissoc` in #256; build-time `clojure.string` (`replace` with strings, chars, regexes and function replacements, `split`, `join`, `lower-case`/`upper-case` with JVM Unicode mapping, `trim`, `blank?`, affix tests) through `:require … :as` aliases, regex matching over an ADR-0022 subset (since #1244 with the inline flags `i s m x`, the anchors `\A \z \Z` and `\Q…\E`, as the runtime engine; no lookaround, named or atomic groups, backreferences, possessive quantifiers or class intersection), and skipped definitions reported with their reason in #429; maps are seqs of `[key value]` entry vectors, eager `into`, `list*`, `merge`, `empty`, `key`, `val`, `flatten`, `group-by` and `clojure.set`'s `union`, `difference` and `intersection` in #1070; `sequential?`, `identical?` (JVM object identity: interned keywords, cached small longs and ASCII chars), `boolean`, `namespace`, and `instance?`/`class?` with a class name written as a symbol (the `java.lang` scalars, the `clojure.lang` collection and function interfaces and the known exception classes) in #1071; `partial`, `comp`, `complement`, eager `map-indexed`, `filterv`, `drop-while`, `take-nth` (a nonpositive step fails) and `ffirst` in #1072; `if-let`, `if-some` and `when-some` in #1073, with `macroexpand-1`/`macroexpand` of the interpreter's own bootstrap macros and `ns-resolve`; since #1153 the shared core macros expand to the JVM's one-step forms, including `case*` tables, `letfn*`, `declare` and the JVM's generated names since #1232; `doall` and `dorun` (sequences are already eager) and `partition-all` with 2 and 3 arguments (a nonpositive size or step fails) in #922; `eval` of a data form in the session's global environment in #874 (compiled programs still have no `eval`, #539). `for` and `doseq` with `:let`, `:when` and `:while` modifiers (eager, as every interpreter sequence) in #1122; `letfn` with mutually recursive functions in #873; `juxt`, `not-empty`, `int` (out of range fails), `read-string` of one form, the promoting `+'`, `-'`, `*'`, `inc'` and `dec'` (and, since #1200, the wrapping `unchecked-` operators, `integer?` and `quot`/`rem`/`mod` of BigInts; specs/NUMERIC_CONTRACT.md; since #1201, `hash` with the JVM's hasheq, sets held in the JVM hash order and `Duplicate key` thrown for map and set literal keys equal at run time), `catch` of `StringIndexOutOfBoundsException`, `ArrayIndexOutOfBoundsException`, `ArrayStoreException`, `StackOverflowError`, `ClassNotFoundException` and `ExecutionException` with their JVM parents, and `Compiler/CHAR_MAP` in #1123; a function call that recurses past the interpreter's stack budget throws `java.lang.StackOverflowError` in #1126; `:refer`, `:refer :all`, `:use` and `:use … :only` of the interpreter's `clojure.string` and `clojure.set` names, and the functions of required `clojure.*` libraries the compiler does not embed, in #1124; `defonce` (evaluated once per namespace), the data `def`s of required namespaces shared as values, so a `defonce` atom serves as a build-time registry, and `update` in #1113; `macroexpand-1`/`macroexpand` of user macros of the namespace, of required namespaces by alias or full name, and referred ones in #1114; `defmacro` forms returned by another macro's expansion in a namespace that writes none, as macrovich's `deftime`, in #1125. `resolve`, `ns-resolve`, `eval`, `macroexpand`, `instance?` and `class?` are dispatched as special forms, so they work only in operator position, except `macroexpand-1` and `macroexpand`, which are also values (#1153); a local or parameter that shadows a user macro is called, as on the JVM (#1152); first-class Vars in #1194: `(var x)`/`#'x`, `def`, `resolve`, `ns-resolve` and `requiring-resolve` return the interned Var, printed `#'ns/name`, equal and `identical?` to itself, with `{:ns ns :name name}` metadata plus the name's metadata and docstring, and `deref`/`var-get`, `var?`, `bound?`, `alter-var-root` and calling a Var work; `find-ns` and `the-ns` return namespace objects (`clojure.lang.Namespace`), while `*ns*` is still a symbol; each build-time interpreter interns its own Vars; thread bindings in #1195: `binding`, `with-bindings`, `with-bindings*`, `with-local-vars` and `push-thread-bindings`/`pop-thread-bindings` bind the Var for their body, restored also on failure, `set!`/`var-set` change the innermost binding, `thread-bound?` reports it, binding a non-`^:dynamic` Var throws `IllegalStateException` (the interpreter's own `clojure.core` natives are exempt), a `def` without an init leaves the Var unbound, and the printing functions write to `*out*`, which can be bound to `*err*` or a `cljn.io/string-writer`; metadata in #1196: `conj`, `assoc`, `dissoc`, `disj`, `empty`, `pop`, `into` and `update` keep the collection's metadata, `^{...}` on a vector, map or set literal is evaluated, and atoms carry `:meta`, `reset-meta!` and `alter-meta!`; references in #1237: `compare-and-set!`, `swap-vals!`, `reset-vals!`, watches, volatiles, `delay`/`force`, `memoize`, and `future` run in the calling thread (ADR-0030 AD8); core.async channels and `go` blocks run at build time and in `clojure-native run` with the compiled program's CPS rewrite (`clojure_expand::go_blocks`), the dispatch queue drained after a `run` script (#1247); since #1236 `require`, `ns` and a qualified name load the embedded `clojure.*` namespaces from `src/stdlib/` (so `clojure.set` is its source, not interpreter natives), adding only the names the interpreter does not define, and since #1235 interop forms and compiled-core helpers resolve through the shared lowering and on-demand loading; strings are still indexed by `char`, not by UTF-16 unit (#1283) |
| `definline` | ✅ | | | (#1303) both engines expand it with the shared expander: a syntax-quote template (the reader's `seq`/`concat`/`list`/`apply vector`/`hash-set`/`hash-map`/`with-meta` calls) is evaluated on the parameter symbols into the body of a `defn`, followed by `(var name)`; a template with other code, a spliced parameter or `&` params stays unexpanded and is reported. No `:inline` metadata is stored, since the native compiler does not inline |
| Expansão de macros | ✅ | | | |
| `macroexpand` / `-1` / `macroexpand-all` | ✅ | | `-all` em `clojure.walk` | em corpos de macro; `macroexpand-all` só no `clojure.walk` de build-time (#1153); in compiled code (#1297) a quoted form is expanded at build time by the program's macros and the shared `clojure.core` expanders; a computed form, or a core macro without a shared expander (`defn`, `let`, `doseq`…), is returned when its head names no core macro and otherwise throws ex-info `:kind :unsupported`; a core step that yields a user-macro call is not expanded again |
| Syntax-quote / gensym (`x#`) | ✅ | | | |
| Macros do usuário entre namespaces | ✅ | | | macro deve estar compilada antes do uso; delivered in #213 through aliases, full names, `:refer` and `:refer :all`/`:use` |
| `&form` / `&env` | parcial | ✅ | | `&form` sim; `&env` mapeia cada local visível para `nil` (a JVM usa `LocalBinding`), sem os locais gerados por destructuring, e é `nil` no topo (#1152) |
| Macros que fazem I/O em build-time | | | ✅ | sandbox restringe (ver Segurança / ADR-0004) |

---

## Estruturas de dados

| Recurso | MVP | Depois | Fora | Observações |
| --- | :-: | :-: | :-: | --- |
| Persistent list / cons | ✅ | | | |
| Persistent vector (bitmapped trie) | ✅ | | | 32-way (ver RUNTIME_SPEC) |
| Persistent array-map (pequeno) | ✅ | | | ordem de inserção; promove p/ hash-map após 8 entradas |
| Persistent hash-map (HAMT) | ✅ | | | ordem de iteração da JVM pelo hasheq (#1112); `dissoc` e `hash-map` mantêm hash-map |
| Persistent hash-set | ✅ | | | sobre hash-map; todo set itera na ordem da JVM, inclusive até 8 membros (#1112) |
| `seq` / `ISeq` | ✅ | | | abstração central |
| Lazy seq | ✅ | | | realização preguiçosa + memoização |
| Chunked seq | | ✅ | | otimização de throughput |
| Queue (`PersistentQueue`) | | ✅ | | subconjunto executável antecipado (#363): `PersistentQueue/EMPTY` com `:import`, `conj`, `peek`, `pop`, `seq`/`count`/`reduce`/`into`; `pop` copia em tempo linear e não há `=` entre filas |
| Sorted map / set (red-black) | | ✅ | | |
| Transients | | ✅ | | subconjunto executável antecipado; edit tokens completos depois |

---

## Abstrações

| Recurso | MVP | Depois | Fora | Observações |
| --- | :-: | :-: | :-: | --- |
| `defprotocol` / `extend-type` | | ✅ | | simple-parameter subset, including literal nil; methods may have several arities (#364). A protocol without methods is a marker: `extend-type` and `extend-protocol` with no implementations mark the type, which `satisfies?` then reports (#1346). `clojure.lang.IDeref` is a target: atoms, volatiles, delays, Vars, `reduced` values and futures dispatch to it before `Object` (#1346) |
| `extend-protocol` | | ✅ | | implemented at top level for the same subset (#196); targets may be `clojure.lang` interfaces (`IPersistentMap`, `IPersistentVector`, `IPersistentSet`, `IPersistentList`, `ISeq`), the abstract classes `APersistentMap`/`APersistentVector`/`APersistentSet` or fully qualified names (#321, #416); a program protocol's interface as target reaches the records that implement that protocol inline, except where a record implements the extended protocol itself (#416). `java.util.Map` covers every native map and is the fallback of a record without its own implementation, as records are maps on the JVM; `Object` covers every non-nil value without a more specific implementation, and `nil` stays separate (#462). `java.util.Map$Entry`, `IMapEntry`, `AMapEntry` and `MapEntry` cover the entries that maps produce and `(MapEntry. k v)`, before the vector implementation; a literal two-item vector is not an entry (#1116). Lazy seqs, including `map`/`for` results, `iterate` and `repeat` use the `ISeq` implementation; a `clojure.lang.LazySeq` target takes precedence for lazy seqs. Because `ISeq` and `IPersistentList` share one native key, a lazy seq also reaches an `IPersistentList` extension, which the JVM does not (#977) |
| dynamic `extend` | | ✅ | | top-level `(extend Type Proto {:method f ...} ...)` with literal maps for program protocols (#905): each value is any expression, evaluated once in source order, called by every arity the protocol declares. Any other `extend` of a program protocol, with maps computed at run time (`merge`, `assoc`, a Var) or inside a function, registers every method of the protocol when it runs, each looking its function up in the map at the call, so a method the map lacks throws the JVM's `No implementation of method` IllegalArgumentException; unlike the JVM, the type then satisfies the protocol for those methods too (#1274). `(instance? ns.Proto x)` is true for records and deftypes that implement `Proto` inline, and `(:impls Proto)` maps each class extended through `extend`, `extend-type` or `extend-protocol` to functions that call the protocol methods |
| `defrecord` | | ✅ | | Fase 10. Inline `Object.toString` dispatches through `.toString` and `str` (#806). The class constructors `(Name. args)` and `(new Name args)`, by short or dotted class name, call the positional factory `->Name`, so a wrong number of fields is E0103 at build time (#975). |
| `deftype` | | ✅ | | Supports inline `java.io.Closeable` (#800) by qualified or imported name. A `deftype` or `defrecord` implementing `clojure.lang.Indexed` inline serves `nth` with and without not-found, and so sequential destructuring (#1000). Supported (#433): `(deftype Name [fields] Proto (method [this args] body) ...)` with plain symbols, optional `^:unsynchronized-mutable` (#761), and `^String`, `^java.lang.String` or `^long` tags (#798), or any other class tag, capitalized or dotted, such as `^PushbackReader` (#1294). Class tags keep the boxed field value; other primitive tags and array aliases such as `^int` and `^longs` are E0100. Long fields coerce construction and assignment to the Native fixnum range and throw `ExceptionInfo` for invalid values. An instance is a host object of class `munged.ns.Name`, equal only to itself and not a map; methods see the fields as locals, parameters shadowing them. `(Name. args)`, `(ns.Name. args)` and `->Name` construct it, the name as a value is its class (`(type x)`), and a top-level `(ns-unmap *ns* '->Name)` drops the factory at build time. Other field metadata (including `^:volatile-mutable` and other type hints), options such as `:load-ns`, other Java interfaces and `(.-field x)` are not supported; such a `deftype` is E0100 `(new Name args)` constructs as `(Name. args)` does (#975). |
| `definterface` | | ✅ | | (#1273) becomes a protocol whose method functions have hidden names (`__cljn-iface-I-m`), so no Var shadows a namesake such as `update` or `range`, and no Java class is generated. `deftype`, `defrecord` and `extend-type` implement it inline, `(.m x args)` calls it when `x` is hinted with the interface or when one interface alone declares `m` with that arity and no registered host member does, and `instance?` of the interface is true of its inline implementors. The bootstrap interpreter also accepts `reify` of it; compiled `reify` supports only `IReduceInit` (#540). An interface cannot extend another. |
| `reify` | | ✅ | | só `clojure.lang.IReduceInit` com `(reduce [this f init] ...)` (#462): um objeto que `reduce` com valor inicial chama, com closures e `this`; `reduce` sem valor inicial lança `:unsupported-host-call`, e outras interfaces são erro de build que as nomeia |
| Metadata em valores | ✅ | | | `meta`, `with-meta` and `vary-meta` on persistent vectors (#857), array, hash and sorted maps and records (#962), symbols (#987), non-empty lists and cons cells (#978), atoms (#903) and named Vars, whose metadata holds only `:name` and `:ns` (#1096); a quoted symbol or list keeps its reader metadata (`(meta '^:private foo)`, `(meta '^:m (1 2))`), without the JVM's `:line` and `:column`, and `=`, `hash` and printing ignore a symbol's or list's metadata; the empty list, lazy seqs, sets and functions do not carry metadata natively yet, nor Vars their other keys (#529, #920) |
| Multimethods (`defmulti`/`defmethod`) | | ✅ | | dispatch por igualdade já executável; `defmulti` accepts a docstring and attribute map before the dispatch function (#391); a class-name dispatch value (`String`, `clojure.lang.APersistentMap`, `java.lang.Number`, ...) also matches the classes below it in the JVM hierarchy of native values, the most specific winning, and unrelated matches throw `{:kind :ambiguous-dispatch}` where the JVM throws IllegalArgumentException (#417); the concrete JVM seq classes `clojure.lang.Cons`, `LazySeq`, `PersistentVector$ChunkedSeq`, `PersistentArrayMap$Seq` and `PersistentHashMap$NodeSeq` are class values too, but native seqs report `clojure.lang.ISeq`, so methods for them never match and `instance?` on them is false (#866); a multimethod belongs to its namespace, so two namespaces may define namesakes (#1069), and `defmethod` names it as a call does: unqualified in its namespace, referred, or through a namespace or alias (#1068); `get-method` of a multimethod named directly, referred or through a namespace or alias returns the method a call would run, `:default` included, or nil, and `(instance? clojure.lang.MultiFn x)` is true for such a name; a multimethod reached through a local or another value is false for `instance?` and leaves `get-method` unresolved (#1002); without an exact or class method, a call dispatches by `isa?` of the global hierarchy (`derive`, `underive`) or of its `:hierarchy` option, vectors item by item, and `prefer-method` on a named multimethod breaks ties, as the JVM's MultiFn; matches that neither dominates throw `{:kind :ambiguous-dispatch}`, and a contradicting preference is not rejected (#1272); since #1305 the bootstrap interpreter reads the runtime's class parent table, so `isa?` of classes and dispatch on a class reach superclasses and interfaces in both engines; `(.getMethod mm dv)` and `(.dispatchFn mm)` of `clojure.lang.MultiFn` work on any value that is a top-level `defmulti`'s function at run time, such as a Var's value, since program initialization records each one with its number; the dispatch function of a keyword is returned as the function that calls it (#1347); record classes are not supported |
| Hierarquias (`derive`,`isa?`,`parents`) | | ✅ | | |
| Interfaces Java equivalentes | | | ✅ | não existem; usar protocols |

---

## Estado e concorrência

| Recurso | MVP | Depois | Fora | Observações |
| --- | :-: | :-: | :-: | --- |
| `atom` (`swap!`,`reset!`,`compare-and-set!`) | ✅ | | | single-threaded runtime, so updates need no CAS; `swap-vals!`, `reset-vals!`, `add-watch` and `remove-watch` (#1129), with watches in the native map's order; watches on Vars, refs and agents throw `ex-info` `{:kind :unsupported}` |
| `deref`/`@` | ✅ | | | |
| `volatile!` | ✅ | | | |
| `delay` / `force` | ✅ | | | |
| `binding` / dynamic Vars | ✅ | | | thread-local; base de macros de I/O. `with-bindings`/`with-bindings*` sobre mapas de Vars montados em tempo de execução (#380); nativamente qualquer `def` pode ser vinculada, e uma Var de `defn` lança IllegalStateException |
| `promise` / `deliver` | | ✅ | | precisa de threads/bloqueio |
| `future` / `future-call` | ✅ | | | single-threaded (#432, ADR-0023 runtime): the body runs on the calling thread before `future` returns; `deref` returns its value or throws `java.util.concurrent.ExecutionException` over what it threw; `future?`, `future-done?`, `realized?`, no-op `shutdown-agents`; no `future-cancel` or timed `deref` |
| `def` sem inicializador e `bound?` | ✅ | | | Declara uma Var sem root, distinta de uma root nil. Uma declaração posterior preserva a root, e uma única definição inicializada pode suceder à declaração (#847). A name that only `declare` names is such a Var in compiled code (#1298); `declare` of a name that the namespace or `clojure.core` defines, or of a primitive, interns nothing and leaves that definition. |
| `thread-bound?` e `set!` em Vars globais | ✅ | | | Observam e alteram o binding ativo de um `def` compilado. A saída normal ou excepcional restaura o valor e o estado de binding anteriores (#846). |
| `with-local-vars`, `var-get`, `var-set` | ✅ | | | `with-local-vars` liga cada nome a uma Var anônima e a vincula ao valor inicial durante o corpo, via `with-bindings*`; depois a Var continua utilizável e fica desvinculada até `alter-var-root` guardar uma raiz. `var-set` sem binding ativo lança IllegalStateException (#904). |
| Outros bindings dependentes de threads | | ✅ | | |
| `locking` | ✅ | | | evaluates the lock once, then the body (#999); the runtime is single-threaded (ADR-0023), so no monitor is taken, and a nil lock does not throw NullPointerException. `monitor-enter`/`monitor-exit` stay unsupported |
| `ref` / STM / `dosync` | | | ✅ | complexidade alta; adiado deliberadamente |
| `agent` | | | ✅ | |
| `core.async` / channels | | | ✅ | requer scheduler/go-blocks; muito pós-MVP |

As marcas nesta tabela descrevem o escopo-alvo original, não o snapshot executável.
Vars dinâmicas e `binding` já sustentam os caminhos ativos de redirecionamento e
streams em memória; bindings adicionais dependentes de threads continuam futuros. O
contrato de implementação, streams, arquivos e reader em runtime está em
[IO_SPEC](IO_SPEC.md).

---

## Números — política explícita `[DECISÃO]`

MVP:

- Inteiro literal → `java.lang.Long` de 64 bits. **Sem** promoção automática para
  `BigInt`. A literal in the 63-bit fixnum range `[-2^62, 2^62 - 1]` is an immediate
  fixnum; one in the rest of the 64-bit range, quoted or not, is a boxed Long
  (ADR-0026, #888), as are `Long/MIN_VALUE`, `Long/MAX_VALUE` and integers that
  `read-string` and `clojure.edn/read-string` read. Both representations are
  `java.lang.Long` for `=`, hashing, ordering, printing, `class` and dispatch.
  `Long/bitCount`, `Long/numberOfLeadingZeros`, `Long/numberOfTrailingZeros` and
  `Long/reverse` work on the 64-bit two's complement, and `(Long. x)` takes an
  integer or decimal text (#997). A token beyond the 64-bit range reads as a double, where the JVM reads a `BigInt`.
  `+ - * inc dec`, unary `-`, `quot rem mod abs max min`, the comparisons, `==`,
  `zero? pos? neg? even? odd?`, `Long/parseLong`, `parse-long` and `format` accept
  boxed Longs (#889).
- Overflow: `+ - * inc dec` and unary `-` continue past the fixnum range into boxed
  Longs and throw the catchable `java.lang.ArithmeticException` "long overflow" only
  past 2^63, as the JVM (ADR-0026, #889). `(quot Long/MIN_VALUE -1)` is
  Long/MIN_VALUE, and `(/ Long/MIN_VALUE -1)` is the BigInt 9223372036854775808N
  (#912). `+' -' *' inc' dec'` promote an overflowing Long result to a BigInt
  (ADR-0027, #911); `unchecked-*` remain `[FUTURO]`. `/` of rationals by zero
  throws the catchable ArithmeticException "Divide by zero" (#912); `quot`, `rem`
  and `mod` of Longs by zero are still fatal (#939).
- Ponto flutuante → `f64`, semântica IEEE-754.
- `byte` and `unchecked-byte` return native `java.lang.Byte` values (#461), immediates
  holding -128..127, as are `Byte/MIN_VALUE` and `Byte/MAX_VALUE` (#997).
  `Integer/MIN_VALUE` and `Integer/MAX_VALUE` are Longs, where the JVM gives
  Integers (#606). Arithmetic and comparison widen them to Longs; `=`, hashed
  collections and `compare` treat a Byte as the Long of the same value; `class` is
  `java.lang.Byte` and `integer?`/`int?`/`number?` are true. `format` renders a negative
  Byte in 8-bit and a Long in 64-bit two's complement under `%x`, `%X` and `%o`.
  Protocol extension to `Number` or `Long` does not cover Bytes, which dispatch only
  on `Byte`. Compiled `==` compares Native integer and double values (#801).
  The bit operations and the `long`/`int`/`unchecked-*` coercions cover 64-bit Longs
  (#890, STANDARD_LIBRARY_SCOPE); `rem` accepts integers only.
- `/` between rationals is exact, as on the JVM (ADR-0027, #912): `(/ 1 2)` is the
  Ratio `1/2`, `(/ 4 2)` the Long 2 and `(/ 4N 2)` the BigInt 2N. A Ratio is
  reduced, with a positive denominator; one that reduces to 1 is a BigInt, so
  `(+ 1/2 1/2)` is `1N`. Ratios compare exactly, are `=` only to Ratios, convert
  to double through 16 significant digits as `Ratio.doubleValue`, print as
  `num/den` and are `rational?` and `number?`; `numerator` and `denominator`
  return BigIntegers. `/` accepts exactly two arguments natively.
  `(.numerator r)` and `(.denominator r)` of a Ratio, `.bitLength` of a BigInt
  and `rationalize` (exact for Longs, BigInts, Ratios and BigDecimals; a double
  goes through its shortest decimal digits) serve clojure.math.numeric-tower
  (#1304). A `BigDecimal` `.setScale` takes scale 0 with `BigDecimal/ROUND_UP`,
  `ROUND_DOWN`, `ROUND_CEILING` or `ROUND_FLOOR` only; another scale or mode
  throws ex-info `:unsupported-host-call`. A class-qualified call such as `Math/floor` is
  a static member call even where a protocol method shares its name.
- `BigInt` and `BigInteger` values (ADR-0027, #909–#911) come from `bigint` and
  `biginteger`, which convert doubles from their shortest decimal digits as the
  JVM does, and from the promoting operators. They compare, hash and order with
  Longs, round to the nearest double in contagion and comparisons with doubles,
  and divide exactly under `/` when divisible. `integer?`, `number?` and
  `rational?` are true for them, `int?` is not. The emulated `.shiftLeft` of a
  BigInteger shifts right for a negative distance, rounding toward negative
  infinity (#1002).
- `BigDecimal` values (ADR-0027, #914) come from `bigdec`, which parses strings as
  `new BigDecimal(String)`, reads doubles through `Double.toString` and expands
  Ratios exactly. `+ - * inc dec` follow the JVM scale rules and `/` returns the
  exact quotient at the preferred scale, throwing "Non-terminating decimal
  expansion; no exact representable decimal result." when there is none. Integer
  and Ratio operands become BigDecimals; a double operand gives a double.
  BigDecimals compare by value, are `=` only to BigDecimals of the same value
  whatever the scale, print as `BigDecimal.toString` (`M` under `pr`) and are
  `decimal?`, `rational?` and `number?`. Unary `-` (and `abs`) of a BigDecimal
  with a negative scale returns it at scale 0 (`(- -1E+3M)` prints `1000M`,
  `1E+3M` on the JVM), an equal value.
- `with-precision`, the `N`/`M`/ratio literals and `quot`/`rem`/`mod`/`long`
  and the coercions of Ratios and BigDecimals: **Planned** by
  [ADR-0027](adr/0027-numeric-tower.md) (#913, #915, #916). The ADR fixes the
  representation, contagion, `=`/`==`/`hash` and printing.

---

## `nil`, verdade e igualdade `[JVM→DECISÃO]`

- `nil` e `false` são os únicos valores falsos; todo o resto é verdadeiro.
- `nil` ≠ `false` em `=` (`(= nil false)` → `false`).
- `=` é igualdade de valor estrutural; `identical?` é identidade de referência
  (#349): imediatos (fixnums, chars, nil, booleanos) e keywords iguais são
  idênticos, como os valores internados ou em cache da JVM; strings e símbolos
  comparam por referência.
- Igualdade numérica entre categorias segue `[JVM]` no que estiver no escopo (só `i64`
  e `f64` no MVP): `(= 1 1.0)` → `false` (como Clojure). `==` faz comparação numérica.

---

## Resumo do que **não** está no MVP (para evitar ambiguidade)

Interop Java fora do registro da ADR-0021 sem `build --jvm-interop` (#459), `proxy` (exceto `proxy [ThreadLocal]`, #899), `gen-class`, regex fora do dialeto da ADR-0022, `with-precision`,
tagged literals, multimethods,
transients, chunked seqs, STM/agents/core.async, `future`/`promise`,
`eval`/REPL/hot-reload, `monitor-*` (`locking` não toma monitor, #999).

Exceção explícita: `eval` existe no core compilado para que namespaces como
`io.pedestal.interceptor` compilem, mas sempre lança um `ex-info` capturável com
`:kind :unsupported` em tempo de execução (#366).

Cada item acima que alguém tente usar deve produzir **erro de compilação diagnosticável**
(arquivo:linha:coluna + sugestão), nunca comportamento silencioso divergente — ver
política em [COMPATIBILITY_SPEC.md](COMPATIBILITY_SPEC.md).

O snapshot executável antecipou dois itens originalmente classificados como pós-MVP:
multimétodos por igualdade de valor e transients básicos. A classificação histórica das
colunas é preservada; o suporte e suas lacunas exatas são definidos pelos casos
`active`/`xfail` da suíte de conformidade.

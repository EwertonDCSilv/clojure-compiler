# Gate nativo de I/O

Status: **parcialmente implementado**. Este documento define o contrato necessário
para declarar o compilador `I/O-ready`; ele não afirma que toda a superfície descrita
já está implementada. A classificação executável continua sendo a matriz em
[`tests/conformance/`](../tests/conformance): output, flush, redirecionamento,
`slurp`/`spit`, `read-string` e streams de string possuem casos `active`, enquanto as
lacunas com caminho de teste permanecem `xfail`.

## Escopo do primeiro gate

O primeiro gate é Linux x86_64, síncrono, bloqueante e com texto UTF-8 estrito. Ele
inclui streams padrão, contexto do processo, arquivos textuais e binários, paths,
filesystem, lifecycle explícito e reader em runtime.

Rede, sockets, URLs, subprocessos, terminal interativo, file watchers, `load-file`,
`eval` e carregamento dinâmico ficam fora. Programas compilados recebem as permissões
normais do processo. Macros continuam sem I/O por padrão, conforme a
[ADR-0004](adr/0004-macro-execution.md).

As referências semânticas são as APIs oficiais de
[`clojure.core`](https://clojure.github.io/clojure/branch-master/clojure.core-api.html),
[`clojure.edn`](https://clojure.github.io/clojure/clojure.edn-api.html),
[`clojure.java.io`](https://clojure.github.io/clojure/branch-clojure-1.8.0/clojure.java.io-api.html)
e o contrato de
[`clojure.main`](https://clojure.org/reference/repl_and_main). Onde objetos Java
seriam necessários, esta spec define uma API nativa deliberadamente diferente.

## Dependências bloqueantes

O gate é dividido em seis marcos ordenados. Um marco não pode ser declarado completo
sem os anteriores.

| Marco | Dependência | Critério mínimo |
| --- | --- | --- |
| IO-0 | Exceções capturáveis, `try/catch/finally`, Vars dinâmicas e `binding` | exceção atravessa frames, `finally` sempre executa e bindings são restaurados |
| IO-1 | `Char`, `Float`, `Symbol`, metadata, `Bytes`, `Path` e handles | valores têm igualdade, impressão, rooting e erros de tipo definidos |
| IO-2 | stdin/stdout/stderr, argv, ambiente e redirecionamento | streams dinâmicos funcionam com arquivo, memória e pipe |
| IO-3 | arquivos textuais/binários, buffering, seek e lifecycle | leitura/escrita parcial é repetida; nenhum handle vaza |
| IO-4 | filesystem, metadata, symlinks e operações recursivas | sandbox de teste e regras de segurança são observáveis |
| IO-5 | reader EDN e reader de código em runtime | corpus diferencial é igual ao reader do compilador no subconjunto ativo |

IO-0 é uma dependência arquitetural, não apenas uma conveniência de API. Sem unwind
capturável não é possível garantir fechamento em `with-open`, restauração de bindings
ou erros de I/O categorizados.

O snapshot atual já possui unwind genérico, Vars dinâmicas e `binding` no caminho
compilado: `throw` e `try`/`catch`/`finally` atravessam frames, executam `finally` e
restauram bindings. IO-0 continua aberto porque hierarquia de exceções, erros de I/O
capturáveis por tipo e `ex-data` completo ainda não estão entregues.

## Modelo de valores e ABI

`Bytes` é um array compacto indexado por bytes sem sinal de 0 a 255. A API `cljn.io`
nunca o altera, mas ele é o `byte[]` do interop (#452): `byte-array` cria um array novo,
`aset` o altera no lugar e `aget`/`seq` leem itens `java.lang.Byte` com sinal.
Conversões de/para string validam UTF-8. Cada operação que produz `Bytes` aloca um
array próprio; uma mutação por `aset` é vista por quem guarda o mesmo array (como um
`ByteArrayInputStream` sobre ele), como na JVM.

`Path` guarda a representação nativa do SO. Strings fornecidas a construtores de I/O
sempre representam paths; texto em memória exige `string-reader`. Um `Path` pode
continuar válido mesmo se seus bytes não forem representáveis em UTF-8. Nesse caso,
qualquer conversão textual falha com `:invalid-encoding`, sem alterar o path.

Handles de reader, writer, input stream e output stream são objetos GC que apontam para
recursos externos mantidos atrás da ABI C. Enquanto abertos, ficam registrados como
recursos externos vivos. `close!` remove o registro e é idempotente; operações
posteriores falham com `:closed`. Streams padrão não podem ser fechados.

Toda leitura e escrita usa buffers internos. Uma chamada de ABI por byte ou caractere
é uma falha do gate. Escritas parciais e `EINTR` são tratadas em loop; arquivos grandes
são transmitidos em blocos, sem `slurp` implícito nas APIs de streaming.

## Standard streams and process context

### `clojure.core`

O runtime fornece Vars dinâmicas:

- `*in*`, `*out*` e `*err*`;
- `*command-line-args*`;
- `*flush-on-newline*`, inicialmente `true`.

As funções `print`, `println`, `pr`, `prn`, `newline`, `flush` e `read-line` usam os
bindings correntes. `print` produz representação legível por humanos; `pr` produz
representação de dados quando houver uma. As variantes com `n` acrescentam newline.
`println`/`newline` fazem flush somente quando `*flush-on-newline*` for verdadeiro.

Readable printing (#350): `pr`, `prn` and `pr-str` quote strings with the JVM
escapes (`\"`, `\\`, `\n`, `\t`, `\r`, `\f`, `\b`) and print characters as
`\a` or by name (`\newline`, `\space`, `\tab`, `\return`, `\formfeed`,
`\backspace`) at every level. `print` and `println` print them raw at every level.
`str` of a string or character is raw and of nil is empty at the top level, while
collection elements, nil included, use the readable form. `*print-readably*` is
not supported.

`with-in-str` vincula `*in*` a um reader em memória. `with-out-str` vincula `*out*` a
um writer em memória, fecha o recurso e retorna seu conteúdo mesmo com zero writes.
`with-open` avalia os inicializadores da esquerda para a direita e fecha os handles na
ordem inversa, inclusive durante unwind. Se corpo e fechamento falharem, a exceção do
corpo é primária e as falhas de fechamento são anexadas aos dados da exceção.

### Launcher e processo

`cljn.process/getenv` retorna string ou `nil`; `environment` retorna um mapa imutável
do snapshot corrente; `cwd` retorna `Path`. Nomes/valores de ambiente inválidos para o
SO geram exceção categorizada.

O launcher preenche `*command-line-args*` sem incluir o nome do executável. Um
namespace principal só é invocado automaticamente quando escolhido por
`build --main ns` ou pelo manifesto. Nesse modo, `ns/-main` recebe os mesmos argumentos,
como em `clojure -M -m`. No modo script, os argumentos são vinculados, mas nenhuma
função `-main` é descoberta implicitamente.

## Encoding and line rules

Streams textuais, `slurp` e `spit` aceitam somente UTF-8 no primeiro gate. Decoding é
estrito e incremental: uma sequência inválida ou incompleta gera
`:invalid-encoding`, inclusive quando cruza a fronteira entre buffers.

`read-line`:

1. remove um terminador `LF` ou `CRLF`;
2. preserva outros caracteres, inclusive `CR` isolado;
3. retorna a última linha quando EOF ocorre sem terminador;
4. retorna `nil` quando EOF ocorre antes de qualquer caractere.

`read-char` retorna `Char` ou `nil` no EOF. `unread-char` mantém no mínimo um caractere
de pushback e rejeita overflow do buffer. As APIs binárias nunca fazem normalização de
newline ou transcodificação.

## API de `clojure.core`

Além do baseline de saída, o gate ativa:

- `slurp`, `spit`, `read` e `read-string`;
- `with-open`, `with-in-str` e `with-out-str`;
- as Vars e funções de stream definidas acima.

`slurp` e `spit` aceitam string ou `Path`. `spit` trunca por padrão; append e overwrite
são opções explícitas. Nenhuma dessas funções substitui as APIs de streaming para
arquivos grandes.

Native state (#988): runtime `read-string` and `read` read the EDN forms below
plus symbols, the reader macros `'x`, `@x`, `~x`, `~@x` and `#'x` as
`(quote x)`, `(clojure.core/deref x)`, `(clojure.core/unquote x)`,
`(clojure.core/unquote-splicing x)` and `(var x)`, and regex literals `#"..."` as
`java.util.regex.Pattern` values. Symbol spellings follow `LispReader`: `a:`,
`a::b`, `/a`, `a/` and `ns:/a` are invalid, and `@`, `~`, `^`, backquote and
backslash end a token. Floats, ratios, syntax-quote, metadata `^`, `#(...)`,
`#_`, reader conditionals and `#=` throw `{:kind :invalid-input}`, as does a
regex outside the ADR-0022 dialect, where the JVM throws
PatternSyntaxException.

## API de `clojure.edn`

`clojure.edn/read` e `read-string` aceitam:

- `:eof`, valor retornado quando nenhum formulário existe;
- `:readers`, mapa de símbolos de tag para funções;
- `:default`, função chamada para tags não registradas.

O reader EDN rejeita forms exclusivas de código, símbolos inválidos e `#=`. Ele lê um
form por chamada, preservando o restante do stream. Erros incluem localização em
linha, coluna e offset de byte nos dados da exceção.

Native state (#752): `:readers` and `:default` are implemented as above. Symbols
are EDN values; the Clojure reader macros, regex literals and tokens holding `@`
or `~` are `{:kind :invalid-input}`, as in `clojure.lang.EdnReader` (#988). The
runtime reader calls the function while it reads, innermost tag first, before
the enclosing collection takes the result. A tag without either throws
RuntimeException `No reader function for tag <tag>`, and an exception from the
function propagates unchanged. `#inst` and `#uuid` have no built-in runtime
reader: without a `:readers` entry they are `{:kind :invalid-input}`
(built-in readers are **Planned** in
[#756](https://github.com/EwertonDCSilv/clojure-compiler/issues/756)). Duplicate
set elements and map keys still collapse where the JVM rejects them. Errors
carry no source location yet.

## Native `clojure.java.io` bridge (#232)

`clojure-native build` embeds `src/stdlib/clojure/java/io.clj` and its native
dependencies offline, via `:require` or qualified references. It adds no C ABI.

- `as-file` takes one argument and performs no I/O. It converts strings and
  native path values into a native File, and preserves nil and existing Files.
  Other values throw `ex-info` with `:kind :invalid-input` (#455).
- `file` returns a native File from a path, preserves an existing File, and
  resolves relative child components without I/O. `reader` opens a UTF-8 File
  or path, decodes a registered InputStream, or reuses an existing reader.
  It accepts an optional UTF-8 `:encoding`; other options throw `:unsupported`
  before opening. The caller owns explicit close (#832).
- `writer` eagerly opens a File, string or native path as a UTF-8, truncating file writer,
  or returns an existing native writer/output handle unchanged. It rejects nil,
  bad types and embedded NUL before opening. The caller or `with-open` closes the
  handle, including on exception unwind; wrapping never closes or duplicates it.
- Every trailing `writer` option, including `:append` and `:encoding`, throws
  `:unsupported` **before opening or truncating**. No option is silently ignored.
- `resource` searches the build's declared resource roots (#409, replacing the
  #232 rejection). `clojure-native build --resource-path DIR` (repeatable) embeds
  every regular UTF-8 file below `DIR`, named by its `/`-separated relative path;
  the first declared root wins for a repeated name. Symbolic links to files are
  followed and to directories skipped. A missing root or a non-UTF-8 file is a
  build error. Both arities return a `java.net.URL` host object that `slurp`
  reads without I/O, or nil for an absent name, as the JVM does for a resource
  outside its classpath; without roots every name is absent. Names are compared
  verbatim, so directories and leading `/` are never found. Bad names throw
  `:invalid-input`; the optional loader is ignored. Classloaders, URIs, URL
  members, binary resources and JVM classpath lookup are not emulated.

Native validation errors include `:operation`; underlying opening failures retain
`cljn.io`'s error contract. File creation uses the native File path rules. Existing
memory/file output handles have their existing capabilities; this bridge introduces
no Java BufferedWriter wrapper or automatic flush/close at construction.

The [Clojure/JVM 1.12.5 source](https://github.com/clojure/clojure/blob/clojure-1.12.5/src/clj/clojure/java/io.clj)
is the reference for the portable path spelling, UTF-8 output and `with-open`
lifecycle; Java object representation, options and classloader lookup deliberately
differ. Level-C cases and native CLI tests cover these boundaries,
including GC stress, missing parents, NUL paths, truncation and unwind.

## `java.io` stream views (#413) and `java.nio` buffers (#422)

The host-class registry (ADR-0021) exposes `java.io` classes over the native byte
streams of `cljn.io`, for code written against Java streams such as
`io.pedestal.service.impl` and `io.pedestal.http.body-params`. The views add no
stream state or ABI entry. `type` and `class` name the byte streams'
classes, and `instance?` follows their JVM superclasses (`runtime/105_class_hierarchy.c`).

- `ByteArrayOutputStream.` (0 or 1 arguments) is a native byte output stream.
  The size is only validated, and a negative one throws IllegalArgumentException.
  `.write` takes a byte array, an integer (written as `(mod b 256)`), a string or
  a character (UTF-8), and `.toByteArray` returns the bytes written so far.
- `ByteArrayInputStream.` over a byte array is a native byte input stream.
  `.read` returns the next byte (0..255) or -1.
- `PushbackInputStream.` wraps an input stream with a one-byte pushback buffer:
  `.unread` pushes a byte back, and a second unread before a read throws
  `java.io.IOException` `Push back buffer is full`.
- `InputStream.read(byte[])` fills the destination up to its length, returns
  the number of bytes written, and preserves the destination tail after a short
  read. It returns -1 at EOF with a nonempty buffer and 0 for an empty buffer.
  `Writer.write(String, offset, length)` uses UTF-16 bounds (#830).
- `InputStreamReader.` (UTF-8 by default or as its charset) reads the rest of the
  stream **eagerly** and returns a native string reader. Malformed UTF-8 becomes
  U+FFFD.
- The single-argument `PushbackReader.` returns the native reader itself, which already pushes back
  one character.
- `(PrintWriter. writer)` returns the native writer itself (#1315), which also takes
  `.print` (`null` for nil), `.println` with zero or one argument, `.append` and
  `.flush`; its `class` is the writer's. Another argument is unsupported.
- `(PushbackReader. reader size)` wraps a reader with a LIFO buffer of the given
  positive UTF-16 capacity. `.read` returns a UTF-16 unit or -1 at EOF, and
  `.unread` throws IOException when the buffer is full. `(.read r chars off n)`
  fills a `char-array` and returns the count, or -1 at EOF; unlike the JVM it
  reads until `n` units or EOF. `(.unread r chars off n)` pushes those units
  back so the next read returns `chars[off]` first, or throws when they do not
  fit (#1313). `.close` closes the wrapped reader. `extend-type` can target the
  wrapper's nominal class (#827).
- `(clojure.lang.LineNumberingPushbackReader. reader)` (#906) wraps a native
  reader as on the JVM: a one-unit pushback buffer over a line-numbering reader.
  `.read` returns CR, LF and CRLF as one LF. `.getLineNumber` and
  `.getColumnNumber` count from 1; EOF after text ends a line (JDK 21), and
  unreading a LF decrements the column but not the line. `.readLine` returns
  the rest of the line or nil at EOF. `extend-type` can target the class, and
  without its own implementation it uses the one of its nearest superclass, as
  on the JVM (#1056): an extension of `java.io.PushbackReader`,
  `java.io.FilterReader` or `java.io.Reader` reaches it, and one of
  `java.io.Reader` also reaches `StringReader` and `PushbackReader`. The native
  readers of `*in*` and `clojure.java.io/reader` are not instances of these
  classes. `*in*` stays the native standard input, and `read-line` cannot
  read from one (**Planned**, #934). `java.io.BufferedReader` is a class value
  only; no native reader is one.
- `OutputStreamWriter.` returns the byte output stream itself. Text written through
  it, including `binding [*out* writer]`, is appended as UTF-8, and `.flush` has
  nothing to flush. An integer `.write` through this view writes a byte, not a
  character.
- `PipedOutputStream.` is a native byte output stream without the JVM's 1024-byte
  pipe buffer, so writes never block. `PipedInputStream.` is a host object; after
  `.connect` to such a stream, its first read takes every byte written so far (#432).
  With one thread, the writer of `ring.util.io/piped-input-stream` has finished by
  then (see the single-threaded `future` in LANGUAGE_SCOPE); a JVM reader would also
  see later writes. Reading an unconnected or closed pipe, or connecting a pipe
  twice, throws `java.io.IOException` with the JVM message.
- `java.io.File` (#431) is a host object over its path, normalized as on Unix
  (repeated slashes collapse, a trailing slash is dropped). `(File. parent child)`
  takes a File or string parent; an empty parent resolves against `/`.
  - `getPath`, `getName`, `getParent`, `getAbsolutePath` (against the process
    working directory) and `str` read the path without I/O.
  - `exists`, `isDirectory`, `isFile`, `length`, `lastModified`, `delete` and
    `listFiles` call the `cljn.io` file-system primitives. A missing path has
    length and time 0, and `delete` returns false on failure, as on the JVM.
  - Differences: `lastModified` has second precision; `listFiles` returns a
    vector sorted by name, not an array; `getCanonicalPath` of a missing path is
    lexical, while the JVM resolves links in its existing prefix.
  - `File/separator` and `File/separatorChar` are `/`. `clojure.java.io/as-file`
    constructs that same native File representation (#455).
  - Files compare and hash by path, and `slurp` and `spit` accept a File (#970).
  - `File/createTempFile prefix suffix [dir]` creates an empty file named by the
    prefix, a random decimal number and the suffix (`.tmp` when nil) in `dir` or
    `/tmp` (#970). A prefix shorter than three characters throws
    IllegalArgumentException and a missing directory IOException, with the JVM
    messages. Differences: the number has 60 random bits, and `java.io.tmpdir`
    cannot be changed.
  - `.toPath` returns a `sun.nio.fs.UnixPath` host object over the same path,
    whose `str` is the path, `.toFile` the File back, and which compares by path.
    `java.nio.file.Files/delete` deletes it or throws `NoSuchFileException` with
    the path as message (#970). Path and Files are emulated JDK classes
    (`--no-emulated-jdk-classes` leaves them unresolved).
- `java.io.StringWriter` (#970, an emulated JDK class) is the native string
  writer that `with-out-str` binds: `.write`, `.flush` and `.close` come from
  `java.io.Writer`, `str` and `.toString` return its text, `type` names
  `java.io.StringWriter`, and it prints as `#object[java.io.StringWriter "text"]`
  without the identity hash.
- `clojure.java.shell/sh` (#993) runs a program from the leading strings and
  waits for it: `:in` is a string fed to stdin (stdin is closed at once without
  it), `:dir` the working directory and `:env` a map that replaces the whole
  environment. It returns `{:exit :out :err}` with UTF-8 text; a program killed
  by a signal exits with 128 plus the signal. A program that cannot start throws
  IOException `Cannot run program "x": error=2, No such file or directory`, with
  `(in directory "d")` after the name when `:dir` is given, as the JVM words it.
  The runtime (`runtime/170_process.c`) forks and execs the program and drains
  its stdout and stderr with poll while it writes stdin, so no pipe deadlocks;
  output is buffered in memory and the call blocks. Other `:in` types and
  encodings throw `{:kind :unsupported}`; `*sh-dir*`, `*sh-env*`,
  `with-sh-dir` and `with-sh-env` are not provided.
- `(ProcessHandle/current)` (#993) is a handle whose `.pid` is the process id.
  `System/getProperty` defines `os.name` and `os.arch` with the JVM's names for
  the build platform (`Linux`, `Mac OS X`; `amd64`, `aarch64`) and
  `java.version` as `"21"`, the JDK whose behavior the runtime follows. The
  build-time macro interpreter answers the same three properties for the build
  host (#994); any other property is nil there.
- `java.io.StringReader` (#991, an emulated JDK class) reads a string:
  `(StringReader. s)` builds it (nil throws NullPointerException), `.read`
  returns its UTF-16 units, a supplementary character as a surrogate pair, and
  then -1, and `.ready` is true while it is open. `.close` may repeat; after it
  `.read` and `.ready` throw IOException `Stream closed`. It is a source for
  `LineNumberingPushbackReader` and both `PushbackReader` constructors, and
  `instance?` of `java.io.Reader` holds. The three-argument `.read` is not
  provided: there are no native char arrays.
- Native character readers report the class of the JVM reader they stand for
  (#1085): `*in*` and `with-in-str`'s `*in*` are
  `clojure.lang.LineNumberingPushbackReader`, `clojure.java.io/reader` of a
  file or input stream is `java.io.BufferedReader`, and `InputStreamReader.` is
  `java.io.InputStreamReader`. `class`, `type`, `instance?` and protocol
  dispatch, which falls back through the `java.io.Reader` hierarchy, use that
  class. `(PushbackReader. r)` of a native reader returns `r` with its own
  class, where the JVM's is `java.io.PushbackReader`. Byte input streams keep
  `java.io.ByteArrayInputStream`.
- `instance? java.io.Closeable` is true for native streams, readers and writers,
  PushbackInputStream and PipedInputStream objects, channels, and types with
  an inline `java.io.Closeable` method (#800).
- `.close` closes the native handle, closes the stream under a `PushbackInputStream`,
  or calls the inline Closeable method and returns nil.
  `with-open` calls the inline Closeable method or closes native handles directly. On a PushbackInputStream it leaves
  the underlying stream open, while the JVM closes it.
- `java.io.IOException` and `java.io.EOFException` are registered Throwable
  classes, distinct from the native I/O error maps that `cljn.io/IOException`
  catches.
- `java.nio.ByteBuffer` (#422) is a `java.nio.HeapByteBuffer` host object over a
  byte array:
  - `ByteBuffer/wrap` and `ByteBuffer/allocate` create it, and a negative size
    throws IllegalArgumentException;
  - `.capacity`, `.position`, `.limit`, `.remaining` and `.hasRemaining` read it;
  - there are no direct buffers, byte orders, marks or relative puts.
- `Channels/newChannel` wraps a byte output stream as a writable channel, or an
  input stream as a readable one.
  - `.write` on a writable channel copies the buffer's remaining bytes, moves its
    position to the limit, and returns the count.
  - `Channels/newInputStream` returns the stream under a readable channel, where
    the JVM returns a new stream over the channel.
  - `.close` closes the stream under a channel; `with-open` leaves it open.
- Every charset other than UTF-8 throws `:unsupported-host-call`, and so does
  every other receiver or argument. File streams are not views.

## API nativa `cljn.io`

`cljn.io` substitui as partes portáveis de `clojure.java.io` sem expor classes Java.

### Paths e bytes

- Paths: `path`, `join`, `parent`, `file-name`, `normalize`, `real-path`, `absolute?`.
- Bytes: `bytes`, `bytes?`, `byte-count`, `bytes->vector`, `bytes->string`,
  `string->bytes`.

`normalize` é lexical; `real-path` consulta o filesystem e resolve symlinks.
`bytes` valida cada elemento como inteiro de 0 a 255.

### Recursos

- Arquivo: `reader`, `writer`, `input-stream`, `output-stream`.
- Memória: `string-reader`, `string-writer`, `byte-input-stream`,
  `byte-output-stream`.
- Resultado em memória: `writer-string`, `output-bytes`.
- Lifecycle: `close!`, `closed?`, `flush!`.

Opções de criação, append e overwrite são keywords nomeadas. Construtores que recebem
string interpretam-na como path; nunca como conteúdo.
`writer-string` e `output-bytes` devolvem snapshots imutáveis do conteúdo acumulado;
não fecham nem resetam o handle.

### Texto, binário e posição

- Texto: `read-char`, `unread-char`, `read-line`, `read-block!`, `write!`.
- Binário: `read-bytes`, `write-bytes!`.
- Arquivo: `seek!`, `position`, `truncate!`, `copy!`.

`read-block!` e `read-bytes` podem retornar menos que o tamanho solicitado e retornam
um valor vazio somente para pedido de tamanho zero; no EOF retornam `nil`.
`seek!` usa offsets não negativos no primeiro gate.

### Filesystem and recursive safety

- Inspeção: `exists?`, `file?`, `directory?`, `symlink?`, `attributes`, `list`.
- Criação: `create-directory!`, `create-directories!`, `create-symlink!`.
- Mudança: `copy!`, `move!`, `delete!`, `read-link`.
- Árvores: `copy-tree!`, `delete-tree!`.

`attributes` retorna pelo menos tipo, tamanho, permissões e timestamps disponíveis.
Listagens têm ordem determinística por `Path` para tornar builds e testes reproduzíveis.

Operações recursivas nunca seguem symlinks. Overwrite requer opção explícita. A
remoção da raiz do filesystem é sempre recusada, mesmo se o processo tiver permissão.
O implementador deve usar operações relativas a descritores quando disponíveis para
reduzir corridas entre validação e uso; a API não promete atomicidade para árvores.

## Erros

Falhas de I/O lançam `cljn.io/IOException`. Natively, that name is an explicit
`catch` mapping rather than a class (#357): the runtime and `cljn.io` throw the
error map directly, so `(catch cljn.io/IOException e ...)` selects exactly the
values thrown without a host class. `ex-data` contém:

```clojure
{:kind      :not-found
 :operation :open-reader
 :path      #cljn/path "missing.txt"
 :os-code   2
 :message   "No such file or directory"}
```

Campos não aplicáveis podem ser `nil`, mas as chaves permanecem. As categorias mínimas
são `:not-found`, `:permission-denied`, `:already-exists`, `:invalid-encoding`,
`:eof`, `:closed`, `:incompatible-operation`, `:invalid-input`, `:would-block` e
`:other`. A mensagem não é oracle estável; `:kind` e `:operation` são.

Erros de tipo puros continuam usando a hierarquia de exceções da linguagem. Códigos do
SO não escapam como números de retorno.

## Reader de runtime

O parser de runtime é escrito em Clojure sobre primitivas bufferizadas de caracteres.
Há dois modos:

- `:edn`, conforme `clojure.edn`;
- `:clojure`, exatamente o subconjunto `active` do nível A da conformidade.

O parser Rust do compilador continua sendo a fonte do reader de build. As duas
implementações compartilham o mesmo corpus diferencial, diagnósticos equivalentes e
casos de leitura sequencial, mas não compartilham código. `#=` é rejeitado em ambos os
modos. Esta fase não introduz `load-file`, `eval` nem `require` dinâmico.

## Contrato da conformidade

Casos `build-run` podem incluir:

```toml
[run]
args = ["first", "ação"]
env = { APP_MODE = "test" }
stdin = "stdin.bin"
expected_exit = 0
platforms = ["linux"]
setup_symlinks = [{ path = "link", target = "target.txt" }]
expected_symlinks = [{ path = "copy/link", target = "target.txt" }]
```

Cada processo roda em diretório temporário isolado. `work.before/` é copiado antes da
execução; `work.after/` é o snapshot exato esperado. Paths de fixtures não podem ser
absolutos, conter `..` nem escapar do temporário. `expected.stdout.bin`,
`expected.stderr.bin` e fixtures `.bin` são comparados byte a byte; expectativas
textuais mantêm normalização de newline.

O oracle JVM é manual e só se aplica a APIs compatíveis de core/EDN. `cljn.*` usa
`oracle = "not-applicable"` ou uma divergência documentada.

## Gate de aceite

O gate completo exige simultaneamente:

1. todos os casos previstos promovidos a `active`, sem `xfail` de I/O;
2. `make compatibility` verde sem rede e sem JVM;
3. zero handles abertos no fim de cada caso, inclusive sob GC stress e exceção;
4. arquivos grandes processados em blocos, com testes que detectem buffering ausente;
5. sanitizers e gates de cobertura existentes preservados;
6. stdin/stdout/stderr comparados como bytes e filesystem comparado exatamente;
7. corpus EDN/código diferencial verde contra o parser do compilador;
8. riscos de leak, symlink race, remoção recursiva, encoding, bloqueio e escrita parcial
   cobertos por testes explícitos.

#!/usr/bin/env bash
set -Eeuo pipefail

# ==============================================================================
# scripts/analyze-osaca-v2.sh
#
# Extrai assembly AT&T de um binário ELF, isola uma função ou intervalo de
# endereços, marca um kernel de loop e executa o OSACA.
#
# Fluxo recomendado:
#
#   1) Primeira execução sem --start-line/--end-line:
#      o script extrai a função e mostra o assembly numerado.
#
#   2) Segunda execução informando as linhas do loop:
#      o script insere OSACA-BEGIN/OSACA-END, roda o OSACA e gera o grafo.
#
# Exemplo:
#
#   scripts/analyze-osaca-v2.sh \
#     --bin ./sieve-of-eratosthenes \
#     --func 'cormen_number_sieve-of-eratosthenes__mark-multiples' \
#     --arch ICX
#
#   scripts/analyze-osaca-v2.sh \
#     --bin ./sieve-of-eratosthenes \
#     --func 'cormen_number_sieve-of-eratosthenes__mark-multiples' \
#     --arch ICX \
#     --start-line 40 \
#     --end-line 118
#
# Também é possível extrair por endereço:
#
#   scripts/analyze-osaca-v2.sh \
#     --bin ./sieve-of-eratosthenes \
#     --start-address 0x74e8 \
#     --stop-address 0x7840 \
#     --arch ICX \
#     --start-line 1 \
#     --end-line 90
# ==============================================================================

PROGRAM_NAME="$(basename "$0")"
# Defaults resolve from the repository root, so the script behaves the same
# whether it is run from the root or from scripts/.
REPO_ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
SCRIPT_VERSION="2.0.0"

BIN=""
FUNC=""
ARCH=""
START_LINE=""
END_LINE=""
START_ADDRESS=""
STOP_ADDRESS=""
OSACA="${OSACA:-$REPO_ROOT/.venv/bin/osaca}"
OUT="${OUT:-$REPO_ROOT/osaca-analysis}"
EXTRACT_CALLEES=1
RUN_IGNORE_UNKNOWN=1
GENERATE_FULL_DISASM=1
PRINT_KERNEL=1

COMMON_CALLEES=(
  cljn_assoc
  cljn_vec_assoc
  do_assoc
  vnode_copy
  obj_alloc
  maybe_gc
  pv_nth
)

# Prints the Portuguese usage text.
usage() {
  cat <<EOF
Uso:

  $PROGRAM_NAME --bin BINARIO --arch ARQUITETURA [opções]

Seleção do código — use uma das formas:

  --func SIMBOLO
      Extrai uma função pelo nome do símbolo.

  --start-address ENDERECO --stop-address ENDERECO
      Extrai um intervalo de endereços quando o binário não possui símbolos.

Seleção do loop:

  --start-line N
      Primeira linha do kernel no assembly limpo.

  --end-line N
      Última linha do kernel no assembly limpo.

  Sem essas duas opções, o script somente extrai o assembly, mostra as linhas
  numeradas e lista os branches. Isso ajuda a encontrar o loop correto.

Configuração:

  --arch ARQUITETURA
      Microarquitetura aceita pelo OSACA, por exemplo:
      ICX, ICL, SPR, ZEN3, ZEN4 ou ZEN5.

  --osaca CAMINHO
      Caminho do executável OSACA.
      Padrão: <raiz do repositório>/.venv/bin/osaca

  --out DIRETORIO
      Diretório de saída.
      Padrão: <raiz do repositório>/osaca-analysis

Opções:

  --no-callees
      Não extrai as funções auxiliares comuns.

  --no-ignore-unknown
      Não executa a segunda análise com --ignore-unknown.

  --no-full-disasm
      Não gera o disassembly completo do binário.

  --no-print-kernel
      Não imprime o kernel marcado na tela.

  -h, --help
      Mostra esta ajuda.

Exemplo em duas etapas:

  $PROGRAM_NAME \\
    --bin ./sieve-of-eratosthenes \\
    --func 'cormen_number_sieve-of-eratosthenes__mark-multiples' \\
    --arch ICX

  $PROGRAM_NAME \\
    --bin ./sieve-of-eratosthenes \\
    --func 'cormen_number_sieve-of-eratosthenes__mark-multiples' \\
    --arch ICX \\
    --start-line 40 \\
    --end-line 118
EOF
}

# Prints `ERRO:` and the message on stderr, then exits with status 1.
die() {
  echo "ERRO: $*" >&2
  exit 1
}

# Prints `AVISO:` and the message on stderr.
warn() {
  echo "AVISO: $*" >&2
}

# Prints a blank line and a `==>` section header.
info() {
  echo
  echo "==> $*"
}

# Exits through `die` when command $1 is not on PATH.
require_command() {
  command -v "$1" >/dev/null 2>&1 || die "Comando não encontrado: $1"
}

# Prints $1 with each run of characters outside [A-Za-z0-9._-] replaced by `_`.
sanitize_name() {
  printf '%s' "$1" | sed -E 's/[^A-Za-z0-9._-]+/_/g'
}

# Turns objdump listing $1 into plain AT&T assembly in $2 for OSACA: drops
# symbol headers, addresses, symbolic targets, comments and blank lines.
cleanup_objdump_to_att() {
  local input="$1"
  local output="$2"

  sed -E \
    -e '/^[[:space:]]*[0-9a-fA-F]+ <.*>:/d' \
    -e 's/^[[:space:]]*[0-9a-fA-F]+:[[:space:]]*//' \
    -e 's/[[:space:]]+<[^>]+>//g' \
    -e 's/[[:space:]]+#.*$//' \
    -e '/^[[:space:]]*$/d' \
    "$input" > "$output"
}

# Disassembles symbol $1 of $BIN in AT&T syntax into $2.
extract_function() {
  local symbol="$1"
  local raw_output="$2"

  objdump \
    -d \
    -w \
    --no-show-raw-insn \
    -M att \
    --disassemble="$symbol" \
    "$BIN" > "$raw_output"
}

# Disassembles $BIN from address $1 to $2 in AT&T syntax into $3.
extract_addresses() {
  local start="$1"
  local stop="$2"
  local raw_output="$3"

  objdump \
    -d \
    -w \
    --no-show-raw-insn \
    -M att \
    --start-address="$start" \
    --stop-address="$stop" \
    "$BIN" > "$raw_output"
}

# Disassembles each known runtime helper defined in $BIN into directory $1,
# as raw and cleaned listings, and lists the missing ones.
extract_common_callees() {
  local dir="$1"

  mkdir -p "$dir"

  info "Extraindo funções auxiliares conhecidas"

  for callee in "${COMMON_CALLEES[@]}"; do
    if nm -n --defined-only "$BIN" 2>/dev/null | awk '{print $3}' | grep -Fxq "$callee"; then
      local safe
      safe="$(sanitize_name "$callee")"

      extract_function "$callee" "$dir/${safe}.objdump.asm"
      cleanup_objdump_to_att \
        "$dir/${safe}.objdump.asm" \
        "$dir/${safe}.att.s"

      echo "  extraído: $callee"
    else
      echo "  ausente:   $callee"
    fi
  done
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --bin)
      [[ $# -ge 2 ]] || die "--bin exige um valor"
      BIN="$2"
      shift 2
      ;;
    --func)
      [[ $# -ge 2 ]] || die "--func exige um valor"
      FUNC="$2"
      shift 2
      ;;
    --arch)
      [[ $# -ge 2 ]] || die "--arch exige um valor"
      ARCH="$2"
      shift 2
      ;;
    --start-line)
      [[ $# -ge 2 ]] || die "--start-line exige um valor"
      START_LINE="$2"
      shift 2
      ;;
    --end-line)
      [[ $# -ge 2 ]] || die "--end-line exige um valor"
      END_LINE="$2"
      shift 2
      ;;
    --start-address)
      [[ $# -ge 2 ]] || die "--start-address exige um valor"
      START_ADDRESS="$2"
      shift 2
      ;;
    --stop-address)
      [[ $# -ge 2 ]] || die "--stop-address exige um valor"
      STOP_ADDRESS="$2"
      shift 2
      ;;
    --osaca)
      [[ $# -ge 2 ]] || die "--osaca exige um valor"
      OSACA="$2"
      shift 2
      ;;
    --out)
      [[ $# -ge 2 ]] || die "--out exige um valor"
      OUT="$2"
      shift 2
      ;;
    --no-callees)
      EXTRACT_CALLEES=0
      shift
      ;;
    --no-ignore-unknown)
      RUN_IGNORE_UNKNOWN=0
      shift
      ;;
    --no-full-disasm)
      GENERATE_FULL_DISASM=0
      shift
      ;;
    --no-print-kernel)
      PRINT_KERNEL=0
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      die "Opção desconhecida: $1"
      ;;
  esac
done

[[ -n "$BIN" ]] || die "Informe --bin"
[[ -n "$ARCH" ]] || die "Informe --arch"
[[ -f "$BIN" ]] || die "Binário não encontrado: $BIN"

if [[ ! -x "$BIN" ]]; then
  warn "O arquivo não está marcado como executável: $BIN"
fi

if [[ -n "$FUNC" && ( -n "$START_ADDRESS" || -n "$STOP_ADDRESS" ) ]]; then
  die "Use --func ou o par --start-address/--stop-address, não ambos"
fi

if [[ -z "$FUNC" ]]; then
  [[ -n "$START_ADDRESS" && -n "$STOP_ADDRESS" ]] \
    || die "Informe --func ou o par --start-address/--stop-address"
fi

if [[ -n "$START_LINE" || -n "$END_LINE" ]]; then
  [[ -n "$START_LINE" && -n "$END_LINE" ]] \
    || die "Use --start-line e --end-line juntos"

  [[ "$START_LINE" =~ ^[0-9]+$ ]] \
    || die "--start-line deve ser um inteiro positivo"

  [[ "$END_LINE" =~ ^[0-9]+$ ]] \
    || die "--end-line deve ser um inteiro positivo"

  (( START_LINE >= 1 )) || die "--start-line deve ser maior que zero"
  (( END_LINE >= START_LINE )) \
    || die "--end-line deve ser maior ou igual a --start-line"
fi

require_command file
require_command readelf
require_command objdump
require_command nm
require_command sed
require_command awk
require_command grep
require_command nl
require_command tee

if [[ ! -x "$OSACA" ]]; then
  if command -v osaca >/dev/null 2>&1; then
    OSACA="$(command -v osaca)"
    warn "Usando OSACA encontrado no PATH: $OSACA"
  else
    die "OSACA não encontrado em '$OSACA' nem no PATH"
  fi
fi

mkdir -p "$OUT" "$OUT/callees"

echo "$PROGRAM_NAME v$SCRIPT_VERSION"

info "Identificando o binário"
file "$BIN"
readelf -h "$BIN" | grep -E 'Class:|Machine:|Type:' || true

info "Informações da CPU local"
if command -v lscpu >/dev/null 2>&1; then
  lscpu | grep -E 'Model name:|Vendor ID:|CPU family:|Model:' || true
else
  warn "lscpu não encontrado; confirme manualmente se --arch=$ARCH corresponde à CPU"
fi

echo
echo "Arquitetura informada ao OSACA: $ARCH"

if (( GENERATE_FULL_DISASM )); then
  info "Gerando disassembly completo"
  objdump \
    -d \
    -w \
    --no-show-raw-insn \
    -M att \
    "$BIN" > "$OUT/full.objdump.asm"

  echo "Arquivo: $OUT/full.objdump.asm"
fi

info "Gerando lista de símbolos relacionados"
nm -n --defined-only "$BIN" 2>/dev/null \
  | grep -Ei 'mark-multiples|count-primes|initial-flags|sieve|cljn_assoc|cljn_vec_assoc|obj_alloc|maybe_gc|pv_nth' \
  | tee "$OUT/relevant-symbols.txt" || true

if [[ -n "$FUNC" ]]; then
  info "Validando símbolo: $FUNC"

  if ! nm -n --defined-only "$BIN" 2>/dev/null | awk '{print $3}' | grep -Fxq "$FUNC"; then
    die "Símbolo não encontrado: $FUNC. Tente usar --start-address e --stop-address."
  fi

  BASE_NAME="$(sanitize_name "$FUNC")"
  RAW_ASM="$OUT/${BASE_NAME}.objdump.asm"
  CLEAN_ASM="$OUT/${BASE_NAME}.att.s"

  extract_function "$FUNC" "$RAW_ASM"
else
  BASE_NAME="addresses_$(sanitize_name "$START_ADDRESS")_$(sanitize_name "$STOP_ADDRESS")"
  RAW_ASM="$OUT/${BASE_NAME}.objdump.asm"
  CLEAN_ASM="$OUT/${BASE_NAME}.att.s"

  info "Extraindo intervalo $START_ADDRESS até $STOP_ADDRESS"
  extract_addresses "$START_ADDRESS" "$STOP_ADDRESS" "$RAW_ASM"
fi

cleanup_objdump_to_att "$RAW_ASM" "$CLEAN_ASM"

[[ -s "$CLEAN_ASM" ]] \
  || die "O assembly limpo ficou vazio. Verifique o símbolo ou os endereços."

TOTAL_LINES="$(wc -l < "$CLEAN_ASM" | tr -d ' ')"

info "Assembly extraído"
echo "Bruto:  $RAW_ASM"
echo "Limpo:  $CLEAN_ASM"
echo "Linhas: $TOTAL_LINES"

if (( EXTRACT_CALLEES )); then
  extract_common_callees "$OUT/callees"
fi

if [[ -z "$START_LINE" ]]; then
  info "Assembly numerado"
  nl -ba "$CLEAN_ASM"

  info "Branches encontrados"
  nl -ba "$CLEAN_ASM" \
    | grep -E '\b(jmp|ja|jae|jb|jbe|je|jne|jg|jge|jl|jle|call)\b' \
    || true

  cat <<EOF

O assembly foi extraído, mas nenhuma região de loop foi informada.

Localize o loop interno na listagem acima e execute novamente com:

  --start-line N --end-line N

Arquivos gerados em:

  $OUT

Dica: o kernel de mark-multiples deve incluir a comparação do índice,
a chamada de cljn_assoc, o incremento do múltiplo e o branch de retorno.
EOF

  exit 0
fi

(( END_LINE <= TOTAL_LINES )) \
  || die "--end-line=$END_LINE excede as $TOTAL_LINES linhas do assembly"

KERNEL_ASM="$OUT/${BASE_NAME}.osaca.s"

awk -v start="$START_LINE" -v end="$END_LINE" '
NR == start { print "# OSACA-BEGIN" }
{ print }
NR == end { print "# OSACA-END" }
' "$CLEAN_ASM" > "$KERNEL_ASM"

if (( PRINT_KERNEL )); then
  info "Kernel marcado"
  nl -ba "$KERNEL_ASM"
fi

NORMAL_REPORT="$OUT/${BASE_NAME}.osaca.txt"
DOT_FILE="$OUT/${BASE_NAME}.dot"
SVG_FILE="$OUT/${BASE_NAME}.svg"
PDF_FILE="$OUT/${BASE_NAME}.pdf"
IGNORE_REPORT="$OUT/${BASE_NAME}.ignore-unknown.txt"

info "Executando OSACA sem ignorar instruções desconhecidas"

set +e
"$OSACA" \
  --syntax ATT \
  --arch "$ARCH" \
  "$KERNEL_ASM" \
  | tee "$NORMAL_REPORT"
NORMAL_STATUS=${PIPESTATUS[0]}
set -e

if (( NORMAL_STATUS != 0 )); then
  warn "OSACA encerrou com status $NORMAL_STATUS na análise principal"
fi

info "Tentando exportar o grafo de dependências"

set +e
"$OSACA" \
  --syntax ATT \
  --arch "$ARCH" \
  --export-graph "$DOT_FILE" \
  "$KERNEL_ASM" \
  > "$OUT/${BASE_NAME}.graph-report.txt" 2>&1
GRAPH_STATUS=$?
set -e

if [[ -s "$DOT_FILE" ]]; then
  echo "Grafo DOT: $DOT_FILE"

  if command -v dot >/dev/null 2>&1; then
    dot -Tsvg "$DOT_FILE" -o "$SVG_FILE"
    dot -Tpdf "$DOT_FILE" -o "$PDF_FILE"

    echo "Grafo SVG: $SVG_FILE"
    echo "Grafo PDF: $PDF_FILE"
  else
    warn "Graphviz não encontrado. Instale com: sudo apt-get install graphviz"
  fi
elif (( GRAPH_STATUS != 0 )); then
  warn "Não foi possível exportar o grafo. Consulte:"
  warn "$OUT/${BASE_NAME}.graph-report.txt"
fi

if (( RUN_IGNORE_UNKNOWN )); then
  info "Executando análise auxiliar com --ignore-unknown"

  set +e
  "$OSACA" \
    --syntax ATT \
    --arch "$ARCH" \
    --ignore-unknown \
    "$KERNEL_ASM" \
    | tee "$IGNORE_REPORT"
  IGNORE_STATUS=${PIPESTATUS[0]}
  set -e

  if (( IGNORE_STATUS != 0 )); then
    warn "OSACA encerrou com status $IGNORE_STATUS na análise auxiliar"
  fi

  cat <<EOF

IMPORTANTE:
A análise com --ignore-unknown considera chamadas e instruções desconhecidas
como custo zero. Ela serve somente como limite inferior do scaffolding conhecido
pelo OSACA e não representa o custo real de cljn_assoc, alocação, memcpy ou GC.
EOF
fi

info "Resumo dos artefatos"
printf '%-28s %s\n' \
  "Assembly completo:" "${OUT}/full.objdump.asm" \
  "Símbolos relevantes:" "${OUT}/relevant-symbols.txt" \
  "Assembly bruto:" "$RAW_ASM" \
  "Assembly limpo:" "$CLEAN_ASM" \
  "Kernel OSACA:" "$KERNEL_ASM" \
  "Relatório principal:" "$NORMAL_REPORT"

if (( RUN_IGNORE_UNKNOWN )); then
  printf '%-28s %s\n' "Relatório auxiliar:" "$IGNORE_REPORT"
fi

if [[ -s "$DOT_FILE" ]]; then
  printf '%-28s %s\n' "Grafo DOT:" "$DOT_FILE"
fi

if [[ -s "$SVG_FILE" ]]; then
  printf '%-28s %s\n' "Grafo SVG:" "$SVG_FILE"
fi

if [[ -s "$PDF_FILE" ]]; then
  printf '%-28s %s\n' "Grafo PDF:" "$PDF_FILE"
fi

echo
echo "Concluído."

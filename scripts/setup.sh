#!/usr/bin/env bash
# Body OS: puesta en marcha del entorno de desarrollo (macOS; Linux con avisos).
#
#   git clone https://github.com/albertesga/body-os.git ~/body-os
#   cd ~/body-os
#   bash scripts/setup.sh            # pregunta antes de cada instalación
#   bash scripts/setup.sh --yes      # instala sin preguntar
#   bash scripts/setup.sh --check    # solo comprueba, no instala nada
#
# Compatible con el bash 3.2 de macOS. Idempotente: lo que ya está instalado se deja como está. No lee ni escribe
# secretos (.env, claves, tokens) y no usa sudo.
set -euo pipefail

OPENSPEC_VERSION="2.3.0"
NODE_MIN="22.20.0"
MARKETPLACE="claude-plugins-official"
PLUGINS=(frontend-design feature-dev pr-review-toolkit plugin-dev)

ASSUME_YES=0; CHECK_ONLY=0; SMOKE="ask"
for arg in "$@"; do
  case "$arg" in
    --yes|-y) ASSUME_YES=1 ;;
    --check) CHECK_ONLY=1 ;;
    --no-smoke) SMOKE="no" ;;
    --smoke) SMOKE="yes" ;;
    -h|--help) sed -n '2,13p' "$0"; exit 0 ;;
    *) echo "Opción desconocida: $arg" >&2; exit 2 ;;
  esac
done

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"
[[ -f CLAUDE.md && -d .claude ]] || { echo "No parece el repo de Body OS: $ROOT" >&2; exit 1; }

OS="$(uname -s)"
WARNINGS=()
bold() { printf '\n\033[1m%s\033[0m\n' "$1"; }
ok()   { printf '  ✓ %s\n' "$1"; }
warn() { printf '  ! %s\n' "$1"; WARNINGS+=("$1"); }
has()  { command -v "$1" >/dev/null 2>&1; }

# confirm "pregunta" → 0 si se acepta. En --check siempre no.
confirm() {
  [[ $CHECK_ONLY -eq 1 ]] && return 1
  [[ $ASSUME_YES -eq 1 ]] && return 0
  [[ -t 0 ]] || return 1
  local reply; read -r -p "  ? $1 [s/N] " reply
  [[ "$reply" =~ ^[sSyY]$ ]]
}

# version_ge A B → 0 si A >= B (x.y.z)
version_ge() {
  local IFS=.; local -a a=($1) b=($2); local i
  for i in 0 1 2; do
    (( ${a[i]:-0} > ${b[i]:-0} )) && return 0
    (( ${a[i]:-0} < ${b[i]:-0} )) && return 1
  done
  return 0
}

bold "1. Herramientas del sistema ($OS)"
if [[ "$OS" == "Darwin" ]]; then
  if xcode-select -p >/dev/null 2>&1; then ok "Xcode Command Line Tools"
  elif confirm "Faltan las Xcode Command Line Tools (las necesita Tauri). ¿Abrir su instalador?"; then
    xcode-select --install || true
    echo "  Termina la instalación en la ventana de macOS y vuelve a ejecutar este script."; exit 0
  else warn "Faltan las Xcode Command Line Tools: xcode-select --install"; fi
  if has brew; then ok "Homebrew"; else warn "Homebrew no está instalado (https://brew.sh). Se usa solo para instalar Node si falta."; fi
elif [[ "$OS" == "Linux" ]]; then
  if has pkg-config && pkg-config --exists webkit2gtk-4.1 2>/dev/null; then ok "webkit2gtk-4.1"
  else warn "Faltan dependencias de Tauri. En Debian/Ubuntu: sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev"; fi
else
  warn "Sistema no soportado por este script: $OS. Sigue https://v2.tauri.app/start/prerequisites/"
fi
has git && ok "git" || warn "git no está instalado"

bold "2. Rust"
[[ -f "$HOME/.cargo/env" ]] && . "$HOME/.cargo/env"
if ! has cargo; then
  if confirm "Rust no está instalado. ¿Instalarlo con rustup (instalador oficial)?"; then
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    . "$HOME/.cargo/env"
  fi
fi
if has cargo; then
  ok "$(rustc --version)"
  if has rustup; then
    for c in rustfmt clippy; do
      if rustup component list --installed 2>/dev/null | grep -q "^$c"; then ok "componente $c"
      elif confirm "¿Añadir el componente $c?"; then rustup component add "$c" && ok "componente $c"
      else warn "Falta el componente $c: rustup component add $c"; fi
    done
  fi
else warn "Rust no está instalado: https://rustup.rs"; fi

bold "3. Node.js (>= $NODE_MIN)"
node_ok() { has node && version_ge "$(node -v | sed 's/^v//')" "$NODE_MIN"; }
if ! node_ok; then
  if [[ "$OS" == "Darwin" ]] && has brew && confirm "Node $NODE_MIN o superior no está disponible. ¿Instalar Node con Homebrew?"; then
    brew install node
  fi
fi
if node_ok; then ok "Node $(node -v)"; else warn "Necesitas Node >= $NODE_MIN (https://nodejs.org). Los hooks y OpenSpec lo usan."; fi

bold "4. OpenSpec $OPENSPEC_VERSION"
openspec_version() { openspec --version 2>/dev/null | grep -Eo '[0-9]+\.[0-9]+\.[0-9]+' | head -n1; }
if [[ "$(openspec_version || true)" != "$OPENSPEC_VERSION" ]] && node_ok; then
  current="$(openspec_version || echo 'no instalado')"
  if confirm "OpenSpec: $current. ¿Instalar @fission-ai/openspec@$OPENSPEC_VERSION con npm -g?"; then
    npm install -g "@fission-ai/openspec@$OPENSPEC_VERSION"
  fi
fi
if has openspec; then
  v="$(openspec_version)"
  [[ "$v" == "$OPENSPEC_VERSION" ]] && ok "openspec $v" || warn "openspec $v instalado; el repo está fijado a $OPENSPEC_VERSION"
  if [[ $CHECK_ONLY -eq 0 ]]; then
    OPENSPEC_TELEMETRY=0 openspec config set telemetry.enabled false >/dev/null 2>&1 && ok "telemetría de OpenSpec desactivada"
  fi
else warn "openspec no está en el PATH; el hook Stop no podrá validar las specs"; fi

bold "5. Claude Code y plugins oficiales"
if ! has claude && confirm "Claude Code no está instalado. ¿Instalarlo con el instalador oficial?"; then
  curl -fsSL https://claude.ai/install.sh | bash
  export PATH="$HOME/.local/bin:$PATH"
fi
if has claude; then
  ok "Claude Code $(claude --version 2>/dev/null | head -n1)"
  if ! claude plugin marketplace list --json 2>/dev/null | grep -q "\"$MARKETPLACE\""; then
    if confirm "¿Añadir el marketplace oficial $MARKETPLACE?"; then
      claude plugin marketplace add anthropics/claude-plugins-official
    fi
  fi
  for p in "${PLUGINS[@]}"; do
    if claude plugin list --json 2>/dev/null | grep -q "\"$p@$MARKETPLACE\""; then ok "plugin $p"
    elif confirm "¿Instalar el plugin $p (ámbito proyecto)?"; then
      claude plugin install "$p@$MARKETPLACE" --scope project && ok "plugin $p"
    else warn "Falta el plugin $p: claude plugin install $p@$MARKETPLACE --scope project"; fi
  done
else warn "Claude Code no está instalado: https://code.claude.com/docs/en/setup"; fi

bold "6. Comprobación del entorno"
if node_ok; then
  args=(); has claude && args+=(--plugins)
  if node scripts/check-env.mjs ${args[@]+"${args[@]}"}; then ok "skills, subagentes, hooks y plugins"
  else warn "check-env.mjs encontró fallos (ver arriba)"; fi
  if has openspec; then
    OPENSPEC_TELEMETRY=0 openspec validate --all --strict --no-interactive >/dev/null 2>&1 \
      && ok "openspec validate --strict" || warn "openspec validate --strict falla: ejecútalo para ver el detalle"
  fi
fi

bold "7. Prueba real con Claude (opcional, gasta unos pocos tokens)"
run_smoke=0
if [[ "$SMOKE" == "yes" ]]; then run_smoke=1
elif [[ "$SMOKE" == "ask" && $CHECK_ONLY -eq 0 ]] && has claude && confirm "¿Pedir a Claude que liste las skills que detecta?"; then run_smoke=1; fi
if [[ $run_smoke -eq 1 ]]; then
  out="$(claude -p "Sin usar herramientas, lista solo los nombres de las skills que tienes disponibles en este proyecto, uno por línea." 2>&1 || true)"
  missing=()
  for s in tauri-desktop-engineering fitness-science exercise-library training-programming \
           fitness-assessments performance-analytics spec-autopilot openspec-propose; do
    grep -q "$s" <<<"$out" || missing+=("$s")
  done
  if [[ ${#missing[@]} -eq 0 ]]; then ok "Claude detecta las skills del proyecto"
  else warn "Claude no menciona: ${missing[*]}. Abre 'claude' en esta carpeta, acepta la confianza y revisa /skills."; fi
else
  echo "  Omitida. Para hacerla: bash scripts/setup.sh --smoke"
fi

bold "Resumen"
if [[ ${#WARNINGS[@]} -eq 0 ]]; then
  echo "  Todo listo. Abre Claude Code con: cd \"$ROOT\" && claude"
else
  echo "  ${#WARNINGS[@]} aviso(s):"; printf '   - %s\n' "${WARNINGS[@]}"
  exit 1
fi

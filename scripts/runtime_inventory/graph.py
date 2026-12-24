"""The fragment dependency graph of the native C runtime (#1205).

From the defined symbols and each symbol's references (see `objects.py`),
[`build`] derives, per fragment:

- the symbols it defines, and which of them are exported (`cljn_*` and the
  other global symbols the generated code and the C harnesses can reach);
- the other fragments it refers to, with the number of distinct symbols;
- the platform symbols it refers to, grouped by library.

[`candidates`] then checks the candidate modules of the modular runtime plan
(`CANDIDATES`): for each group of fragments, the symbols that fragments
outside the group refer to, which a module boundary must expose or root,
and the libraries the group alone needs.
"""

from __future__ import annotations

from dataclasses import dataclass, field

# Candidate optional modules: fragments that serve one feature and whose
# platform dependencies a program should pay for only when it uses them.
CANDIDATES = {
    "math": ("82_math.c",),
    "regex": ("99_regex_syntax.c", "99_regex_parse.c", "99_regex_program.c", "99_regex_match.c"),
    "http": ("150_http.c", "155_http_connections.c", "160_server.c"),
    "process": ("170_process.c",),
    "io": ("130_io.c",),
    "reader": ("140_reader.c",),
    "multimethods": ("110_multimethods.c",),
    "test-introspection": ("120_test_introspection.c",),
}


@dataclass
class Fragment:
    """One runtime fragment's definitions and dependencies."""

    name: str
    defines: list[str] = field(default_factory=list)
    exports: list[str] = field(default_factory=list)
    requires: dict[str, set[str]] = field(default_factory=dict)
    platform: dict[str, set[str]] = field(default_factory=dict)


@dataclass(frozen=True)
class Candidate:
    """A candidate module and what crosses its boundary."""

    name: str
    fragments: tuple[str, ...]
    inbound: dict[str, set[str]]
    libraries: set[str]


def build(symbols, refs, library_of, order) -> dict[str, Fragment]:
    """The fragments of `order`, each with its definitions, the fragments it
    requires and its platform symbols. `library_of` maps an undefined symbol
    to its library."""
    owner = {symbol.name: symbol.fragment for symbol in symbols}
    fragments = {name: Fragment(name) for name in order}
    for symbol in symbols:
        fragment = fragments.setdefault(symbol.fragment, Fragment(symbol.fragment))
        fragment.defines.append(symbol.name)
        if symbol.exported:
            fragment.exports.append(symbol.name)
    for source, targets in refs.items():
        fragment = fragments.get(owner.get(source, ""))
        if fragment is None:
            continue
        for target in targets:
            add_reference(fragment, target, owner, library_of)
    return fragments


def add_reference(fragment: Fragment, target: str, owner, library_of) -> None:
    """Records `fragment`'s reference to `target`: a fragment dependency when
    another fragment defines it, a platform symbol when none does."""
    defined_in = owner.get(target)
    if defined_in is None:
        fragment.platform.setdefault(library_of(target), set()).add(target)
    elif defined_in != fragment.name:
        fragment.requires.setdefault(defined_in, set()).add(target)


def candidates(fragments: dict[str, Fragment]) -> list[Candidate]:
    """Each candidate module of [`CANDIDATES`] with the symbols outside
    fragments refer to and the libraries its own fragments need."""
    result = []
    for name, members in CANDIDATES.items():
        inbound: dict[str, set[str]] = {}
        for fragment in fragments.values():
            if fragment.name in members:
                continue
            crossing = set().union(*(fragment.requires.get(m, set()) for m in members))
            if crossing:
                inbound[fragment.name] = crossing
        libraries = set()
        for member in members:
            libraries |= set(fragments[member].platform) if member in fragments else set()
        result.append(Candidate(name, members, inbound, libraries))
    return result

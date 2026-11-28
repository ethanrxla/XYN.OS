Effort: high (block B, prompts 11 to 14)

# 12: XynScript parser and AST (L1, part 2)

Branch: `codex/c1-xynscript-parser`, from 11's branch.

Pratt parser for the simplified EBNF in docs/04: statements, `let`, assignment, member access, indexing, calls with named arguments, lists, unary minus, precedence, and multi-line continuation. AST nodes carry spans. `for`, `if` and functions are P1: parse-reject them with a clear "not supported in v1" error. Resolve the `1/16` duration-versus-division ambiguity as docs/04 says and document the rule.

Done when: every example in docs/04 that is meant to parse produces the expected AST in golden tests, and bad input gives positioned errors.

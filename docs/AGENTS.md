# AGENTS.md

La guía para agentes de este repo vive en [`SKILL.md`](./SKILL.md). Leerla antes de
tocar código: contiene las reglas duras (frontend aislado del OS/DB, DEK nunca por
IPC, eventos inmutables, mobile-first, sin adjuntos binarios) y la arquitectura de
crates.

Referencias rápidas:

- Arquitectura y decisiones: `DESIGN.md`, `SECURITY.md`, `adr/0001–0010`.
- Alcance y fases: `ROADMAP.md`.
- Comandos de verificación: `pnpm typecheck`, `pnpm test`, `pnpm build`,
  `cargo test --workspace --locked`.
- CI: los tests (frontend + Rust) corren en cada push a `main` y en pull requests;
  los builds completos desktop/Android son manuales (`workflow_dispatch`) y por tag
  (`release.yml`).

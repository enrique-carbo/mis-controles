# ADR-0002 — Criptografía: DEK/KEK, Argon2id, AES-GCM y BIP-39

- **Estado:** aceptado (implementado en `mc-crypto`).
- **Fecha:** 2026-12.

## Contexto

Los datos clínicos deben quedar cifrados en reposo en un dispositivo que puede
perderse o ser examinado offline. El acceso diario debe ser tolerable para un
cuidador (PIN corto) y debe existir recuperación administrada por el paciente
sin servidor central. El frontend no debe manejar claves.

## Decisión

- **DEK:** clave aleatoria de 32 bytes por vault; cifra la base SQLCipher.
- **Envelope de miembro:** la DEK se cifra con AES-256-GCM; la KEK se deriva del
  PIN con Argon2id (64 MiB, 3 iteraciones, p=1, salt 16 bytes) y se guarda como
  JSON versionado en `vault.envelope.json`.
- **Recuperación:** frase BIP-39 de 12 palabras en inglés generada con
  `bip39` (`generate_recovery_phrase`); se guarda `admin_recovery.enc` con el
  mismo mecanismo de envelope y AAD propio. La frase se muestra una vez al crear
  el vault y se puede regenerar desde la app.
- **Reglas cripto:**
  - AAD obligatorio y contextual en cada operación AEAD.
  - Nonce aleatorio por escritura (nunca reutilizado).
  - Normalización NFC antes de derivar (PIN/frase).
  - Claves en memoria con `Zeroize`/`Zeroizing`; la DEK no cruza el IPC.
- **PIN:** mínimo 6 caracteres (se recomienda más largo). El rate limiting
  persistido con backoff se agregó en ADR-0009 (ver `SECURITY.md`).
- **Keystore Android:** se agrega como atajo de desbloqueo biométrico en
  Fase 1 (ver ADR-0007); el PIN y la frase siguen siendo fallback y base de
  recuperación.

## Consecuencias

- Positivas: sin servidor de claves, recuperación offline con frase, cambio de
  PIN futuro solo reenvuelve la DEK; la DEK nunca llega a JS.
- Negativas: si se pierden PIN y frase no hay recuperación posible; un PIN
  corto puede sufrir fuerza bruta offline si se extrae el envelope (mitigado
  parcialmente por Argon2id); rotación de DEK es costosa (recifra todo).
- Los parámetros de Argon2id pueden ajustarse por dispositivo/versión, pero
  deben quedar registrados en el envelope para mantener compatibilidad.

## Alternativas descartadas

- Clave derivada solo del PIN sin DEK: impediría cambiar PIN sin recifrar todo
  y complicaría envelopes múltiples.
- Keychain/Keystore como única custodia: no permite backup/restore portable ni
  recuperación entre dispositivos.
- Cifrar cada campo con la clave de cada miembro: innecesariamente complejo;
  una DEK + envelopes por miembro alcanza y escala a N miembros.

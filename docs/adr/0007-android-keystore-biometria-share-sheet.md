# ADR-0007 — Android: Keystore/biometría, share sheet y autoría

- **Estado:** aceptado (implementado; validado en TCL 408, Android 12).
- **Fecha:** 2026-12.

## Contexto

En Android queremos desbloqueo rápido sin pagar Argon2id en cada apertura, y
compartir el PDF por el share sheet nativo. A la vez, una tablet puede ser
compartida por varios cuidadores: la biometría del dispositivo no identifica
personas y no debe usarse para asignar autoría ni roles. Los plugins de Tauri
no deben exponerse al frontend.

## Decisión

- **Keystore/biometría:**
  - `tauri-plugin-keystore` (solo Android, dependencia target-specific) se usa
    **únicamente desde Rust**: `enable_biometric_unlock`,
    `disable_biometric_unlock`, `unlock_vault_with_keystore`.
  - Alias único del dispositivo `miscontroles.dek.v1`; guarda la DEK cifrada
    por el Android Keystore con autenticación biométrica.
  - El desbloqueo biométrico recupera la DEK y abre SQLCipher sin Argon2id; PIN
    y frase BIP-39 siguen como fallback y recuperación.
  - `restore_backup` borra la entrada del Keystore; el usuario la reactiva sobre
    el vault restaurado.
  - Requiere `minSdkVersion = 28` (Android 9+); validado en TCL 408 Android 12.
- **Autoría y tablet compartida (decisión de diseño):**
  - La biometría **no** asigna `recorded_by` ni rol; la autoría sale siempre del
    `member_id` de la sesión.
  - `device_policy.biometric_unlock`: `disabled | admin_only | any_member`.
    - Dispositivo personal / Fase 1 (un Admin): `any_member`.
    - Tablet compartida/institución: `disabled` o `admin_only`; cada cuidador
      usa su PIN/envelope (Fase 2) para registrarse.
    - Teléfonos personales con sync: cada dispositivo envuelve la DEK con su
      propio Keystore.
- **Share sheet:**
  - `tauri-plugin-sharekit` (solo Android) invocado solo desde el comando Rust
    `share_report_pdf`; copia el PDF al cache de la app y lo comparte vía
    FileProvider con mime `application/pdf`.
  - En desktop el PDF queda guardado en Descargas; la UI oculta el botón de
    compartir (`platform_info.share_available = false`).
- `platform_info` expone a la UI solo booleanos de capacidad (`isAndroid`,
  `keystoreAvailable`, `shareAvailable`).

## Consecuencias

- Positivas: desbloqueo diario rápido con biometría, share sheet nativo,
  secretos y plugins confinados a Rust; modelo de autoría no se contamina con
  biometría; CI compila APK release/debug con ambos plugins.
- Negativas: plugins en versión alpha/rc (`tauri-plugin-keystore
  2.1.0-alpha.2`, `tauri-plugin-sharekit 0.4.0-rc.9`) y warnings de deprecación
  de AGP/Gradle que habrá que seguir; en Android el binario debug pesa mucho y
  el release requiere keystore de firma propia para distribución formal.
- Si se cambian las biometrías o se invalida la clave del Keystore, el
  desbloqueo biométrico falla y se vuelve al PIN/envelope.

## Alternativas descartadas

- Guardar DEK en `localStorage`/archivo plano: inaceptable.
- Exponer plugins de Keystore/share al JS: viola la regla de IPC y amplía
  superficie.
- Identificar al miembro por biometría: Android no lo permite de forma confiable
  y rompería la autoría en tablets compartidas.
- Implementar share sheet con código Kotlin propio: más superficie nativa a
  mantener; el plugin cubre FileProvider/cache correctamente.

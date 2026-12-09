# Neo Server Monitor

Monitor de dominios en Rust para Vercel, con dashboard estático y API.

## Qué incluye

- `server.json`: lista de endpoints a comprobar.
- `GET /api?action=status`: comprueba cada endpoint y devuelve estado, código HTTP y latencia.
- `GET /api?action=heartbeat&id=...`: registra temporalmente la sesión del dashboard.
- `GET /api?action=visitors`: devuelve visitantes activos de la instancia.
- Dashboard en `/` con actualización cada 30 segundos y gráfica de latencia.

## Importante: modo sin base de datos

Este proyecto no guarda datos persistentes. El historial de la gráfica existe solamente en el navegador mientras la página permanece abierta. Los visitantes se guardan en memoria del proceso durante un máximo de 90 segundos.

Vercel ejecuta funciones serverless que pueden arrancar, detenerse o escalar a varias instancias. Por eso, sin almacenamiento externo:
- no hay historial durable;
- el conteo de visitantes es aproximado y limitado a la instancia que atienda la solicitud;
- el monitor comprueba los dominios cuando el dashboard llama a `/api?action=status`, no como proceso permanente en segundo plano;
- si nadie abre el dashboard, no se garantiza una comprobación cada 30 segundos.

La frecuencia del dashboard es de 30 segundos; no equivale a un cron persistente.

## Configurar dominios

Editá `server.json`:

```json
{
  "servers": [
    {
      "id": "mi-servidor",
      "name": "Mi servidor",
      "url": "https://example.com/",
      "method": "GET",
      "expected_status": 200
    }
  ]
}
```

`method` admite `GET` o `HEAD`. Para APIs que respondan `401`, `403` o `405` en GET, podés definir ese código como `expected_status`, o usar un endpoint público de health-check que responda `200`.

No agregues URLs privadas, localhost ni direcciones internas a `server.json`.

## Deploy en Vercel

1. Subí el contenido del proyecto a un repositorio Git.
2. En Vercel, importá el repositorio.
3. No selecciones un framework frontend.
4. El runtime Rust oficial de Vercel detecta `Cargo.toml` y `api/index.rs`.
5. Deployá el proyecto.

Requiere runtime Rust oficial de Vercel (Beta) y Cargo/Rust para desarrollo local.

## Desarrollo local

```bash
cargo check
vercel dev
```

Si querés probar solamente el frontend, serví `public/` con un servidor estático; la API requiere el runtime de Vercel.

## Privacidad

El dashboard solo recoge datos básicos del navegador para estadísticas: tipo aproximado de dispositivo, navegador, sistema operativo, idioma y zona horaria. No recoge GPS ni solicita permisos de ubicación. El identificador es aleatorio y se guarda en `sessionStorage`; no se recoge la IP en el código de la aplicación.

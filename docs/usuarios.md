# Cuentas para operaciones de campo

La simulación y las operaciones de campo tienen credenciales independientes. Una invitación al tablero de estrategia permite participar en ese ejercicio. Para acceder a datos de campo se necesita una cuenta activa, una contraseña propia y los permisos que correspondan a la operación.

## Primer acceso

Desde el simulador elige **Campo** o abre la aplicación en `#campo`. El cambio de idioma entre español e inglés permanece disponible antes y después de iniciar sesión. Usa **Contraseña** para cambiar una clave propia, **Salir** para volver al acceso o **Simulador** para cerrar la sesión y regresar al ejercicio.

1. Un administrador crea la cuenta con un nombre de 3 a 40 caracteres y un solo rol. El sistema guarda el nombre en minúsculas. Admite letras ASCII, números, puntos, guiones y guiones bajos, con una letra o número al inicio.
2. Comparte la contraseña temporal por un canal privado verificado. La pantalla la oculta hasta pulsar **Mostrar** y descarta el valor al salir de la vista o tras dos minutos. Si se pierde, usa **Restablecer contraseña** para emitir otra.
3. La contraseña temporal caduca a las 24 horas. Al iniciar sesión con ella se dispone de 15 minutos como máximo para sustituirla, siempre dentro de esas 24 horas. La sesión inicial solo admite cambiar la contraseña o salir.
4. Elige una frase privada de 15 a 128 caracteres. Se admiten espacios y caracteres Unicode. Al guardar, el servidor invalida las sesiones anteriores y entrega una nueva a este dispositivo.

Para proteger una cuenta comprometida, desactívala, revisa los eventos de acceso y restablece su contraseña cuando corresponda reactivarla. **Cerrar sesiones** invalida las sesiones web sin cambiar la contraseña. Revisa por separado los dispositivos GPS y revoca sus credenciales de envío cuando sea necesario. Los cambios de rol y de estado, así como un restablecimiento de contraseña, disparan la limpieza de permisos de ubicación.

## Permisos

El servidor comprueba identidad, rol y pertenencia por petición, de acuerdo con la [guía de autorización de OWASP](https://cheatsheetseries.owasp.org/cheatsheets/Authorization_Cheat_Sheet.html). El alcance general es el siguiente.

| Rol | Permiso de campo |
| --- | --- |
| Administración · `admin` | Todas las operaciones, gestión de cuentas y auditoría. |
| Dirección · `manager` | Crea operaciones y administra las que tiene asignadas, incluido el equipo. |
| Despacho · `dispatcher` | Gestiona vehículos, necesidades, despachos y movimientos en sus operaciones. |
| Almacén · `warehouse` | Gestiona productos, existencias, necesidades y recepción. |
| Conducción · `driver` | Consulta y actualiza sus entregas asignadas. |
| Voluntariado · `volunteer` | Consulta y actualiza sus entregas asignadas. |
| Primera respuesta · `responder` | Registra necesidades y actualiza desplazamientos propios. |
| Observación · `observer` | Consulta las operaciones asignadas. |
| Auditoría · `auditor` | Consulta las operaciones asignadas y el registro global de acceso. |

El directorio global de personal habilitado para entregas solo está disponible para administración y dirección. Un administrador gestiona otras cuentas. Su propio rol y estado quedan protegidos, incluso si dos administradores intentan desactivarse simultáneamente. Para cambiar su contraseña utiliza el flujo personal. Cada modificación administrativa comprueba la revisión de la cuenta para evitar que un cambio sobrescriba otro. Ante un conflicto, vuelve a cargar la lista.

## Controles y límites

- Cada contraseña usa sal aleatoria de 16 bytes, PBKDF2-HMAC-SHA-256 con 600 000 iteraciones y un verificador de 32 bytes. Es el factor de trabajo que documenta [OWASP para este algoritmo](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html).
- Cinco verificaciones fallidas en 15 minutos bloquean nuevas verificaciones de esa cuenta durante 15 minutos. Se emplea una respuesta genérica y se limita la concurrencia de las derivaciones de clave. El bloqueo protege el inicio de sesión y la confirmación de contraseña. Las sesiones ya emitidas siguen sujetas a sus propias reglas de revocación. Consulta la [guía de autenticación de OWASP](https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html).
- Cada sesión web recibe 256 bits aleatorios. PostgreSQL conserva su resumen SHA-256. El cliente envía la credencial en la cabecera de autorización y la conserva solo en memoria. Después de recargar la página hay que volver a entrar. Pulsa **Salir** antes de cerrar un equipo compartido para revocar la sesión en el servidor. La sesión caduca al cumplir 8 horas. El servidor corta sesiones con 30 minutos sin solicitudes autenticadas. El portal también cierra la sesión tras 30 minutos sin interacción de la persona y envía una solicitud de revocación. Las consultas automáticas del mapa y los listados no amplían ese plazo del navegador. Se requiere HTTPS fuera de un laboratorio local. Consulta la [guía de sesión de OWASP](https://cheatsheetseries.owasp.org/cheatsheets/Session_Management_Cheat_Sheet.html).
- El registro conserva el evento, la hora, el actor y la cuenta afectada cuando corresponde. La vista muestra los últimos 100 eventos. Contraseñas, verificadores y credenciales quedan fuera de esa vista y del registro de auditoría. Conserva esta exclusión en los registros del proxy y las herramientas de observabilidad según la [guía de registro de OWASP](https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html).
- La interfaz de campo requiere conexión. La sesión de campo nunca se reconstruye a partir de la caché de la simulación. Aún quedan fuera del alcance el segundo factor, el cotejo con un catálogo extenso de claves comprometidas, una política automática de retención del registro y la recuperación por correo. Antes de usar datos sensibles, define esas medidas y los límites de solicitudes en el perímetro.

## Provisión inicial y pruebas aisladas

Las migraciones crean tablas vacías. El primer administrador se provisiona en un entorno controlado. Genera una contraseña aleatoria, guarda el valor en un archivo privado fuera del proyecto y transfiere a PostgreSQL solo la sal y el verificador. El alta inicial debe respetar cualquier cuenta existente con ese nombre. Mantén una segunda cuenta administrativa nominativa para poder recuperar el acceso. Los siguientes comandos crean exclusivamente una cuenta ficticia en un contenedor PostgreSQL desechable.

Desde `api/`, con Docker, Node.js, OpenSSL, Python 3 y Rust disponibles, ejecuta este bloque en una subshell. Usa puertos locales libres. El servidor HTTP y PostgreSQL se detienen al salir. El archivo temporal queda dentro de un directorio privado que Python retira al terminar. Las variables `AUTH_QA_USER` y `AUTH_QA_FILE` identifican al usuario de prueba y la ubicación de su clave. La prueba se limita a una API de bucle local.

```bash
(
set -eu
umask 077
export POSTGRES_PASSWORD="$(openssl rand -hex 28)"
export DATABASE_URL="postgres://postgres:$POSTGRES_PASSWORD@127.0.0.1:55707/aidflow"
export APP_ENV=local APP_URL=http://127.0.0.1:18017 CACHE_STORE=memory DB_CONNECTION=postgres
export APP_KEY="base64:$(openssl rand -base64 32)"
export API="$APP_URL/api/aidflow" AUTH_QA_USER=qaadmin
cargo build --locked
bin="${CARGO_TARGET_DIR:-target}/debug/aidflow"
dbid="$(docker run --rm -d --tmpfs /var/lib/postgresql/data:rw,nosuid,size=192m \
    -e POSTGRES_DB=aidflow -e POSTGRES_PASSWORD -p 127.0.0.1:55707:5432 postgres:17.12-alpine)"
server=""
trap 'if [ -n "$server" ]; then kill "$server" || true; fi; docker stop -t 2 "$dbid" >/dev/null' EXIT
export QA_DB_CONTAINER="$dbid"
for i in $(seq 1 60); do
    if docker exec "$dbid" pg_isready -U postgres -d aidflow -h 127.0.0.1 >/dev/null; then break; fi
    sleep 0.5
done
"$bin" migrate
"$bin" serve --host 127.0.0.1 --port 18017 &
server=$!
curl --noproxy '*' -fsS --retry 6 --retry-connrefused --retry-delay 1 "$API/ready"
python3 - <<'PY'
import hashlib, os, secrets, subprocess, tempfile
from pathlib import Path
with tempfile.TemporaryDirectory() as folder:
    password = secrets.token_urlsafe(24)
    salt = secrets.token_bytes(16)
    value = hashlib.pbkdf2_hmac('sha256', password.encode(), salt, 600000)
    path = Path(folder) / 'initial'
    path.write_text(password, encoding='utf-8')
    path.chmod(0o600)
    os.environ['AUTH_QA_FILE'] = str(path)
    sql = f"""INSERT INTO aidflow_users(username,role,salt,verifier)
      VALUES ('qaadmin','admin',decode('{salt.hex()}','hex'),decode('{value.hex()}','hex'));"""
    subprocess.run(['docker','exec','-i',os.environ['QA_DB_CONTAINER'],'psql',
                    '-X','-v','ON_ERROR_STOP=1','-U','postgres','-d','aidflow'],
                   input=sql.encode(),check=True)
    subprocess.run(['node','tests/auth.mjs'],check=True)
PY
)
```

Para incluir los escenarios de operaciones y GPS en el mismo entorno ficticio, define `AUTH_QA_SUITE=field,gps` y expórtala antes de correr el bloque. El proceso transmite la credencial de prueba a esas suites y solicita su revocación al terminar. Cada ejecución requiere un entorno desechable nuevo, pues la prueba sustituye la contraseña temporal.

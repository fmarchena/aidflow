# Trabajo en equipo y recepción sin conexión

Utiliza nombres y datos ficticios. Cada sesión de AidFlow mantiene un tablero de estrategia independiente del inventario del ejercicio por turnos. Las invitaciones comparten únicamente ese tablero y vencen con la sesión del anfitrión, que dura 24 horas reales desde su creación.

## Invitar a dos equipos

1. Abre **Estrategia → Coordinación y entregas**. Escribe el nombre de la sala y la región. Por ejemplo, **Red de respuesta** y **Panamá**. La región identifica el ejercicio. Los puntos y rutas dependen de la configuración del mapa.
2. Usa **Equipo Sur** como alias y **Coordinador** como permiso. Pulsa **Crear invitación**. Copia el código temporal y compártelo en privado con esa persona. El código solo se muestra al crearlo. Si lo pierdes, revoca esa invitación y crea otra.
3. Repite con **Equipo Norte** y **Observador**. Se permiten hasta 12 invitaciones activas, cada una con su alias. Para cambiar de nombre o región primero revoca las invitaciones activas.
4. En otro dispositivo o perfil de navegador abre AidFlow con conexión, entra en **Estrategia → Coordinación y entregas**, pega el código en **Entrar en otra sala** y pulsa **Entrar**. El nombre de la sala aparece en la franja de coordinación. Las pestañas del mismo perfil comparten el ejercicio por turnos, por lo que conviene usar perfiles separados para representar equipos distintos.
5. El anfitrión puede **Revocar** un acceso desde la lista de alias. Con **Volver a mi ejercicio**, el invitado deja la sala y recupera su propio tablero.

| Permiso | Consultar el mapa y las previsiones | Modificar el tablero y confirmar entregas | Invitar y revocar |
| --- | --- | --- | --- |
| Anfitrión | Sí | Sí | Sí |
| Coordinador | Sí | Sí | No |
| Observador | Sí | No | No |

El código actúa como credencial reutilizable. Cualquier persona que lo posea tendrá el permiso asignado hasta su revocación o caducidad. La aplicación comprueba los permisos en el servidor. El código se transmite en la cabecera de autorización y queda en la sesión de la pestaña invitada. Evita incluirlo en enlaces, capturas o archivos compartidos. La revocación impide nuevas lecturas y escrituras. Un dispositivo desconectado puede seguir mostrando su última copia local hasta recuperar conexión o alcanzar el vencimiento.

## Práctica de recepción

Envía 15 L de agua desde Ciudad de Panamá a Colón y avanza hasta la llegada. Comprueba en **Comprobantes de recepción** el viaje y la cantidad. El coordinador pulsa **Confirmar recepción**. El anfitrión y el observador verán el alias y la hora de confirmación del servidor. La llegada contabiliza la carga una sola vez. El comprobante deja constancia de la verificación.

Para comprobar una diferencia, usa una sesión nueva con el traslado inicial de 50 L de Ciudad de Panamá a Santiago. Tras la llegada, en **Cantidad verificada** cambia 50 a 42 y confirma. El centro mantiene 8 L en el lote, apartados del inventario disponible hasta su revisión. La recepción parcial requiere que el destino sea un centro, que el lote conserve unidades suficientes sin inmovilizar y que el centro aún no haya vuelto a despachar ese producto. Para una entrega a la comunidad solo se puede confirmar la cantidad entregada.

El CSV de viajes incluye combustible, desvíos de ida y vuelta, descanso, relevo, unidades confirmadas, diferencia en recepción y segundos de espera en cola. Una celda vacía en la cantidad confirmada indica un viaje sin comprobante.

## Ensayar una caída de conexión

- Abre el HTML portátil de AidFlow con conexión y espera a que la sala muestre **Al día**. Cada dispositivo necesita una primera sincronización. La versión web requiere que el navegador conserve los archivos de la aplicación para recargarlos sin red.
- Desconecta el navegador del coordinador después de una llegada y confirma la recepción. Comprueba que figura **En cola**. Recarga el HTML portátil desde la misma ruta y en la misma pestaña. El tablero conserva su última copia y el reloj estima el avance. El servidor validará el estado real al volver.
- Recupera la conexión. Los cambios pendientes se envían en orden y se vuelven a validar. Si el servidor ya registró esa misma recepción, el reintento no vuelve a contabilizarla.
- Repite con una donación pendiente y modifica el tablero desde el anfitrión. Una versión distinta detiene la cola. Compara el primer cambio con la situación actual y elige **Aplicar a la versión actual** o **Descartar primer cambio**. El servidor comprueba otra vez las existencias, los permisos y los límites.
- Mantén abierta la pestaña invitada hasta sincronizar. Su caché y su cola están en el almacenamiento de esa pestaña. El anfitrión conserva su copia en el almacenamiento local del navegador. Cambiar de perfil, borrar datos, cerrar la pestaña invitada, perder acceso o agotar las 24 horas puede dejar movimientos pendientes sin enviar. La cola admite hasta 50 cambios.

El reloj y la posición de los vehículos son simulados. La actualización entre dispositivos consulta el servidor cada 4,5 segundos con el tablero visible y también al recuperar conexión o alcanzar un hito. Las previsiones nuevas requieren la API. La operación por turnos dispone de una copia de consulta local de menos de 24 horas. Solo la estrategia dispone de cola de cambios.

## Verificación técnica

El almacenamiento de estrategia usa una clave distinta de la operación original. La base conserva una huella SHA-256 de cada invitación. Las altas y revocaciones compiten por la misma versión de base de datos que las acciones. Los cambios del tablero llevan además un identificador único y la revisión esperada. Reutilizar el mismo identificador con otro contenido causa un conflicto.

Desde `api/` y con una API local desechable, ejecuta `node tests/cooperation.mjs`. Se crean sesiones ficticias para comprobar permisos, concurrencia, reintentos de comprobantes, recepción parcial y revocación. Ninguna prueba requiere una invitación existente.

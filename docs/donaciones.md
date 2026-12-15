# Donaciones en especie y demanda de Campo

Cada operación conserva por separado sus centros, catálogo, metas, reglas y ofertas. La pantalla registra bienes. Evita registrar dinero, información clínica, documentos de identidad, nombres, teléfonos o datos de beneficiarios. Emplea códigos internos para el expediente y las referencias. No se procesan pagos, recibos fiscales ni trámites oficiales.

## Configurar una operación

Para abrir solicitudes en el [mapa público](ayudar.md) prepara primero la red y la demanda. Después publica desde **Convocatorias**. Las ofertas se incorporan a Donaciones tras su revisión inicial.

1. En **Red** registra un centro de acopio y un destino. En **Suministros** crea el insumo con la unidad, peso y requisito de frío correctos. Usa una sola unidad para todas sus ofertas, lotes y entregas.
2. En **Red** pulsa el destino en el mapa o la lista. La ficha muestra todas sus necesidades activas con unidades, entregado, asignado y falta por asignar. Elige una línea o un insumo diferente, ajusta la meta total y marca **Urgente** cuando proceda. Solo administración, dirección, almacén, despacho y primera respuesta pueden modificar las metas. El mínimo es la suma ya recibida y comprometida. Para retirar una necesidad sin movimientos guarda cero. Los símbolos del mapa cuentan líneas y evitan sumar kg con litros. Urgencia comunica prioridad al equipo y no crea despachos automáticamente.
3. En **Donaciones → Política de donaciones**, administración o dirección decide cómo operar. El modo flexible mantiene las entradas ordinarias de **Suministros** por compatibilidad. Para trabajar exclusivamente mediante ofertas, activa **Exigir ingreso supervisado**. El servidor rechazará las entradas directas. El modo supervisado permite combinar las siguientes reglas.

| Regla | Qué comprueba el servidor |
|---|---|
| Demanda neta | Al registrar debe existir un faltante. Al aprobar y recibir la cantidad no puede superar el faltante recalculado del insumo para toda la red. |
| Otra persona | Quien registró una oferta no puede aprobarla. Asegura que otra cuenta de dirección o administración tenga acceso. |
| Solo aportes nacionales | El país o territorio de procedencia debe coincidir con el del centro. En operaciones que admiten importaciones se exige una referencia interna de control documental antes de aprobar cada oferta exterior. |
| Fecha para todos los lotes | Incluso los bienes duraderos deben llevar fecha en este modo. Los alimentos y productos refrigerados siempre requieren fecha en el flujo de ofertas. |
| Vigencia mínima | De 0 a 3650 días completos entre la fecha de Panamá y la caducidad indicada, inclusive en el umbral. El sistema revisa la vigencia al ofrecer, aprobar y recibir. Escoge el margen según el producto, plazo de transporte y condiciones del destinatario. |

Puedes empezar con una plantilla. Las tres activan supervisión y límite por demanda neta. **Red nacional** restringe el origen al país del centro. **Ayuda internacional** exige otra persona para la aprobación y permite ofertas locales y extranjeras. **Lotes con fecha** exige fecha para todo y propone 30 días de margen. Ese valor es un ejemplo logístico. Ajusta las opciones y pulsa **Guardar política**. Antes de una operación real, revisa el [marco por país y tipo de producto](marco-donaciones.md) con la autoridad competente.

Los cambios de política y el archivo se bloquean si quedan ofertas por revisar o recibir. Volver al modo flexible retira los requisitos adicionales para entradas futuras. Los lotes ya recibidos conservan su fecha y la salida sigue priorizando los que vencen primero.

## Registrar, aceptar y conciliar

- **Almacén, dirección o administración** registra una oferta por lote. Indica grupo de origen, país, referencia única de la operación, producto, centro, cantidad, código de lote y, si corresponde, alimento y fecha.
- **Dirección o administración** verifica la necesidad y aprueba como máximo la cantidad ofrecida. Puede autorizar una parte. Si el origen es extranjero revisa previamente la aceptación del destinatario y las autorizaciones aplicables. El código de expediente solo identifica esa verificación manual. La aplicación no valida documentos ni concede permisos.
- **Almacén, dirección o administración** inspecciona el lote y comprueba el etiquetado, estado, fecha y la cadena de frío cuando se exige. En refrigerados, comprueba la [ficha y la cámara de destino](cadena-frio.md) y registra el instrumento y la temperatura de ingreso. Registra únicamente las unidades aceptadas. Una recepción inferior a lo autorizado exige un motivo y cierra la oferta. Para una entrega posterior crea otra referencia. Si ninguna unidad es admisible, rechaza la oferta con un motivo. No se añade saldo al ofrecer, aprobar o rechazar.
- **Donaciones → Mostrar → Todas** permite buscar por referencia, lote, centro, origen o insumo y revisar cantidades y resultado. En **Actividad** se identifican los actores de los últimos cambios. Conducción y voluntariado no acceden a ofertas ni existencias.

Ejemplo de conciliación con datos ficticios. Una comunidad requiere 120 L y recibió 60 L. Si quedan 35 L útiles en almacén sin viajes abiertos ni otras aprobaciones, faltan 25 L en la red. Una oferta de 30 L admite como máximo 25 L al aplicar la regla. Si se aceptan 20 L y se rechazan cinco por daño, quedan 55 L en almacén y faltan cinco por conseguir. En el mapa todavía aparecen 60 L por asignar hasta despachar. La disponibilidad en almacén y la cobertura efectiva son medidas distintas. Los viajes abiertos incluyen traslados entre centros. Un cambio de necesidad puede reducir el máximo permitido. Si desaparece el faltante, revisa o rechaza las ofertas pendientes.

## Prácticas que orientan el diseño

- La [OPS sobre manejo de suministros](https://www.paho.org/es/emergencias-salud/operaciones-emergencia/manejo-suministros-emergencias-salud) recomienda clasificar y registrar los suministros que llegan. La [guía de donaciones efectivas](https://www.paho.org/es/emergencias-salud/operaciones-emergencia/como-hacer-donaciones-efectivas) orienta la verificación de necesidades. AidFlow utiliza referencias, lotes, estado de decisión y recepción efectiva. No implementa un intercambio oficial con LSS/SUMA.
- El MINSA de Panamá destaca [las fechas legibles y la integridad de los envases](https://www.minsa.gob.pa/centro-de-prensa/noticias/minsa-orienta-la-poblacion-sobre-que-alimentos-donar-y-cuales-evitar) y ha descrito [la vigilancia de temperatura en centros de acopio](https://www.minsa.gob.pa/noticia/la-region-de-salud-de-panama-oeste-supervisa-centros-de-acopio-de-la-chorrera-y-arraijan). El control de AidFlow es una comprobación humana. Faltan sensores e integración de certificados sanitarios.
- La [OMS](https://www.who.int/teams/health-product-and-policy-standards/medicines-selection-ip-and-affordability/donations) insiste en acordar donaciones con el receptor y respetar sus requisitos. Antes de usar bienes regulados se necesita revisión técnica y normativa específica. Los márgenes de vigencia y controles configurables son políticas de la operación, sin equivalencia automática con exigencias legales.

Consulta también [operaciones de campo](campo.md) y [usuarios y acceso](usuarios.md).

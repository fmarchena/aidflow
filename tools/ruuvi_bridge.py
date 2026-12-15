#!/usr/bin/env python3
"""Forward one explicitly selected RAWv2 beacon to a private AidFlow binding.

The local Bluetooth identifier is used only for filtering. The server receives
the provisioned alias instead. No advertising payloads or secrets are logged.
"""
import argparse
import asyncio
import getpass
import json
import os
import re
import struct
import time
from urllib.error import HTTPError
from urllib.parse import urlsplit
from urllib.request import HTTPRedirectHandler, Request, build_opener


def decode(raw, tag, serial, at):
    """Ruuvi format 5, after the Bluetooth manufacturer ID 0x0499."""
    if len(raw) != 24 or raw[0] != 5 or raw[18:].hex() != tag:
        return None
    temp, humidity = struct.unpack_from(">hH", raw, 1)
    if temp == -32768 or not -20000 <= temp <= 16000 or humidity > 40000:
        return None
    battery = int.from_bytes(raw[13:15], "big") >> 5
    data = dict(serial=serial, at=at, celsius=temp / 200, humidity=humidity / 400)
    if battery != 2047:
        data["mv"] = 1600 + battery
    return data


class NoRedirect(HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def destination(base):
    parts = urlsplit(base)
    local = parts.scheme == "http" and parts.hostname in ("localhost", "127.0.0.1", "::1")
    if (not parts.hostname or parts.username is not None or parts.password is not None
            or parts.query or parts.fragment or (not local and parts.scheme != "https")):
        raise ValueError("Usa la URL HTTPS de tu API, sin parámetros ni credenciales.")
    return base.rstrip("/") + "/sensors/reading"


def send(url, key, measurement):
    request = Request(url, data=json.dumps(measurement).encode(), headers={
        "Authorization": "Bearer " + key,
        "Content-Type": "application/json",
        "Accept": "application/json",
    }, method="POST")
    try:
        with build_opener(NoRedirect()).open(request, timeout=8) as response:
            if response.status == 200 and response.read(16).strip() == b"true":
                return 200
            return 502
    except HTTPError as exc:
        return exc.code
    except OSError:
        return 503


async def collect(args, key, url):
    from bleak import BleakScanner

    pending = asyncio.Queue(maxsize=1)
    previous = None

    def receive(_device, advertisement):
        nonlocal previous
        raw = advertisement.manufacturer_data.get(0x0499, b"")
        data = decode(raw, args.tag, args.serial, int(time.time()))
        if data is None:
            return
        sequence = raw[16:18]
        if sequence == previous and sequence != b"\xff\xff":
            return
        previous = sequence
        if pending.full():
            pending.get_nowait()
        pending.put_nowait(data)

    async with BleakScanner(detection_callback=receive):
        print("Esperando el sensor configurado. Ctrl+C para salir.", flush=True)
        while True:
            try:
                data = await asyncio.wait_for(pending.get(), timeout=60)
            except asyncio.TimeoutError:
                print("Sin anuncios nuevos durante el último minuto.", flush=True)
                continue
            if int(time.time()) - data["at"] > args.seconds:
                continue
            status = await asyncio.to_thread(send, url, key, data)
            if status in (401, 403):
                raise SystemExit("Vínculo inválido o cerrado. Revisa la clave.")
            print("Lectura aceptada" if status == 200 else f"Envío rechazado o sin red ({status})",
                  flush=True)
            await asyncio.sleep(args.seconds)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--api", required=True, help="Base de la API terminada en /api/aidflow")
    parser.add_argument("--serial", required=True, help="Alias registrado en Campo")
    parser.add_argument("--tag", required=True, help="ID Bluetooth de 12 dígitos hexadecimales")
    parser.add_argument("--seconds", type=int, default=15)
    args = parser.parse_args()
    args.tag = args.tag.lower().replace(":", "")
    if not re.fullmatch("[0-9a-f]{12}", args.tag) or args.tag == "ffffffffffff":
        parser.error("ID de sensor no válido")
    if not re.fullmatch(r"[A-Za-z0-9_.-]{1,36}", args.serial) or not 10 <= args.seconds <= 300:
        parser.error("Revisa el alias y el intervalo de 10 a 300 segundos")
    url = destination(args.api)
    key = os.environ.pop("AIDFLOW_SENSOR_KEY", "") or getpass.getpass("Clave del sensor: ")
    if not re.fullmatch("afs-[a-f0-9]{64}", key):
        parser.error("Formato de clave incorrecto")
    try:
        asyncio.run(collect(args, key, url))
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Minimal Python client example for Kilat Blockchain RPC."""

import json
import urllib.request

RPC = "http://127.0.0.1:8001"


def get(path: str):
    with urllib.request.urlopen(f"{RPC}{path}", timeout=5) as resp:
        return json.loads(resp.read().decode())


if __name__ == "__main__":
    status = get("/status")
    supply = get("/supply")
    print(f"Node   : {status['node_id']} ({status['chain_id']})")
    print(f"Height : {status['tip_height']} | Mempool: {status['mempool_size']}")
    print(f"Supply : {supply['circulating_formatted']} KLT")
    addr = status["validator_address"]
    bal = get(f"/balance/{addr}")
    print(f"Balance: {bal['balance'] / 1e8:,.8f} KLT ({addr})")

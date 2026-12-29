#!/usr/bin/env bash
# Runs a 3-validator Kilat network on localhost (PoA round-robin).
# Each node gets its own generated config and database under data/net-<n>.
set -euo pipefail

cd "$(dirname "$0")/.."

SECRETS=(
  "0101010101010101010101010101010101010101010101010101010101010101"
  "0202020202020202020202020202020202020202020202020202020202020202"
  "0303030303030303030303030303030303030303030303030303030303030303"
)
ADDRESSES=(
  "klt08a88e3dd7409f195fd52db2d3cba5d72ca6709bf1d94121bf3748801b40f6f5c"
  "klt08139770ea87d175f56a35466c34c7ecccb8d8a91b4ee37a25df60f5b8fc9b394"
  "klt0ed4928c628d1c2c6eae90338905995612959273a5c63f93636c14614ac8737d1"
)
P2P_PORTS=(7001 7002 7003)
RPC_PORTS=(8001 8002 8003)

mkdir -p config data

for i in 0 1 2; do
  n=$((i + 1))
  peers=""
  for j in 0 1 2; do
    if [[ $j -ne $i ]]; then
      peers="${peers:+$peers, }\"127.0.0.1:${P2P_PORTS[$j]}\""
    fi
  done
  cat > "config/net-node-$n.toml" <<EOF
node_id = "net-node-$n"
validator_address = "${ADDRESSES[$i]}"
validator_secret_hex = "${SECRETS[$i]}"
p2p_addr = "127.0.0.1:${P2P_PORTS[$i]}"
rpc_addr = "127.0.0.1:${RPC_PORTS[$i]}"
db_path = "data/net-$n/chain.redb"
genesis_path = "config/genesis-multi.json"
peers = [$peers]
EOF
done

cargo build --bin node

PIDS=()
cleanup() {
  echo "Stopping nodes..."
  for pid in "${PIDS[@]}"; do
    kill "$pid" 2>/dev/null || true
  done
}
trap cleanup INT TERM EXIT

for i in 0 1 2; do
  n=$((i + 1))
  RUST_LOG="${RUST_LOG:-info}" ./target/debug/node --config "config/net-node-$n.toml" &
  PIDS+=($!)
done

echo "3-node Kilat network started (genesis-multi.json):"
for i in 0 1 2; do
  n=$((i + 1))
  echo "  net-node-$n RPC: http://127.0.0.1:${RPC_PORTS[$i]} | P2P: 127.0.0.1:${P2P_PORTS[$i]}"
done
echo "The scheduled proposer rotates every block; leave all three running."
echo "Press Ctrl+C to stop all nodes."

wait

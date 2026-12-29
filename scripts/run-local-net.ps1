# Runs a 3-validator Kilat network on localhost (PoA round-robin).
# Each node gets its own generated config and database under data/net-<n>.
$ErrorActionPreference = "Stop"

Set-Location (Split-Path -Parent $PSScriptRoot)

$secrets = @(
  "0101010101010101010101010101010101010101010101010101010101010101",
  "0202020202020202020202020202020202020202020202020202020202020202",
  "0303030303030303030303030303030303030303030303030303030303030303"
)
$addresses = @(
  "klt08a88e3dd7409f195fd52db2d3cba5d72ca6709bf1d94121bf3748801b40f6f5c",
  "klt08139770ea87d175f56a35466c34c7ecccb8d8a91b4ee37a25df60f5b8fc9b394",
  "klt0ed4928c628d1c2c6eae90338905995612959273a5c63f93636c14614ac8737d1"
)
$p2pPorts = @(7001, 7002, 7003)
$rpcPorts = @(8001, 8002, 8003)

New-Item -ItemType Directory -Force -Path "config", "data" | Out-Null

for ($i = 0; $i -lt 3; $i++) {
  $n = $i + 1
  $peerList = @()
  for ($j = 0; $j -lt 3; $j++) {
    if ($j -ne $i) { $peerList += "'127.0.0.1:$($p2pPorts[$j])'" }
  }
  $tcpPeers = ($peerList -join ", ")

@"
node_id = "net-node-$n"
validator_address = "$($addresses[$i])"
validator_secret_hex = "$($secrets[$i])"
p2p_addr = "127.0.0.1:$($p2pPorts[$i])"
rpc_addr = "127.0.0.1:$($rpcPorts[$i])"
db_path = "data/net-$n/chain.redb"
genesis_path = "config/genesis-multi.json"
peers = [$tcpPeers]
"@ | Set-Content -Path "config/net-node-$n.toml"
}

cargo build --bin node

for ($i = 0; $i -lt 3; $i++) {
  $n = $i + 1
  Start-Process -NoNewWindow -FilePath "target/debug/node" -ArgumentList "--config", "config/net-node-$n.toml"
}

Write-Host "3-node Kilat network started (genesis-multi.json):"
for ($i = 0; $i -lt 3; $i++) {
  $n = $i + 1
  Write-Host "  net-node-$n RPC: http://127.0.0.1:$($rpcPorts[$i]) | P2P: 127.0.0.1:$($p2pPorts[$i])"
}
Write-Host "The scheduled proposer rotates every block; leave all three running."

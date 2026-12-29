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
  "klt132yw8ht5p8cetl2jmvknewjawt9xwzdlrk2pyxlnwjyqrdq0dawq4cqc6c",
  "klt1syuhwr4g05t4744r23nvxnr7en9cmz53knhr0gja7c84hr7fkw2qfsd4uw",
  "klt1a4yj333g68pvd6hfqvufqkv4vy54jfe6t33ljd3kc9rpfty8xlgsl9xhz9"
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

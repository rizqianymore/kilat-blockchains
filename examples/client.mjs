// Minimal Node.js / Browser fetch client example for Kilat Blockchain RPC.
const RPC = process.env.KILAT_RPC || "http://127.0.0.1:8001";

async function get(path) {
  const res = await fetch(`${RPC}${path}`);
  if (!res.ok) throw new Error(`${res.status} ${res.statusText}`);
  return res.json();
}

const status = await get("/status");
const supply = await get("/supply");
const bal = await get(`/balance/${status.validator_address}`);

console.log(`Node   : ${status.node_id} (${status.chain_id})`);
console.log(`Height : ${status.tip_height} | Mempool: ${status.mempool_size}`);
console.log(`Supply : ${supply.circulating_formatted} KLT`);
console.log(`Balance: ${(bal.balance / 1e8).toFixed(8)} KLT (${status.validator_address})`);
